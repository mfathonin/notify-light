#!/usr/bin/env python3
"""Synchronize the exact public distribution files without building binaries."""
# SPDX-License-Identifier: Apache-2.0

import argparse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIST = ROOT / "dist"
FILES = {"install.sh": "scripts/install.sh"}
FILES.update({
    f"schema/v1/{name}.json": f"schemas/v1/{name}.json"
    for name in ("config", "fragment", "backends", "layouts", "presets", "devices")
})
DIRECTORIES = {"schema", "schema/v1"}


def validate_layout():
    # Do not silently delete or publish unrelated files in the public tree.
    if DIST.is_symlink() or (DIST.exists() and not DIST.is_dir()):
        raise SystemExit("dist must be a real directory")
    for entry in DIST.rglob("*"):
        name = entry.relative_to(DIST).as_posix()
        if entry.is_symlink() or not (
            (name in FILES and entry.is_file())
            or (name in DIRECTORIES and entry.is_dir())
        ):
            raise SystemExit(f"unexpected public distribution entry: {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if public files differ")
    args = parser.parse_args()

    validate_layout()
    for destination, source in FILES.items():
        expected = (ROOT / source).read_bytes()
        path = DIST / destination
        if args.check:
            if not path.is_file() or path.read_bytes() != expected:
                raise SystemExit(f"stale or missing dist/{destination}; run python3 scripts/build-dist.py")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(expected)

    print("Public distribution matches canonical sources.")


if __name__ == "__main__":
    main()
