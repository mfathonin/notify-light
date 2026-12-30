#!/usr/bin/env bash
# Package a prebuilt Linux AMD64 executable; never builds or installs it.
set -euo pipefail

binary="${1:?binary path required}"
channel="${2:?preview or release required}"
name="${3:?archive basename required}"
dest="${4:?output directory required}"

[[ "$channel" == preview || "$channel" == release ]]
[[ "$name" =~ ^notify-light-[a-zA-Z0-9._-]+-linux-amd64$ ]]
[[ -x "$binary" ]]
[[ "${GITHUB_SHA:?source SHA required}" =~ ^[0-9a-f]{40}$ ]]
[[ "${GITHUB_RUN_ID:?run ID required}" =~ ^[0-9]+$ ]]
[[ "${GITHUB_RUN_ATTEMPT:?run attempt required}" =~ ^[0-9]+$ ]]

# Inspect the ELF successfully before evaluating its architecture and linkage.
# An inspection failure must not be mistaken for an absent interpreter or dependency.
elf_header="$(LC_ALL=C readelf -h "$binary")"
program_headers="$(LC_ALL=C readelf -l "$binary")"
dynamic_section="$(LC_ALL=C readelf -d "$binary")"

if ! grep -Fq 'Advanced Micro Devices X86-64' <<< "$elf_header"; then
  echo 'error: binary is not AMD64' >&2
  exit 1
fi
if grep -Fq 'INTERP' <<< "$program_headers"; then
  echo 'error: binary has a dynamic interpreter' >&2
  exit 1
fi
if grep -Fq '(NEEDED)' <<< "$dynamic_section"; then
  echo 'error: binary has shared library dependencies' >&2
  exit 1
fi

# Verify the agent version against the workspace manifest.
version="$(python3 .github/scripts/workspace-version.py)"
expected_version=$version
if [[ -n "${NOTIFY_LIGHT_PR:-}" ]]; then
  [[ "$channel" == preview && "$NOTIFY_LIGHT_PR" =~ ^[1-9][0-9]*$ ]]
  [[ "$NOTIFY_LIGHT_SOURCE_SHA" == "$GITHUB_SHA" ]]
  expected_version="$version+pr.$NOTIFY_LIGHT_PR.${GITHUB_SHA:0:12}"
fi
[[ "$("$binary" --version)" == "notify-light $expected_version" ]]

# Stage a stripped copy with the license and build metadata.
mkdir -p "$dest"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
install -m 0755 "$binary" "$stage/notify-light"
strip --strip-unneeded "$stage/notify-light"
[[ "$("$stage/notify-light" --version)" == "notify-light $expected_version" ]]
cat LICENSE THIRD_PARTY_LICENSES.txt > "$stage/LICENSE"
export BUILD_VERSION="$version" BUILD_CHANNEL="$channel"
python3 - "$stage/BUILD.json" <<'PY'
import json
import os
import sys

# Preview installation validates this canonical JSON format byte-for-byte.
# Coordinate schema/format changes with scripts/installer/preview.sh.
data = {
    "version": os.environ["BUILD_VERSION"],
    "channel": os.environ["BUILD_CHANNEL"],
    "target": "x86_64-unknown-linux-musl",
    "source_sha": os.environ["GITHUB_SHA"],
    "pr_head_sha": os.environ.get("PR_HEAD_SHA") or None,
    "pr_number": os.environ.get("NOTIFY_LIGHT_PR") or None,
    "run_id": os.environ["GITHUB_RUN_ID"],
    "run_attempt": os.environ["GITHUB_RUN_ATTEMPT"],
}
with open(sys.argv[1], "w", encoding="utf-8") as output:
    json.dump(data, output, indent=2)
    output.write("\n")
PY

# Create the archive and verify the generated checksum.
tar -C "$stage" -czf "$dest/$name.tar.gz" notify-light LICENSE BUILD.json
(cd "$dest" && sha256sum "$name.tar.gz" > SHA256SUMS && sha256sum -c SHA256SUMS)

