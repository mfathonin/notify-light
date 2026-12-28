"""Print the authoritative workspace version from the repository root."""

import tomllib
from pathlib import Path

with Path("Cargo.toml").open("rb") as manifest:
    print(tomllib.load(manifest)["workspace"]["package"]["version"])
