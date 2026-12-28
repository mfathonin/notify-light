#!/bin/sh
# Install and manage verified Notify-light releases on Linux AMD64.
# SPDX-License-Identifier: Apache-2.0
set -eu
umask 022

REPO=mfathonin/notify-light
TARGET=x86_64-unknown-linux-musl
ASSET_TARGET=linux-amd64
action=install
requested=
prefix=
alias_enabled=true
work=
stage=
link_stage=

info() { printf 'notify-light: %s\n' "$*"; }
die() { printf 'notify-light: error: %s\n' "$*" >&2; exit 1; }
usage() {
    cat <<'HELP'
Usage: install.sh [install|upgrade|rollback|status|uninstall] [OPTIONS]

  install / upgrade     Install the latest published release or --version.
  rollback             Activate the previous verified local version.
  status               Show the current and previous local versions.
  uninstall            Remove managed binaries and links; preserve configuration/data.

Options:
  --version VERSION    Select a release (e.g. 0.0.1 or v0.0.1), or a local rollback target.
  --no-alias           Skip or remove the managed nlight alias on install/upgrade.
  --prefix DIRECTORY   Use an existing private absolute directory instead of system paths.
  -h, --help           Show this help.

System install requires root. Install/upgrade requires authenticated GitHub CLI
with attestation verification support, jq and GNU/Linux utilities. Local
rollback/status/uninstall do not require GitHub access.
HELP
}

cleanup() {
    [ -z "$work" ] || rm -rf -- "$work"
    [ -z "$stage" ] || rm -rf -- "$stage"
    [ -z "$link_stage" ] || rm -rf -- "$link_stage"
}
trap cleanup 0
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

case "${1-}" in
    install|upgrade|rollback|status|uninstall) action=$1; shift ;;
esac
while [ "$#" -gt 0 ]; do
    case "$1" in
        --version) [ "$#" -ge 2 ] || die "--version requires a value"; [ -z "$requested" ] || die "duplicate --version"; [ -n "$2" ] || die "--version requires a value"; requested=$2; shift 2 ;;
        --prefix) [ "$#" -ge 2 ] || die "--prefix requires a directory"; [ -z "$prefix" ] || die "duplicate --prefix"; [ -n "$2" ] || die "--prefix requires a directory"; prefix=$2; shift 2 ;;
        --no-alias) alias_enabled=false; shift ;;
        -h|--help) usage; exit 0 ;;
        *) die "unknown argument: $1" ;;
    esac
done
case "$action" in
    status|uninstall) [ -z "$requested" ] || die "--version is not applicable to $action" ;;
    rollback) [ "$alias_enabled" = true ] || die "--no-alias is only for install/upgrade" ;;
esac
case "$action" in
    status|uninstall) [ "$alias_enabled" = true ] || die "--no-alias is only for install/upgrade" ;;
esac

[ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] || die "supported platform: Linux AMD64"
owner=$(id -u)

