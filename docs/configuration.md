# Local configuration

Configuration is independent from installation, and is never created by the
installer. The default file is `/etc/notify-light/config.toml`; use `-c PATH`
to select another, including a user-owned file for non-root operation. No
automatic privilege escalation, service startup, mode change or LED write occurs.

## Initialize

With OpenRGB running on loopback, select a discovered linear 15-LED zone:

```sh
nlight init
nlight config validate
nlight doctor
nlight doctor --hardware
nlight preview --progress 50
nlight preview --progress 50 --apply
nlight test
nlight benchmark
```

The wizard prompts for the endpoint, zone and confirmation. It records the
controller name, serial when available, and zone name; it refuses ambiguous
identities. Set Direct mode separately before writes. Run `nlight init --defaults`
for an offline template with no physical target selected; edit the configuration
to bind hardware before applying, or use explicit indices. Existing files are
never overwritten. Use `--dry-run` to inspect proposed files; combine with
`--defaults` for an entirely offline dry run. Without `--defaults` a terminal
is required. New files use owner-only permissions on Unix.

## Example

The following example uses fictional controller and zone names. Replace them
with the exact names discovered by `nlight devices`. The serial field is optional.

```toml
schema_version = 1

[defaults]
target = "rack"

[backends.local]
endpoint = "127.0.0.1:6742"

[layouts.ring]
led_count = 15
start_offset = 1
direction = "forward"

[presets.normal]
idle_color = "#B7972D"
active_color = "#2563EB"
base_brightness = 43
boundary_opacity = 60
fps = 20

[devices.rack]
backend = "local"
layout = "ring"
preset = "normal"
controller = "Example controller"
zone = "Example zone"
# serial = "optional exact serial"
```

All IDs within a section must be unique. Device references must resolve.
The endpoint must be a numeric loopback socket address with nonzero port.
The reference layout supports exactly 15 LEDs and offsets 0–14. Colors are
raw RGB hex strings; brightness and boundary opacity are percentages 0–100.
FPS is 1–30. Reverse direction mirrors the offset around LED 0. Generic
layouts and color calibration remain later milestones.

## Multiple files

```sh
nlight init --defaults --modular -c ./config.toml
```

The root holds schema version, default target and an explicit include list:

```toml
schema_version = 1
include = ["backends.toml", "layouts.toml", "presets.toml", "devices.toml"]

[defaults]
# target = "rack"
```

Fragments contain only the named section tables above. Files are relative to
the root directory; no globbing, nested includes, parent traversal, outside
symlinks or silent replacement. Limits: 16 fragments and 256 KiB per file.
Duplicate entries are rejected, not merged field-by-field. Initialization
checks all destination paths and creates fragments before the root. On ordinary
write failure it attempts to remove files created by that invocation. Do not edit
the configuration directory concurrently with initialization.

## Resolution

1. Explicit CLI overrides (`--target`, `--endpoint`, `--device`, `--zone`,
   `--direction`, `--fps` where applicable).
2. Selected logical device's backend, layout and preset.
3. Built-in reference defaults (or the named `reference` backend/layout/preset
   when no device is selected).

The default logical target can be changed in `[defaults]`. Numeric device/zone
overrides apply to the chosen controller; named selectors resolve on each fresh
SDK connection and fail closed when missing or ambiguous. An explicit controller
index overrides its configured name and serial; the zone still defaults to the
configured name unless overridden too. No implicit device-index-zero selection.

A missing implicit default file permits the previous offline preview and
explicit-index hardware workflows. Missing explicit config, malformed TOML,
unknown fields, unsupported schema versions or invalid references fail before
hardware access. Offline config validation is not a hardware guarantee.
The opt-in hardware doctor checks discovery, target shape and Direct mode
without submitting frames. No persistent runtime or automatic power management
is introduced here.

## Dependencies

The core uses Serde and TOML to avoid a custom parser; versions and transitive
dependencies are locked in Cargo.lock. These are compiled into the native
executable, not installed on the host. The same Linux AMD64 MUSL release
and installer remain in use. The [third-party license notices](../THIRD_PARTY_LICENSES.txt) are bundled in the existing archive LICENSE member; update notices when changing the lockfile.
