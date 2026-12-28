#!/bin/sh
# Install and manage verified Notify-light releases on Linux AMD64.
# SPDX-License-Identifier: Apache-2.0
set -eu
umask 022

REPO=mfathonin/notify-light
ASSET_TARGET=linux-amd64
action=install
requested=
pr=
rollback_stable=false
preview_helper=
prefix=
scope=
alias_enabled=true
work=
probe_dir=
stage=
link_stage=

info() { printf 'notify-light: %s\n' "$*"; }
die() { printf 'notify-light: error: %s\n' "$*" >&2; exit 1; }
usage() {
    cat <<'HELP'
Usage: install.sh [check|install|upgrade|rollback|status|uninstall] [OPTIONS]

  check                 Check local installation prerequisites without installing.
  install / upgrade     Install the latest published release or --version.
  rollback             Activate the previous verified local version.
  status               Show the current and previous local versions.
  uninstall            Remove managed binaries and links; preserve configuration/data.

Options:
  --version VERSION    Select a release (e.g. 0.0.1 or v0.0.1), or a local rollback target.
  --pr NUMBER          Opt in to the latest successful current PR preview.
  --stable             Roll back to the last locally verified stable release.
  --no-alias           Skip or remove the managed nlight alias on install/upgrade.
  --system             Install/manage system-wide (requires root).
  --user               Install/manage for the current non-root user.
  --prefix DIRECTORY   Use an existing private absolute directory instead.
  --print-release-public-key  Print the embedded verification key.
  -h, --help           Show this help.

Root defaults to system scope; other users must choose a scope interactively
or specify one explicitly. No automatic sudo. Signed install/upgrade requires curl,
OpenSSL and compatible Linux utilities; no GitHub login, gh or jq. Run check
to inspect local prerequisites. Local operations need no network or OpenSSL.
PR previews require gh login, Python 3 and preview.py beside this installer.
Previews are development builds, not signed releases; use only reviewed PRs.
HELP
}

cleanup() {
    [ -z "$probe_dir" ] || rm -rf -- "$probe_dir"
    [ -z "$work" ] || rm -rf -- "$work"
    [ -z "$stage" ] || rm -rf -- "$stage"
    [ -z "$link_stage" ] || rm -rf -- "$link_stage"
}
trap cleanup 0
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

# The embedded project public key is the installer's trust anchor.
# Rotate only through a reviewed change and the documented release signing process.
release_public_key() {
    cat <<'PUBLIC_KEY'
-----BEGIN PUBLIC KEY-----
MIIBojANBgkqhkiG9w0BAQEFAAOCAY8AMIIBigKCAYEAxvI+bI4js7y9M1oX5X3F
bKy310FIcU/ISTfB2sdBRgyyFmtR5TsVTUi5ud2y/V8QJu5iLo/pHueEn1v2YjUD
grqhgMlKWJVPDGXGaiU+Bp1v5LAXIDIlf0uGAM0ANgSo+SpbsbR20ZxqDymAqTtc
eF9SKaagcw2uHgeVJxrLZi4b1mIYOKZbl/HvyDye51zQIvoqT+PDwx4GpWbR7d25
8aoOCF4uPaT0qA53gGZx4zVMjL6svCa9ylToWsutrApeT119dAXrWjhajGFtfDKa
O7R7DN+IPCBVZKIUiAlMdTgqWi3ax60UCTinSXrEPbb1is6NTLHnrtAoPpHYyGu0
0QZnbVYeBr2yz1Dc0ZKdjhimZsoIjvXX+w6ewSQ0abB016847Sfj1STG1jXetwwK
QX7xJWYNF8vCxLYJAIqGlarCXIiMm04BF0OuQEOgKde7SZ6QZS6LQ9ST4PuTbvVl
LVLO/h24dpCuDxy7EScThPn0ZEAjPVTVoLt9XNghdISbAgMBAAE=
-----END PUBLIC KEY-----
PUBLIC_KEY
}

