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
identities. Set Direct mode separately before writes. Run `nlight init --offline`
to generate an unbound configuration without connecting to OpenRGB or prompting.
It uses the same layout and preset defaults as interactive initialization. Edit
the configuration to bind hardware before applying, or use explicit device and
zone indices. Offline initialization does not enable offline hardware control.
Existing files are never overwritten. Initialization writes one TOML file, beginning
with the optional editor schema directive and then `schema_version` as the first
configuration property. Use `--dry-run` to inspect the proposed configuration;
combine with `--offline` for an entirely offline dry run. Without `--offline`
a terminal is required. New files use owner-only permissions on Unix.

## Editor completion and validation

Use an existing TOML language server with JSON Schema support, such as Taplo
(Even Better TOML in VS Code, or Taplo through your editor's LSP configuration).
New configurations include an editor-only comment; existing configs can add
it before the first property without changing the configuration format.

```toml
#:schema https://projects.nararya.id/notify-light/schema/v1/config.json
schema_version = 1
```

The public URL is a convenience alias for the current reviewed v1 schema.
It may change during pre-1.0 development. For a schema matching a particular
executable, export the embedded version; the command never reads a config,
contacts OpenRGB, uses the network or writes files itself:

```sh
nlight config schema > notify-light.schema.json
nlight config schema fragment > notify-light-fragment.schema.json
```

Store the exported files alongside the documents you edit (or use an editor
schema association), and change the header comment to:

```toml
#:schema ./notify-light.schema.json
schema_version = 1
```

For a fragment, use `#:schema ./notify-light-fragment.schema.json` and omit
`schema_version`. Paths in these comments are relative to the edited
document. Export `backends`, `layouts`, `presets` or `devices` for a fragment
dedicated to one section; the generic `fragment` supports any combination.
No empty fragment files or schema files are created by init. In an offline
editor, export a local schema and replace the public directive before opening
the TOML. `init --offline` itself never performs network access.

The public endpoints (once the project domain redirect is configured) are:

- `https://projects.nararya.id/notify-light/schema/v1/config.json`
- `https://projects.nararya.id/notify-light/schema/v1/fragment.json`
- `https://projects.nararya.id/notify-light/schema/v1/{backends,layouts,presets,devices}.json`

The canonical self-contained Draft 7 files are in [schemas/v1](../schemas/v1). Starting with v0.1.1, the release tag also contains byte-identical public copies at `dist/schema/v1/`. After regenerating the canonical schemas, run `python3 scripts/build-dist.py` and commit the updated copies; CI rejects stale or unexpected distribution files.
Use an immutable reviewed commit or release tag in GitHub raw URLs when
pinning a specific revision. The schema is advisory, not an authorization or
runtime input. Editors may fetch the URL and cache it; diagnostic timing and
completion support depend on the editor/LSP. JSON Schema validates individual
documents; it cannot load notify-light includes or resolve cross-file IDs,
detect all endpoint conflicts, or check actual hardware. The CLI remains
authoritative, and saving a file does not apply it to hardware.

To validate the complete root and included fragments on save, configure your
editor's optional save task or lint integration to run:

```sh
nlight config validate -c /path/to/config.toml
```

This does not wake OpenRGB. Use the root path even when saving a fragment.
No editor-specific hooks are installed by notify-light, and the current CLI
does not emit line-level semantic diagnostics.

Developers regenerate the checked-in schema files with
`python3 .github/scripts/config-schema.py`. The generator reads Rust field
names, enum values and selected constants and provides explicit descriptions
and semantic bounds; changes to custom validation must also update the
generator. As a focused manual developer check, compare generated and embedded
schemas from the repository root against a matching prebuilt executable:

```sh
bash .github/scripts/check-config-schema.sh /path/to/notify-light
```

This is intentionally separate from required CI and release smoke checks until
formal testing is introduced in v0.3.

## Example

The following example uses fictional controller and zone names. Replace them
with the exact names discovered by `nlight devices`. The serial field is optional.

```toml
schema_version = 1

[defaults]
target = "default"

[backends.openrgb]
endpoint = "127.0.0.1:6742"

[layouts.ring]
led_count = 15
start_offset = 1
direction = "forward"

[presets.default]
idle_color = "#B7972D"
active_color = "#2563EB"
base_brightness = 43
boundary_opacity = 60
fps = 20

[presets.default.completion]
color = "#22C55E"
duration_ms = 4500
repetitions = 3

[devices.default]
backend = "openrgb"
layout = "ring"
preset = "default"
controller = "Example controller"
zone = "Example zone"
# serial = "optional exact serial"
```

All IDs within a section must be unique. Device references must resolve.
The endpoint must be a numeric loopback socket address with nonzero port.
The reference layout supports exactly 15 LEDs and offsets 0–14. Colors are
raw RGB hex strings; brightness and boundary opacity are percentages 0–100.
FPS is 1–30. Reverse direction mirrors the offset around LED 0. Generic
layouts and comprehensive color calibration remain later milestones.

## Per-device output correction

An optional `color_correction` on a logical device changes software-rendered
RGB values immediately before they are sent to hardware. It defaults to `none`;
existing configurations retain their behavior. `sixbit` clears the lowest two
bits of each RGB channel, yielding values in multiples of four. For example,
`#B7972D` is sent as `#B4942C`. Very dim values from 1 to 3 become zero.

```toml
[devices.default]
# Keep the existing backend, layout, preset, controller and zone fields here.
color_correction = "sixbit"
```

This opt-in can work around color bleed reported on some MSI JRAINBOW2 headers;
see [OpenRGB issue 2836](https://gitlab.com/CalcProgrammer1/OpenRGB/-/issues/2836)
and [upstream merge request 3914](https://gitlab.com/CalcProgrammer1/OpenRGB/-/merge_requests/3914).
Verify the result on your own hardware. Disable it by removing the field or
setting it to `none`. It changes only frames sent by notify-light; other
OpenRGB clients and hardware-native effects are unaffected. Offline previews
show the uncorrected logical frame.

The correction belongs to the selected logical device. Explicit `--endpoint`,
`--device`, or `--zone` overrides bypass it because they may select different
hardware; select a configured device via `--target` to use its correction.
OpenRGB is currently the only implemented backend. The correction function is
transport-independent for reuse in future WLED software-frame output, but WLED
and its native-effect behavior are not implemented or verified.

## Completion effect

The optional completion table is part of each visual preset. Old configurations
remain valid and use the defaults shown above; individual fields may also be
omitted. Newly initialized configurations include these defaults.

- `color`: raw peak success RGB color. Each breath crossfades between the
  preset's dimmed idle color (idle RGB scaled by `base_brightness`) and this
  success color; the default base is #4F4113 (43% of #B7972D).
- `duration_ms`: total animation time, including a 250 ms entry from full
  progress and a 500 ms return to the exact idle color. Accepts 1500–7000 ms.
- `repetitions`: 1–5 full breathing cycles, each at least 750 ms. For example,
  five cycles require at least 4500 ms. The CLI validates this relationship.
- The enclosing preset's `fps` controls sampling (default 20); low rates
  can miss peaks. `base_brightness` controls the shared dimmed idle base,
  not a global brightness cap; a value of 0 permits a black trough.
  `boundary_opacity` affects progress only. The final idle frame uses the
  unscaled idle color.

Use `nlight preview --complete` to inspect the timeline offline, or add
`--apply` to run it on the selected device. No native OpenRGB mode change is
made. The time limit covers rendering, not connection or cleanup latency.

## Multiple files

Start with a single file. When it grows, optionally move complete section
entries into user-managed fragments and list their paths explicitly in the
root. Initialization does not create empty fragments or directories.
For example:

```text
config.toml
conf.d/
  devices.toml
  layouts.toml
  presets.toml
```

Keep the schema version as the first property of the root (after any editor
header comment), followed by the
explicit include list and any root tables:

```toml
schema_version = 1
include = ["conf.d/devices.toml", "conf.d/layouts.toml", "conf.d/presets.toml"]

[defaults]
target = "default"

[backends.openrgb]
endpoint = "127.0.0.1:6742"
```

Fragments contain only the named section tables above. Files are relative to
the root directory; no globbing, nested includes, parent traversal, outside
symlinks or silent replacement. Limits: 16 fragments and 256 KiB per file.
Duplicate entries are rejected, not merged field-by-field. Each fragment contains
only complete entries (for example, `[devices.default]`), not a schema version
or an include list. The root must not repeat entries moved to fragments.
Run `nlight config validate` after reorganizing. Previously generated modular
configurations remain readable.

## Resolution

1. Explicit CLI overrides (`--target`, `--endpoint`, `--device`, `--zone`,
   `--direction`, `--fps` where applicable).
2. Selected logical device's backend, layout and preset.
3. If no device is selected, use the named `openrgb` backend, `ring` layout,
   and `default` preset where present, then the built-in reference defaults.
   Earlier preview templates using `reference` remain supported as a fallback.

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
without submitting frames. No persistent runtime is introduced here. Power management is opt-in; see below.

## Backend lifecycle

Existing configurations remain unmanaged. Only OpenRGB is implemented; an
optional `type = "openrgb"` is accepted. For a dedicated, externally started
OpenRGB SDK server, explicitly opt in on the backend that owns the endpoint:

```toml
[backends.openrgb]
type = "openrgb"
endpoint = "127.0.0.1:6742"

[backends.openrgb.lifecycle]
management = "external"
idle_policy = "retain"
```

Use `retain` for manual suspend/resume only, then change to `suspend` to
automatically resume for writes and suspend after a successful foreground
session. Both policies retain the last submitted LED frame. No process is
started, killed or restarted by notify-light. A one-shot preview retains its
requested frame; test and benchmark restore the configured idle frame.

External management requires Linux AMD64 with pidfd support (Linux 5.3+),
accessible procfs and permission to inspect and signal the actual OpenRGB
executable owning the exact IPv4 loopback listener. No wildcard listener or
duplicate managed endpoint is accepted. Use a dedicated server with no other
RGB writers; all notify-light operations must use the same managed config.
See [lifecycle acceptance and recovery](backend-lifecycle.md).

## Dependencies

The core uses Serde and TOML to avoid a custom parser; versions and transitive
dependencies are locked in Cargo.lock. These are compiled into the native
executable, not installed on the host. The same Linux AMD64 MUSL release
and installer remain in use. The [third-party license notices](../THIRD_PARTY_LICENSES.txt) are bundled in the existing archive LICENSE member; update notices when changing the lockfile.
