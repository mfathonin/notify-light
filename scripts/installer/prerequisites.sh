# Distribution data is read as text, never sourced as shell code.
detect_distribution() {
    distro=unknown
    for release_file in /etc/os-release /usr/lib/os-release; do
        [ -r "$release_file" ] || continue
        while IFS= read -r line; do
            case "$line" in
                ID=*)
                    distro=${line#ID=}
                    case "$distro" in
                        \"*\") distro=${distro#\"}; distro=${distro%\"} ;;
                        \'*\') distro=${distro#\'}; distro=${distro%\'} ;;
                    esac
                    case "$distro" in ''|*[!a-zA-Z0-9._-]*) distro=unknown ;; esac
                    break
                    ;;
            esac
        done < "$release_file"
        break
    done
}

# Map capabilities to packages; BusyBox-compatible commands need no replacement.
recommend_package() {
    package=$1
    case "$package:$distro" in
        flock:alpine) package=flock ;;
        flock:*) package=util-linux ;;
    esac
    case " $packages " in
        *" $package "*) ;;
        *) packages="${packages:+$packages }$package" ;;
    esac
}

# Report every missing command by purpose, then make one package recommendation.
require_group() {
    purpose=$1
    package=$2
    shift 2
    missing=
    for utility in "$@"; do
        if ! command -v "$utility" >/dev/null 2>&1; then
            missing="${missing:+$missing, }$utility"
        fi
    done
    if [ -n "$missing" ]; then
        printf '  MISSING  %s - %s\n' "$missing" "$purpose" >&2
        failures=$((failures + 1))
        recommend_package "$package"
    else
        printf '  OK       %s\n' "$purpose"
    fi
}

capability_failed() {
    printf '  INCOMPATIBLE  %s\n' "$1" >&2
    failures=$((failures + 1))
    recommend_package "$2"
}

# Verify options and semantics used for safe filesystem operations, not the
# implementation brand. Work only in a disposable directory, never the target.
probe_paths() (
    resolved=$(realpath -e -- "$probe_dir") || exit 1
    [ -d "$resolved" ] || exit 1
    probe_uid=$(stat -c %u -- "$probe_dir") || exit 1
    case "$probe_uid" in ''|*[!0-9]*) exit 1 ;; esac
    probe_mode=$(stat -c %a -- "$probe_dir") || exit 1
    case "$probe_mode" in ''|*[!0-7]*) exit 1 ;; esac
)

probe_filesystem() (
    dir=$probe_dir/files
    mkdir -- "$dir" "$dir/old" "$dir/new" &&
        ln -s old "$dir/current" &&
        ln -s new "$dir/next" &&
        [ "$(readlink -- "$dir/current")" = old ] &&
        mv -Tf -- "$dir/next" "$dir/current" &&
        [ "$(readlink -- "$dir/current")" = new ] &&
        [ ! -e "$dir/old/next" ] && [ ! -e "$dir/new/next" ] &&
        mkdir -- "$dir/stage" &&
        mv -T -- "$dir/stage" "$dir/version" &&
        [ -d "$dir/version" ] && [ ! -e "$dir/stage" ] &&
        rmdir -- "$dir/version"
)

probe_archive() (
    dir=$probe_dir/archive
    mkdir -- "$dir" || exit 1
    printf '%s' 'notify-light' > "$dir/member"
    tar -C "$dir" -czf "$dir/sample.tar.gz" member &&
        [ "$(tar -tzf "$dir/sample.tar.gz")" = member ] &&
        listing=$(tar -tvzf "$dir/sample.tar.gz") &&
        case "$listing" in -*) true ;; *) false ;; esac &&
        [ "$(tar -xOzf "$dir/sample.tar.gz" member)" = notify-light ]
)

probe_lock() (
    # Actual fd-based locking must work; the probe never touches a managed lock.
    flock -x -n 8
) 8>"$probe_dir/lock"

# Common CA locations are advisory: curl may use a custom or native trust store.
# The real HTTPS request always enforces TLS verification.
report_ca_store() {
    for ca_file in "${CURL_CA_BUNDLE-}" "${SSL_CERT_FILE-}" \
        /etc/ssl/certs/ca-certificates.crt /etc/pki/tls/certs/ca-bundle.crt /etc/ssl/cert.pem; do
        if [ -n "$ca_file" ] && [ -r "$ca_file" ] && [ -s "$ca_file" ]; then
            printf '  OK       CA certificate bundle detected\n'
            return
        fi
    done
    printf '  WARN     CA bundle not detected; HTTPS requires trusted CA certificates\n' >&2
    printf '           Check your curl trust store or install ca-certificates.\n' >&2
}

show_remediation() {
    [ -n "$packages" ] || return 0
    case "$distro" in
        alpine) command_hint="apk add $packages" ;;
        debian|ubuntu|proxmox|linuxmint|raspbian) command_hint="apt install $packages" ;;
        fedora|rhel|centos|rocky|almalinux) command_hint="dnf install $packages" ;;
        arch|manjaro) command_hint="pacman -S $packages" ;;
        *) command_hint= ;;
    esac
    if [ -n "$command_hint" ]; then
        printf '  Suggested command (run with appropriate privileges):\n    %s\n' "$command_hint" >&2
    else
        printf '  Install compatible utilities using your package manager: %s\n' "$packages" >&2
    fi
}