choose_scope() {
    [ -z "$scope" ] || return 0
    if [ "$owner" = 0 ]; then
        scope=system
        return
    fi
    # stdin may carry the script itself (curl | sh); use the controlling terminal.
    # Open in a subshell first to avoid a fatal special-builtin redirection error.
    if ! ( : </dev/tty >/dev/tty ) 2>/dev/null; then
        die "no interactive terminal; specify --system, --user or --prefix"
    fi
    printf '%s\n' 'Running without elevated privileges.' \
        'Choose installation scope:' \
        '  1) System-wide (requires root; recommended for servers)' \
        '  2) User-local (no sudo required)' \
        '  3) Cancel' > /dev/tty
    printf 'Selection [1/2/3]: ' > /dev/tty
    if ! IFS= read -r choice </dev/tty; then die "no selection; no changes made"; fi
    case "$choice" in
        1) scope=system ;;
        2) scope=user ;;
        3) info "cancelled; no changes made"; exit 0 ;;
        *) die "invalid selection; no changes made" ;;
    esac
}

set_scope() {
    [ -z "$scope" ] || die "installation scopes are mutually exclusive"
    scope=$1
}

case "${1-}" in
    check|install|upgrade|rollback|status|uninstall) action=$1; shift ;;
esac
while [ "$#" -gt 0 ]; do
    case "$1" in
        --version) [ "$#" -ge 2 ] || die "--version requires a value"; [ -z "$requested" ] || die "duplicate --version"; [ -n "$2" ] || die "--version requires a value"; requested=$2; shift 2 ;;
        --pr) [ "$#" -ge 2 ] || die "--pr requires a number"; [ -z "$pr" ] || die "duplicate --pr"; pr=$2; case "$pr" in ''|0*|*[!0-9]*) die "invalid PR number" ;; esac; shift 2 ;;
        --stable) [ "$rollback_stable" = false ] || die "duplicate --stable"; rollback_stable=true; shift ;;
        --system) set_scope system; shift ;;
        --user) set_scope user; shift ;;
        --print-release-public-key) [ "$#" -eq 1 ] || die "key inspection takes no arguments"; release_public_key; exit 0 ;;
        --prefix) set_scope prefix; [ "$#" -ge 2 ] || die "--prefix requires a directory"; [ -z "$prefix" ] || die "duplicate --prefix"; [ -n "$2" ] || die "--prefix requires a directory"; prefix=$2; shift 2 ;;
        --no-alias) alias_enabled=false; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done
if [ -n "$pr" ]; then
    case "$action" in check|install|upgrade) ;; *) die "--pr is only for check/install/upgrade" ;; esac
    [ -z "$requested" ] || die "--pr and --version are mutually exclusive"
fi
if [ "$rollback_stable" = true ]; then
    [ "$action" = rollback ] && [ -z "$requested" ] || die "--stable is only for rollback without --version"
fi
case "$action" in
    check|status|uninstall) [ -z "$requested" ] || die "--version is not applicable to $action" ;;
    rollback) [ "$alias_enabled" = true ] || die "--no-alias is only for install/upgrade" ;;
esac
case "$action" in
    check|status|uninstall) [ "$alias_enabled" = true ] || die "--no-alias is only for install/upgrade" ;;
esac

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
            require_group 'Preview metadata and archive validation' python3 python3
        else
            require_group 'HTTPS release download' curl curl
            require_group 'Release signature verification' openssl openssl
            require_group 'Archive inspection and extraction' tar tar
            require_group 'Archive member validation' coreutils sort
            require_group 'Archive entry type validation' gawk awk
            report_ca_store
        fi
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
        if [ "$needs_release" = true ] && [ -z "$pr" ] && commands_available mkdir tar; then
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
    if [ "$failures" -ne 0 ]; then
        show_remediation
        die "$failures prerequisite group(s) failed; no installation changes made"
    fi
    info "prerequisites passed"
}

detect_distribution
info "distribution: $distro"
# Bootstrap commands must be present before scope selection can inspect identity.
# If either is absent, preflight reports every command group and exits.
if ! command -v uname >/dev/null 2>&1 || ! command -v id >/dev/null 2>&1; then
    preflight
fi
[ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] || die "supported platform: Linux AMD64"
owner=$(id -u)

choose_scope
case "$scope" in
    system) [ "$owner" = 0 ] || die "system scope requires root; rerun as root or explicitly with sudo, or use --user; no changes made" ;;
    user) [ "$owner" != 0 ] || die "run --user as the intended non-root user, not root" ;;
