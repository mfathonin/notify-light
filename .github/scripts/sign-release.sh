#!/usr/bin/env bash
# Sign the exact release checksum after CI provenance verification.
set -euo pipefail
umask 077

manifest="${1:?checksum manifest required}"
[[ -f "$manifest" ]]
: "${RELEASE_SIGNING_KEY:?configure the release signing secret before creating a draft}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
printf '%s\n' "$RELEASE_SIGNING_KEY" > "$work/private.pem"
unset RELEASE_SIGNING_KEY
sh scripts/install.sh --print-release-public-key > "$work/public.pem"
openssl pkey -pubin -in "$work/public.pem" -noout
openssl dgst -sha256 -sign "$work/private.pem" -out "$work/signature" "$manifest"
# A mismatched key must never produce a draft release.
openssl dgst -sha256 -verify "$work/public.pem" -signature "$work/signature" "$manifest"
install -m 0644 "$work/signature" "$manifest.sig"
