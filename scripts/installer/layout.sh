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
    GH_PROMPT_DISABLED=1 GH_DEBUG= GH_PAGER=cat timeout 30 gh auth status --hostname github.com </dev/null >/dev/null 2>&1 ||
        die "preview requires GitHub authentication for this user: gh auth login"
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
        pr*) case "$1" in *[!a-z0-9-]*) return 1 ;; esac
             printf '%s\n' "$1" | grep -Eq '^pr[1-9][0-9]*-[0-9a-f]{40}-[1-9][0-9]*-[1-9][0-9]*$' || return 1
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
