set -eu
umask 022

REPO=mfathonin/notify-light
ASSET_TARGET=linux-amd64
action=install
requested=
pr=
rollback_stable=false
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
PR previews require authenticated gh and compatible unzip, tar and gzip.
Neither Python nor jq is required. The installer works from a file or stdin.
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