esac
info "scope: $scope"
info "platform: $ASSET_TARGET"
preflight
if [ -n "$pr" ]; then
    [ -f "$0" ] || die "preview requires a downloaded installer with preview.py beside it (not piped to sh)"
    case "$0" in */*) preview_helper=${0%/*}/preview.py ;; *) preview_helper=./preview.py ;; esac
    [ -f "$preview_helper" ] || die "preview.py missing; download both scripts from the same reviewed revision"
    GH_PROMPT_DISABLED=1 gh auth status --hostname github.com >/dev/null 2>&1 || die "preview requires GitHub authentication for this user: gh auth login"
    info "WARNING: PR #$pr is an opt-in development build, not a signed release"
fi
case "$scope" in
    prefix)
        case "$prefix" in /*) ;; *) die "--prefix must be an absolute path" ;; esac
        [ -d "$prefix" ] || die "--prefix must be an existing directory"
        prefix=$(realpath -e -- "$prefix")
        [ "$prefix" != / ] || die "use an isolated prefix, not /"
        root=$prefix/notify-light
        bin=$prefix/bin
        ;;
    user)
        case "${HOME-}" in /*) ;; *) die "HOME must be an absolute path" ;; esac
        home=$(realpath -e -- "$HOME") || die "HOME must exist"
        [ "$home" != / ] || die "invalid HOME"
        root=$home/.local/opt/notify-light
        bin=$home/.local/bin
        ;;
    system)
        root=/opt/notify-light
        bin=/usr/local/bin
        ;;
esac
info "location: $root"
info "binary directory: $bin"
versions=$root/versions
canonical=$bin/notify-light
alias_path=$bin/nlight
managed_target=$root/current/notify-light

exists() { [ -e "$1" ] || [ -L "$1" ]; }
owned_link() { [ -L "$1" ] && [ "$(readlink -- "$1")" = "$2" ]; }

normalize_version() {
    value=${1#v}
    case "$value" in ''|*[!0-9.]*) return 1 ;; esac
    printf '%s\n' "$value" | grep -Eq '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' || return 1
    printf 'v%s\n' "$value"
}
normalize_tag() {
    case "$1" in
        pr*) printf '%s\n' "$1" | grep -Eq '^pr[1-9][0-9]*-[0-9a-f]{40}-[1-9][0-9]*-[1-9][0-9]*$' || return 1
             printf '%s\n' "$1" ;;
        *) normalize_version "$1" ;;
    esac
}
if [ -n "$requested" ]; then
    requested=$(normalize_version "$requested") || die "expected a numeric version such as 0.0.1"
fi

# Protect managed paths against accidental adoption or modification by another local user.
trusted_directory() {
    [ -d "$1" ] && [ ! -L "$1" ] || die "not a real directory: $1"
    [ "$(stat -c %u -- "$1")" = "$owner" ] || die "directory has another owner: $1"
    mode=$(stat -c %a -- "$1")
    [ "$((0$mode & 022))" -eq 0 ] || die "directory is group/world writable: $1"
}
regular_owned_file() {
    [ -f "$1" ] && [ ! -L "$1" ] && [ "$(stat -c %u -- "$1")" = "$owner" ] ||
        die "not a managed regular file: $1"
    mode=$(stat -c %a -- "$1")
    [ "$((0$mode & 022))" -eq 0 ] || die "file is group/world writable: $1"
}

# Validate the user-owned ancestors before creating anything. Never adopt symlinks.
if [ "$scope" = prefix ]; then trusted_directory "$prefix"; fi
if [ "$scope" = user ]; then
    trusted_directory "$home"
    for parent in "$home/.local" "$home/.local/opt" "$bin"; do
        if exists "$parent"; then trusted_directory "$parent"; fi
    done
fi

# Lock the managed directory for the entire mutating operation. Keep the lock inode
# after uninstall, so concurrent invocations cannot acquire different locks.
lock_layout() {
    if ! exists "$root"; then
        [ "$action" = install ] || [ "$action" = upgrade ] || die "no managed installation"
        if [ "$scope" = user ]; then
            for parent in "$home/.local" "$home/.local/opt"; do
                if ! exists "$parent"; then mkdir -- "$parent"; fi
                trusted_directory "$parent"
            done
        fi
        mkdir -- "$root"
    fi
    trusted_directory "$root"
    if exists "$root/.lock"; then regular_owned_file "$root/.lock"; fi
    exec 9>> "$root/.lock"
    flock -x 9

    if ! exists "$root/.managed"; then
        [ "$action" = install ] || [ "$action" = upgrade ] || die "no managed installation"
        extras=$(find "$root" -mindepth 1 -maxdepth 1 ! -name .lock -print)
        [ -z "$extras" ] || die "refusing to adopt a nonempty installation directory"
        printf '%s\n' "$REPO" > "$root/.managed"
    fi
    regular_owned_file "$root/.managed"
    [ "$(cat "$root/.managed")" = "$REPO" ] || die "unrecognized installation marker"
    if [ "$action" = install ] || [ "$action" = upgrade ]; then
        if ! exists "$versions"; then mkdir -- "$versions"; fi
        if ! exists "$bin"; then mkdir -p -- "$bin"; fi
    fi
    if exists "$versions"; then trusted_directory "$versions"; fi
    if exists "$bin"; then trusted_directory "$bin"; fi
}

# Accept only our exact relative links and known version-directory layout.
selected() (
    path=$root/$1
    if ! exists "$path"; then return 0; fi
    [ -L "$path" ] || die "unexpected non-link: $path"
    target=$(readlink -- "$path")
    case "$target" in versions/*) ;; *) die "unexpected target for $path" ;; esac
    version=${target#versions/}
    tag=$(normalize_tag "$version") || die "invalid target for $path"
    [ "$version" = "$tag" ] || die "invalid target for $path"
    if [ "$1" = stable ]; then case "$tag" in v*) ;; *) die "invalid stable link" ;; esac; fi
    printf '%s\n' "$tag"
)

digest() {
    output=$(sha256sum < "$1") || return 1
    printf '%s\n' "${output%% *}"
}

verify_local() (
    dir=$versions/$1
    trusted_directory "$dir"
    regular_owned_file "$dir/notify-light"
    regular_owned_file "$dir/.binary-sha256"
    regular_owned_file "$dir/BUILD.json"
    actual=$(digest "$dir/notify-light") || die "cannot hash installed binary"
    [ "$actual" = "$(cat "$dir/.binary-sha256")" ] || die "installed binary integrity check failed"
    installed_version=$("$dir/notify-light" --version) || die "installed executable failed"
    case "$1" in
        pr*)
            regular_owned_file "$dir/.binary-version"
            expected=$(cat "$dir/.binary-version")
            identity=${1#pr}
            number=${identity%%-*}
            rest=${identity#*-}
            source=${rest%%-*}
            short=$(printf '%.12s' "$source")
            printf '%s\n' "$expected" | grep -Eq "^notify-light (0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\+pr\.$number\.$short$" || die "invalid preview version metadata"
            [ "$installed_version" = "$expected" ] || die "installed preview version mismatch"
            ;;
        *) [ "$installed_version" = "notify-light ${1#v}" ] || die "installed version mismatch" ;;
    esac
)

# Atomic replacement in the same filesystem. Never overwrite an unmanaged entry.
switch_link() {
    link_name=$1
    link_tag=$2
    selected "$link_name" >/dev/null || return 1
    link_stage=$(mktemp -d "$root/.link.XXXXXXXX")
    ln -s "versions/$link_tag" "$link_stage/link"
    mv -Tf -- "$link_stage/link" "$root/$link_name"
    rmdir -- "$link_stage"
    link_stage=
}

check_canonical() {
    if exists "$canonical"; then
        owned_link "$canonical" "$managed_target" || die "existing command would be overwritten: $canonical"
    fi
    found=$(command -v notify-light || :)
    if [ -z "$prefix" ] && [ -n "$found" ] && [ "$found" != "$canonical" ]; then
        found_path=$(realpath -e -- "$found" 2>/dev/null || :)
        installed_path=$(realpath -e -- "$managed_target" 2>/dev/null || :)
        [ -n "$installed_path" ] && [ "$found_path" = "$installed_path" ] ||
            die "another notify-light is on PATH: $found"
    fi
}

activate() {
    destination_tag=$1
    verify_local "$destination_tag"
    prior=$(selected current) || die "invalid current link"
    if [ -n "$prior" ] && [ "$prior" != "$destination_tag" ]; then
        if (verify_local "$prior"); then
            switch_link previous "$prior"
            case "$prior:$destination_tag" in v*:pr*) switch_link stable "$prior" ;; esac
        else
            info "previous active version failed verification; preserving existing rollback link"
        fi
    fi
    if ! exists "$canonical"; then ln -s "$managed_target" "$canonical"; fi
    switch_link current "$destination_tag"
    case "$destination_tag" in
        v*) if exists "$root/stable"; then switch_link stable "$destination_tag"; fi ;;
        pr*) info "WARNING: active executable is a development preview" ;;
    esac
    info "active version: $destination_tag"
}

configure_alias() {
    if [ "$alias_enabled" = false ]; then
        if owned_link "$alias_path" "$canonical"; then rm -- "$alias_path"; fi
        return 0
    fi
    if exists "$alias_path"; then
        if owned_link "$alias_path" "$canonical"; then return 0; fi
        info "nlight already exists; leaving it untouched"
        return 0
    fi
    if command -v nlight >/dev/null 2>&1; then
        info "nlight already exists on PATH; leaving it untouched"
        return 0
    fi
    if ln -s "$canonical" "$alias_path"; then
        info "optional alias: $alias_path"
    else
        info "could not create optional nlight alias"
    fi
}

# Public release downloads require no account. The signed checksum binds the
# exact version/target archive name to its contents; never fall back to unsigned.
download_https() {
    curl -q --fail --silent --show-error --location --max-redirs 5 \
        --proto '=https' --proto-redir '=https' --connect-timeout 15 --max-time 300 "$@"
}

download_release() {
    work=$(mktemp -d)
    release_public_key > "$work/release-key.pem"
    openssl pkey -pubin -in "$work/release-key.pem" -noout 2>/dev/null ||
        die "release verification key is not configured; no release can be installed"

    release_base=https://github.com/$REPO/releases
    if [ -n "$requested" ]; then
        tag=$requested
    else
        # GitHub redirects /latest to the latest published stable release tag.
        effective=$(download_https --output /dev/null --write-out '%{url_effective}' "$release_base/latest") ||
            die "could not resolve latest release"
        case "$effective" in
            "$release_base/tag/"*) tag=${effective#"$release_base/tag/"} ;;
            *) die "no published release available" ;;
        esac
    fi
    normalized=$(normalize_version "$tag") || die "invalid published release tag"
    [ "$tag" = "$normalized" ] || die "unexpected release tag"

    archive=notify-light-$tag-$ASSET_TARGET.tar.gz
    info "downloading $tag ($ASSET_TARGET)"
    for asset in SHA256SUMS SHA256SUMS.sig "$archive"; do
        download_https --output "$work/$asset" "$release_base/download/$tag/$asset" ||
            die "release asset unavailable: $asset"
    done

    info "verifying release signature and checksum"
    openssl dgst -sha256 -verify "$work/release-key.pem" \
        -signature "$work/SHA256SUMS.sig" "$work/SHA256SUMS" >/dev/null ||
        die "release signature verification failed"
    expected_hash=$(digest "$work/$archive") || die "cannot hash archive"
    [ "$(cat "$work/SHA256SUMS")" = "$expected_hash  $archive" ] ||
        die "archive checksum mismatch or unexpected checksum manifest"

    # Read only the three regular files expected from our release workflow.
    archive_members=$(tar -tzf "$work/$archive") || die "cannot list archive"
    members=$(printf '%s\n' "$archive_members" | LC_ALL=C sort)
    expected_members=$(printf '%s\n' BUILD.json LICENSE notify-light)
    [ "$members" = "$expected_members" ] || die "unexpected archive members"
    listing=$(tar -tvzf "$work/$archive") || die "cannot inspect archive"
    printf '%s\n' "$listing" | awk 'substr($0,1,1) != "-" { exit 1 }' ||
        die "archive entries must be regular files"
    mkdir "$work/extracted"
    for member in BUILD.json LICENSE notify-light; do
        tar -xOzf "$work/$archive" "$member" > "$work/extracted/$member" || die "extraction failed"
    done
    # BUILD.json is authenticated as part of the archive. The trusted release
    # workflow validates source/channel/target at packaging time, and the exact
    # signed archive name and executable version are checked by the installer.
    chmod 0755 "$work/extracted/notify-light"
    downloaded_version=$("$work/extracted/notify-light" --version) || die "downloaded executable failed"
    [ "$downloaded_version" = "notify-light ${tag#v}" ] ||
        die "downloaded binary version mismatch"
}

download_preview() {
    work=$(mktemp -d)
    python3 -I "$preview_helper" resolve "$pr" "$work"
    tag=$(cat "$work/tag")
    [ "$(normalize_tag "$tag")" = "$tag" ] || die "invalid preview identity"
    case "$tag" in "pr$pr-"*) ;; *) die "preview identity mismatch" ;; esac
    info "downloading PR #$pr preview"
    python3 -I "$preview_helper" download "$pr" "$work"
    expected=$(cat "$work/binary-version")
    [ "$("$work/extracted/notify-light" --version)" = "$expected" ] || die "downloaded preview version mismatch"
}

store_release() {
    destination=$versions/$tag
    incoming_hash=$(digest "$work/extracted/notify-light")
    if exists "$destination"; then
        verify_local "$tag"
        [ "$incoming_hash" = "$(cat "$destination/.binary-sha256")" ] ||
            die "existing version differs; refusing to replace it"
        return 0
    fi
    stage=$(mktemp -d "$versions/.stage.XXXXXXXX")
    chmod 0755 "$stage"
    install -m 0755 "$work/extracted/notify-light" "$stage/notify-light"
    install -m 0644 "$work/extracted/LICENSE" "$stage/LICENSE"
    install -m 0644 "$work/extracted/BUILD.json" "$stage/BUILD.json"
    if [ -n "$pr" ]; then install -m 0644 "$work/binary-version" "$stage/.binary-version"; fi
    printf '%s\n' "$incoming_hash" > "$stage/.binary-sha256"
    mv -T -- "$stage" "$destination"
    stage=
}

# Check reports local tool and path readiness only, independently of release
# availability/signing configuration. Never create a managed layout or lock.
if [ "$action" = check ]; then
    for target in "$root" "$versions" "$bin"; do
        if exists "$target"; then trusted_directory "$target"; fi
    done
    if [ -n "$pr" ]; then
        info "check complete; preview availability not checked; no installation changes made"
    else
        info "check complete; release key and availability not checked; no installation changes made"
    fi
    exit 0
fi

# Local lifecycle operations use only the managed directory and links.
if [ "$action" = status ] && ! exists "$root"; then
    info "not installed"
    exit 0
fi
if [ "$action" = uninstall ] && ! exists "$root"; then
    info "not installed"
    exit 0
fi
# Authenticate the downloaded package before creating installation directories.
case "$action" in
    install|upgrade) if [ -n "$pr" ]; then download_preview; else download_release; fi ;;
esac
lock_layout
case "$action" in
    install|upgrade)
        check_canonical
        selected current >/dev/null
        selected previous >/dev/null
        selected stable >/dev/null
        store_release
        activate "$tag"
        configure_alias
        info "executable: $canonical"
        info "run $canonical doctor to inspect prerequisites"
        case ":$PATH:" in
            *":$bin:"*) ;;
            *) info "add $bin to PATH to use the command by name" ;;
        esac
        ;;
    rollback)
        check_canonical
        rollback_tag=$requested
        current=$(selected current) || die "invalid current link"
        if [ "$rollback_stable" = true ]; then
            case "$current" in v*) rollback_tag=$current ;; *) rollback_tag=$(selected stable) || die "invalid stable link" ;; esac
            [ -n "$rollback_tag" ] || die "no saved stable version; install a signed release"
        elif [ -z "$rollback_tag" ]; then
            rollback_tag=$(selected previous) || die "invalid previous link"
        fi
        case "$current:$rollback_tag" in v*:pr*) die "returning to a preview requires explicit --pr opt-in" ;; esac
        [ -n "$rollback_tag" ] || die "no previous installed version; specify --version"
        activate "$rollback_tag"
        ;;
    status)
        current=$(selected current) || die "invalid current link"
        previous=$(selected previous) || die "invalid previous link"
        info "current: ${current:-none}"
        info "previous: ${previous:-none}"
        stable=$(selected stable) || die "invalid stable link"
        if [ -n "$stable" ]; then info "last stable: $stable"; fi
        case "$current" in pr*) info "WARNING: active executable is a development preview" ;; esac
        if [ -n "$current" ]; then verify_local "$current"; fi
        ;;
    uninstall)
        selected current >/dev/null
        selected previous >/dev/null
        selected stable >/dev/null
        if owned_link "$alias_path" "$canonical"; then rm -- "$alias_path"; fi
        if owned_link "$canonical" "$managed_target"; then rm -- "$canonical"; fi
        rm -f -- "$root/current" "$root/previous" "$root/stable"
        rm -rf -- "$versions"
        info "managed binaries removed; configuration and persistent data preserved"
        ;;
esac