commands_available() {
    for utility in "$@"; do
        command -v "$utility" >/dev/null 2>&1 || return 1
    done
}

preflight() {
    failures=0
    packages=
    needs_release=false
    needs_switch=false
    needs_integrity=false
    case "$action" in
        check|install|upgrade) needs_release=true; needs_switch=true; needs_integrity=true ;;
        rollback) needs_switch=true; needs_integrity=true ;;
        status) needs_integrity=true ;;
    esac
    info "prerequisites ($action): command availability"
    require_group 'Platform and user identity' coreutils uname id
    require_group 'Ownership, path and link inspection' coreutils stat realpath readlink cat
    require_group 'Version validation' grep grep
    require_group 'Concurrent lifecycle protection' flock flock
    require_group 'Temporary probe and managed file cleanup' coreutils mktemp rm
    if [ "$needs_integrity" = true ]; then
        require_group 'Binary integrity verification' coreutils sha256sum
    fi
    if [ "$needs_switch" = true ]; then
        require_group 'Atomic version switching' coreutils mkdir ln mv rmdir
    fi
    if [ "$needs_release" = true ]; then
        if [ -n "$pr" ]; then
            require_group 'Authenticated GitHub preview download' gh gh
            require_group 'Bounded GitHub requests' coreutils timeout
            require_group 'ZIP artifact inspection and extraction' unzip unzip
            require_group 'Bounded archive decompression' gzip gzip
            require_group 'Exact build metadata comparison' coreutils cmp
        else
            require_group 'HTTPS release download' curl curl
            require_group 'Release signature verification' openssl openssl
            report_ca_store
        fi
        require_group 'Archive inspection and extraction' tar tar
        require_group 'Archive member validation' coreutils sort
        require_group 'Archive entry type validation' gawk awk
        require_group 'Installation layout inspection' findutils find
        require_group 'Version staging and executable permissions' coreutils install chmod
    fi

    # Run each independent probe if its own tools exist, even if another
    # group failed. Never create a managed directory or open a managed lock.
    info "checking available utility capabilities"
    if commands_available mktemp rm; then
        probe_dir=$(mktemp -d) || die "cannot create temporary prerequisite probe"
        if commands_available realpath stat; then
            if ! probe_paths >/dev/null 2>&1; then
                capability_failed 'filesystem path and ownership inspection (realpath/stat)' coreutils
            else
                printf '  OK       Filesystem path and ownership options\n'
            fi
        fi
        if commands_available flock; then
            if ! probe_lock >/dev/null 2>&1; then
                capability_failed 'file descriptor locking (flock)' flock
            else
                printf '  OK       File descriptor locking\n'
            fi
        fi
        if [ "$needs_switch" = true ] && commands_available mkdir ln readlink mv rmdir; then
            if ! probe_filesystem >/dev/null 2>&1; then
                capability_failed 'atomic version switching (mv/ln/readlink)' coreutils
            else
                printf '  OK       Atomic symlink and directory replacement\n'
            fi
        fi
        if [ "$needs_release" = true ] && commands_available mkdir tar; then
            if ! probe_archive >/dev/null 2>&1; then
                if ! commands_available gzip; then
                    capability_failed 'compressed tar support (gzip unavailable)' gzip
                else
                    capability_failed 'tar compressed archive inspection/extraction' tar
                fi
            else
                printf '  OK       Archive inspection and extraction options\n'
            fi
        fi
        rm -rf -- "$probe_dir"
        probe_dir=
    fi
    if [ "$needs_release" = true ] && [ -z "$pr" ]; then
        if commands_available curl grep; then
            if ! ( curl_info=$(curl -q --proto '=https' --proto-redir '=https' --version) &&
                printf '%s\n' "$curl_info" | grep -Eq '^Protocols:.* https( |$)' ) >/dev/null 2>&1; then
                capability_failed 'curl HTTPS protocol and redirect restrictions' curl
            else
                printf '  OK       curl HTTPS protocol and redirect options\n'
            fi
        fi
        if commands_available openssl; then
            if ! openssl pkey -help >/dev/null 2>&1 ||
                ! openssl dgst -help >/dev/null 2>&1; then
                capability_failed 'OpenSSL public-key and signature commands' openssl
            else
                printf '  OK       OpenSSL public-key and signature commands\n'
            fi
        fi
    fi
    if [ "$needs_release" = true ] && [ -n "$pr" ] && commands_available unzip; then
        if ! unzip -Z -h </dev/null >/dev/null 2>&1; then
            capability_failed 'ZIP member inspection (Info-ZIP unzip)' unzip
        else
            printf '  OK       ZIP member inspection options\n'
        fi
    fi
    if [ "$needs_release" = true ] && [ -n "$pr" ] && commands_available gh; then
        if ! gh api --help </dev/null | grep -q -- '--jq'; then
            capability_failed 'GitHub CLI built-in JSON filtering' gh
        else
            printf '  OK       GitHub CLI JSON filtering\n'
        fi
    fi
    if [ "$failures" -ne 0 ]; then
        show_remediation
        die "$failures prerequisite group(s) failed; no installation changes made"
    fi
    info "prerequisites passed"
}
