#!/usr/bin/env bash
set -euo pipefail
bin="${1:?pass the compiled executable path}"
version="$("$bin" --version)"
expected="$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')"
[[ "$version" == "notify-light $expected" ]]
[[ "$version" == "$("$bin" -v)" ]]
diff <("$bin" --help) <("$bin" -h)
diff <("$bin" status --help) <("$bin" status -h)
temp="$(mktemp -d)"
trap 'rm -rf "$temp"' EXIT
ln -s "$bin" "$temp/nlight"
[[ "$("$temp/nlight" -v)" == "$version" ]]
"$temp/nlight" -h | grep -F 'Usage: nlight'
touch "$temp/config.toml"
"$bin" status -c "$temp/config.toml" --json | python3 -c 'import json,sys; d=json.load(sys.stdin); assert d["runtime"]=="not_implemented" and d["config"]["state"]=="readable" and not d["config"]["content_validated"]'
"$bin" doctor --no-color -c "$temp/config.toml"
set +e
"$bin" status --config "$temp/missing.toml" --json >"$temp/report.json"
missing=$?
"$bin" not-a-command
usage=$?
set -e
[[ "$missing" == 3 && "$usage" == 2 ]]
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["result"]=="error" and d["config"]["state"]=="missing"' "$temp/report.json"
