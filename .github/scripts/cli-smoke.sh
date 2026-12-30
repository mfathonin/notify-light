#!/usr/bin/env bash
# Verify the essential CLI contracts of a prebuilt executable.

set -euo pipefail

bin="${1:?pass the compiled executable path}"
version="$("$bin" --version)"
expected="$(python3 .github/scripts/workspace-version.py)"
if [[ -n "${NOTIFY_LIGHT_PR:-}" ]]; then
  expected="$expected+pr.$NOTIFY_LIGHT_PR.${NOTIFY_LIGHT_SOURCE_SHA:0:12}"
fi
[[ "$version" == "notify-light $expected" ]]
[[ "$version" == "$("$bin" -v)" ]]

# Check help flag aliases.
diff <("$bin" --help) <("$bin" -h)
diff <("$bin" status --help) <("$bin" status -h)

# Verify invocation through the optional nlight alias.
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT
ln -s "$bin" "$temp/nlight"
[[ "$("$temp/nlight" -v)" == "$version" ]]
"$temp/nlight" -h | grep -F 'Usage: nlight'

# Verify readable configuration and diagnostics.
printf "schema_version = 1\n" > "$temp/config.toml"
"$bin" status -c "$temp/config.toml" --json | python3 -c 'import json,sys; d=json.load(sys.stdin); assert d["runtime"]=="not_implemented" and d["config"]["state"]=="readable" and d["config"]["content_validated"]'
"$bin" doctor --no-color -c "$temp/config.toml"

# Capture expected failure exit codes before restoring fail-fast mode.
set +e
"$bin" status --config "$temp/missing.toml" --json >"$temp/report.json"
missing=$?
"$bin" not-a-command
usage=$?
set -e
[[ "$missing" == 3 && "$usage" == 2 ]]
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["result"]=="error" and d["config"]["state"]=="missing"' "$temp/report.json"


# Verify the distributed editor schema matches the generated files and is
# available from the prebuilt artifact without network or extra dependencies.
python3 .github/scripts/config-schema.py --check
for schema in config fragment backends layouts presets devices; do
  "$bin" config schema "$schema" > "$temp/schema.json"
  cmp "schemas/v1/$schema.json" "$temp/schema.json"
done
