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

    extract_archive "$work/$archive" z
    # BUILD.json is authenticated as part of the archive. The trusted release
    # workflow validates source/channel/target at packaging time, and the exact
    # signed archive name and executable version are checked by the installer.
    downloaded_version=$("$work/extracted/notify-light" --version) || die "downloaded executable failed"
    [ "$downloaded_version" = "notify-light ${tag#v}" ] ||
        die "downloaded binary version mismatch"
}
