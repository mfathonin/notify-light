# CLI reference

The CLI foundation uses a single native executable, `notify-light`. The standalone installer optionally adds `nlight` as a symlink, skipping any existing unrelated command. The shorthand is not installed by Cargo. Use the canonical name in automation.

## Module organization

The agent entry point delegates to `cli/mod.rs`. Argument parsing and command definitions live in `cli/args.rs`; usage text lives in `cli/help.rs`. Each implemented command has a handler under `cli/commands/`. Shared inspection, exit-code handling and orchestration stay in the command module; reusable configuration and diagnostic logic stays in `notify-light-core`. `output.rs` formats terminal and JSON reports. Add modules as functionality requires, not as empty placeholders.

## Commands

| Command | Behavior |
|---|---|
| `notify-light -v`, `notify-light --version` | Print the binary version. |
| `notify-light -h`, `notify-light --help` | Show help; also the default when no command is supplied. |
| `notify-light init` | Create a configuration interactively; use `--offline` for an offline template. |
| `notify-light config validate` | Validate TOML, references and constraints offline. |
| `notify-light config schema [root\|fragment\|backends\|layouts\|presets\|devices]` | Export the embedded JSON Schema for editor completion and offline validation. |
| `notify-light status` | Inspect local configuration availability and report the foundation's runtime and hardware state. |
| `notify-light doctor` | Inspect the host OS/architecture, configuration availability and whether an OpenRGB executable is discoverable on PATH. |
| `notify-light preview --idle` | Render the normal reference-ring frame without hardware access. |
| `notify-light preview --progress PERCENT` | Render a determinate reference-ring frame; see below. |
| `notify-light backend list` | List configured backend endpoints and policies. |
| `notify-light backend status [ID]` | Passive process inspection; also supports `--json`. |
| `notify-light backend suspend/resume [ID]` | Explicit process control; requires external management opt-in. |
| `notify-light devices` | Read-only discovery over a running local OpenRGB SDK server. |
| `notify-light preview --progress PERCENT --apply --device INDEX --zone INDEX` | Explicitly submit one reference frame. |
| `notify-light test --device INDEX --zone INDEX` | Interactive physical LED index and brightness tester. |
| `notify-light benchmark --device INDEX --zone INDEX` | Bounded foreground SDK frame submission benchmark. |
| `notify-light agent` | Consume local foreground lifecycle events from stdin; hardware writes require `--apply`. |
| `notify-light help status`, `notify-light status -h` | Show command-specific help. |

## Options

Inspection options work before or after the command.

| Option | Behavior |
|---|---|
| `-c PATH`, `--config PATH`, `--config=PATH` | Select an alternate configuration file. Default: `/etc/notify-light/config.toml`. |
| `--json` | Write a single JSON report to stdout, including on inspection failures. Errors go to stderr. |
| `--no-color` | Disable color; output also respects NO_COLOR, non-TTY stdout and TERM=dumb. |

Enrollment, an agent daemon, automated OpenRGB lifecycle and the central server are not implemented yet. The local foreground agent is available through `agent`; it reads stdin until EOF or `quit` and does not open a network listener. Configuration inspection validates readable TOML without displaying its contents. See [configuration](configuration.md). Use `doctor --hardware` for an explicit read-only SDK check, including configured target suitability. The OpenRGB check is passive and does not execute the program. OpenRGB is optional at this stage. Linux x86_64 is the first release target.

## Reference ring preview

By default the local renderer produces a single simulated frame or a completion timeline summary. Configuration is read when present; no OpenRGB connection is opened, no processes are started, and no LEDs are changed unless explicitly applying a hardware frame. The preview accepts finite decimal percentages in the range 0–100, including fractional values. It uses the reference-ring renderer with configurable preset, start offset and direction.

```sh
notify-light preview --idle
notify-light preview --progress 0
notify-light preview --progress 50
notify-light preview --progress 73.5 --direction reverse
notify-light preview --progress 100 --json
notify-light preview --complete
notify-light preview --complete --json
```

Choose exactly one of `--idle`, `--progress PERCENT` or `--complete`. For progress, `--direction forward` (default) traverses increasing physical indices from LED 1, wrapping at the end; `reverse` traverses decreasing physical indices from LED 14, mirroring the forward sequence around LED 0. The start offset is measured in the selected direction from LED 0. This is a logical direction, not a verified clockwise orientation. `--config` selects an alternate file; `--target ID` selects a configured device. Output is plain text by default, readable without color; `--json` emits one frame document with schema version 1. The `colors` array contains 15 RGB hex strings ordered by zero-based physical LED index; `simulation` is always true. Idle has null `progress_percent` and `direction`, while active 0% uses the dimmed base. Invalid inputs exit 2.