# The explicit prefix mode is also useful for isolated, unprivileged acceptance checks.
if [ -n "$prefix" ]; then
    case "$prefix" in /*) ;; *) die "--prefix must be an absolute path" ;; esac
    [ -d "$prefix" ] || die "--prefix must be an existing directory"
    prefix=$(realpath -e -- "$prefix")
    [ "$prefix" != / ] || die "use an isolated prefix, not /"
    root=$prefix/notify-light
    bin=$prefix/bin
else
    [ "$owner" = 0 ] || die "system installation requires root; use sudo or --prefix"
    root=/opt/notify-light
    bin=/usr/local/bin
fi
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

if [ -n "$prefix" ]; then trusted_directory "$prefix"; fi

require_commands() {
    for command in "$@"; do
        command -v "$command" >/dev/null 2>&1 || die "required command missing: $command"
    done
}

# Lock the managed directory for the entire mutating operation. Keep the lock inode
# after uninstall, so concurrent invocations cannot acquire different locks.
lock_layout() {
    require_commands flock stat realpath
    if ! exists "$root"; then
        [ "$action" = install ] || [ "$action" = upgrade ] || die "no managed installation"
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
    tag=$(normalize_version "$version") || die "invalid target for $path"
    [ "$version" = "$tag" ] || die "invalid target for $path"
    printf '%s\n' "$tag"
)

digest() {
    output=$(sha256sum < "$1") || return 1
    printf '%s\n' "${output%% *}"
}

verify_local() {
    dir=$versions/$1
    trusted_directory "$dir"
    regular_owned_file "$dir/notify-light"
    regular_owned_file "$dir/.binary-sha256"
    regular_owned_file "$dir/BUILD.json"
    actual=$(digest "$dir/notify-light") || die "cannot hash installed binary"
    [ "$actual" = "$(cat "$dir/.binary-sha256")" ] || die "installed binary integrity check failed"
    installed_version=$("$dir/notify-light" --version) || die "installed executable failed"
    [ "$installed_version" = "notify-light ${1#v}" ] || die "installed version mismatch"
}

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
        else
            info "previous active version failed verification; preserving existing rollback link"
        fi
    fi
    if ! exists "$canonical"; then ln -s "$managed_target" "$canonical"; fi
    switch_link current "$destination_tag"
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

# Release selection and downloads always use the fixed project/host.
download_release() {
    require_commands gh jq tar sha256sum grep sort
    export GH_HOST=github.com GH_PROMPT_DISABLED=1 GH_PAGER=cat
    unset GH_REPO
    gh auth status --hostname github.com >/dev/null 2>&1 ||
        die "GitHub CLI authentication is required for release verification (gh auth login)"
    if [ -n "$requested" ]; then
        tag=$(gh release view "$requested" --repo "$REPO" --json tagName,isDraft,isPrerelease \
            --jq 'select(.isDraft == false and .isPrerelease == false) | .tagName') ||
            die "release unavailable: $requested"
        [ "$tag" = "$requested" ] || die "requested published release not found"
    else
        tag=$(gh release view --repo "$REPO" --json tagName,isDraft,isPrerelease \
            --jq 'select(.isDraft == false and .isPrerelease == false) | .tagName') ||
            die "no published release available"
    fi
    normalized=$(normalize_version "$tag") || die "invalid published release tag"
    [ "$tag" = "$normalized" ] || die "unexpected release tag"
    source_sha=$(gh api --hostname github.com "repos/$REPO/commits/$tag" --jq .sha) ||
        die "could not resolve release tag"
    case "$source_sha" in *[!0-9a-f]*|'') die "invalid release commit" ;; esac
    [ "${#source_sha}" -eq 40 ] || die "invalid release commit"

    archive=notify-light-$tag-$ASSET_TARGET.tar.gz
    work=$(mktemp -d)
    info "downloading $tag ($ASSET_TARGET)"
    gh release download "$tag" --repo "$REPO" --dir "$work" \
        --pattern "$archive" --pattern SHA256SUMS || die "release download failed"
    [ -f "$work/$archive" ] && [ -f "$work/SHA256SUMS" ] || die "release assets missing"

    # Both files must be authenticated against the release tag's commit.
    info "verifying signed provenance and checksum"
    for asset in "$archive" SHA256SUMS; do
        gh attestation verify "$work/$asset" --repo "$REPO" \
            --signer-workflow "$REPO/.github/workflows/release.yml" \
            --source-ref refs/heads/main --source-digest "$source_sha" \
            --deny-self-hosted-runners || die "artifact provenance verification failed"
    done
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
    jq -e --arg version "${tag#v}" --arg target "$TARGET" --arg sha "$source_sha" \
        '.version == $version and .channel == "release" and .target == $target and .source_sha == $sha and .pr_head_sha == null' \
        "$work/extracted/BUILD.json" >/dev/null || die "release metadata mismatch"
    chmod 0755 "$work/extracted/notify-light"
    downloaded_version=$("$work/extracted/notify-light" --version) || die "downloaded executable failed"
    [ "$downloaded_version" = "notify-light ${tag#v}" ] ||
        die "downloaded binary version mismatch"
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
    printf '%s\n' "$incoming_hash" > "$stage/.binary-sha256"
    mv -T -- "$stage" "$destination"
    stage=
}

# Local lifecycle operations use only the managed directory and links.
if [ "$action" = status ] && ! exists "$root"; then
    info "not installed"
    exit 0
fi
if [ "$action" = uninstall ] && ! exists "$root"; then
    info "not installed"
    exit 0
fi
lock_layout
case "$action" in
    install|upgrade)
        check_canonical
        selected current >/dev/null
        selected previous >/dev/null
        download_release
        store_release
        activate "$tag"
        configure_alias
        info "executable: $canonical"
        info "run $canonical doctor to inspect prerequisites"
        ;;
    rollback)
        check_canonical
        rollback_tag=$requested
        if [ -z "$rollback_tag" ]; then rollback_tag=$(selected previous) || die "invalid previous link"; fi
        [ -n "$rollback_tag" ] || die "no previous installed version; specify --version"
        activate "$rollback_tag"
        ;;
    status)
        current=$(selected current) || die "invalid current link"
        previous=$(selected previous) || die "invalid previous link"
        info "current: ${current:-none}"
        info "previous: ${previous:-none}"
        if [ -n "$current" ]; then verify_local "$current"; fi
        ;;
    uninstall)
        selected current >/dev/null
        selected previous >/dev/null
        if owned_link "$alias_path" "$canonical"; then rm -- "$alias_path"; fi
        if owned_link "$canonical" "$managed_target"; then rm -- "$canonical"; fi
        rm -f -- "$root/current" "$root/previous"
        rm -rf -- "$versions"
        info "managed binaries removed; configuration and persistent data preserved"
        ;;
esac
