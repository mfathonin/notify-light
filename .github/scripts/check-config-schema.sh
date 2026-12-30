#!/usr/bin/env bash
# Optional developer acceptance check; not invoked by required CI or releases.
# Run from the repository root against an already built executable.
set -euo pipefail

bin="${1:?pass the compiled executable path}"
python3 .github/scripts/config-schema.py --check

for schema in config fragment backends layouts presets devices; do
  "$bin" config schema "$schema" | cmp "schemas/v1/$schema.json" -
done

echo "Generated and embedded editor schemas match."
