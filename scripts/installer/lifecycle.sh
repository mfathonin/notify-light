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