The raw idle color is #B7972D; active unfilled LEDs are dimmed to 43% (#4F4113). Full progress uses #2563EB. The first LED blends in with fractional coverage, capped at 60% opacity until the final LED starts filling; its cap then rises continuously to 100% as the ring closes. The moving end uses a separate fractional coverage blend: 60% opacity at half coverage, with continuous transitions at whole LED boundaries. At exact whole-LED progress the last covered LED is fully lit, except when it is the capped starting LED; at 100% all 15 LEDs are fully blue. No additional gamma/white-balance correction is applied at this stage. Actual optical appearance and direction require hardware acceptance.

### Completion

`preview --complete` describes a deterministic software-rendered timeline without
waiting or accessing hardware. Its JSON report contains the duration, repetitions,
target FPS, LED count and start/base/peak/end colors rather than a single frame.
By default, the 15 LEDs transition from full progress blue to dimmed idle
amber, crossfade between that base and green three times, then fade from the
dimmed base to exact idle amber in 4.5 seconds. The dimmed base is shared
with progress and follows `base_brightness` (43% by default). The configured duration
includes both transitions and cannot exceed 7 seconds. Completion is uniform
across the ring; direction and offset do not affect it.

```sh
nlight preview --complete --apply
```

This runs the effect using one SDK session and the configured preset FPS, then
returns to idle. No mode switching, native effect, server start or service
installation is performed. With the opted-in suspend policy the backend resumes
for the animation and suspends after successful cleanup; Ctrl+C/SIGTERM
attempt idle restoration using the existing session. A lost connection may
leave the last frame visible. No catch-up burst is sent; slow writes may skip
samples, and SDK connection/cleanup latency is separate from the bounded timeline.

## Explicit OpenRGB SDK sessions

See [hardware acceptance](hardware-acceptance.md) for prerequisites and manual checks.
The prototype uses a loopback TCP SDK server, normally `127.0.0.1:6742`. Override
the numeric loopback address and port with `--endpoint IP:PORT`. Discovery
supports `--json`; write commands currently use human-readable output.
All writes require a uniquely matched configured device/zone or explicit indices, an already configured
linear 15-LED zone and active Direct mode. No profile is saved and no sizing,
mode switching or service installation is implicit. Process control is opt-in
via the configured lifecycle policy. Read-only discovery never resumes a
suspended process. See [backend lifecycle](backend-lifecycle.md).

```sh
nlight devices
nlight devices --json
nlight preview --progress 50 --apply --device 0 --zone 1
nlight test --device 0 --zone 1
nlight test --device 0 --zone 1 --led 1 --brightness 10
nlight benchmark --device 0 --zone 1 --frames 120 --fps 15
nlight preview --idle --apply --device 0 --zone 1
```

With the default offset the tester starts at LED 1 (forward) or LED 14 (reverse) and accepts n/p, a zero-based LED index, b PERCENT,
or q (press Enter after each command). With `--led` it holds a single red LED for
one second. The benchmark sweeps 0–100% using one SDK connection and caps
submission at 30 FPS (2–600 frames), default 20 FPS. Completion, test and benchmark restore the reference idle
frame from the selected preset on normal completion and attempt restoration for SIGINT/SIGTERM when the
connection remains valid. A one-shot idle/progress apply intentionally leaves its frame visible;
use an explicit idle apply to clear it. SDK v3–5 submissions have no hardware
acknowledgement. An error or hard kill may leave the last visible frame in place.
Do not rescan, hotplug or run another writer during an active session.

## Local agent runtime

The foreground `agent` command consumes the small local event protocol described
in [agent-runtime](agent-runtime.md). It is suitable for a shell pipeline or a
future local event source; it does not open a network port or remain alive after
EOF. Use `--apply` explicitly for hardware writes. A configured suspend policy
keeps the same resume/write/restore/suspend lifecycle as the one-shot commands.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Command or inspection completed; warnings can still be present. It does not imply a connected or healthy agent. |
| 2 | Invalid command or argument. |
| 3 | Missing required configuration, invalid/unreadable configuration, target selection or initialization failure. |
| 4 | Doctor detected an unsupported release target. |
| 5 | SDK connection, discovery, target validation, frame submission or session cleanup failed/interrupted. |

A missing default config is a warning for inspection and uses built-in rendering defaults for legacy commands with explicit indices; config validate requires a file. A missing OpenRGB executable is a warning in doctor. If multiple errors occur, the configuration error takes precedence.

## Machine-readable reports

Schema version 1 includes the command, inspection result (`ok`, `warning` or `error`), binary version, runtime and hardware state, plus the configuration path, availability and content-validation flag. Doctor adds host OS, architecture, release target boolean and OpenRGB discovery state. JSON paths use UTF-8 with lossy conversion for non-UTF-8 paths. An example status report for a valid offline template without a default target:

```json
{
  "schema_version": 1,
  "command": "status",
  "result": "warning",
  "version": "0.1.0",
  "runtime": "not_implemented",
  "hardware": "not_checked",
  "config": {
    "path": "/etc/notify-light/config.toml",
    "state": "readable",
    "content_validated": true,
    "target_configured": false
  }
}
```

The `runtime: not_implemented` field refers to the persistent agent daemon, not the available foreground `agent` command. Schemas may evolve during pre-1.0 development. No credentials or configuration contents are included.

