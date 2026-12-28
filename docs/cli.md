# CLI reference

The CLI foundation uses a single native executable, `notify-light`. The standalone installer optionally adds `nlight` as a symlink, skipping any existing unrelated command. The shorthand is not installed by Cargo. Use the canonical name in automation.

## Module organization

The agent entry point delegates to `cli/mod.rs`. Argument parsing and command definitions live in `cli/args.rs`; usage text lives in `cli/help.rs`. Each implemented command has a handler under `cli/commands/`. Shared inspection, exit-code handling and orchestration stay in the command module; reusable configuration and diagnostic logic stays in `notify-light-core`. `output.rs` formats terminal and JSON reports. Add modules as functionality requires, not as empty placeholders.

## Commands

| Command | Behavior |
|---|---|
| `notify-light -v`, `notify-light --version` | Print the binary version. |
| `notify-light -h`, `notify-light --help` | Show help; also the default when no command is supplied. |
| `notify-light status` | Inspect local configuration availability and report the foundation's runtime and hardware state. |
| `notify-light doctor` | Inspect the host OS/architecture, configuration availability and whether an OpenRGB executable is discoverable on PATH. |
| `notify-light preview --idle` | Render the normal reference-ring frame without hardware access. |
| `notify-light preview --progress PERCENT` | Render a determinate reference-ring frame; see below. |
| `notify-light help status`, `notify-light status -h` | Show command-specific help. |

## Options

Inspection options work before or after the command.

| Option | Behavior |
|---|---|
| `-c PATH`, `--config PATH`, `--config=PATH` | Select an alternate configuration file. Default: `/etc/notify-light/config.toml`. |
| `--json` | Write a single JSON report to stdout, including on inspection failures. Errors go to stderr. |
| `--no-color` | Disable color; output also respects NO_COLOR, non-TTY stdout and TERM=dumb. |

The configuration parser, enrollment, agent daemon, hardware backend, installer and server are not part of this CLI foundation. Configuration inspection checks only whether the path points to a readable regular file; no file contents are parsed or displayed. The OpenRGB check is passive and does not execute the program. OpenRGB is optional at this stage. Linux x86_64 is the first release target.

## Reference ring preview

The local renderer produces a single simulated frame. No configuration is read, no OpenRGB connection is opened, no processes are started, and no LEDs are changed. The preview accepts finite decimal percentages in the range 0–100, including fractional values. It uses fixed prototype settings rather than claiming a configurable layout editor.

```sh
notify-light preview --idle
notify-light preview --progress 0
notify-light preview --progress 50
notify-light preview --progress 73.5 --direction reverse
notify-light preview --progress 100 --json
```

Choose exactly one of `--idle` or `--progress PERCENT`. For progress, `--direction forward` (default) traverses increasing physical indices from LED 1, wrapping at the end; `reverse` traverses decreasing indices. This is a logical direction, not a verified clockwise orientation. `--config` is not accepted for preview. Output is plain text by default, readable without color; `--json` emits one frame document with schema version 1. The `colors` array contains 15 RGB hex strings ordered by zero-based physical LED index; `simulation` is always true. Idle has null `progress_percent` and `direction`, while active 0% uses the dimmed base. Invalid inputs exit 2.

The raw idle color is #B7972D; active unfilled LEDs are dimmed to 43% (#4F4113). Full progress uses #2563EB. The first LED blends in with fractional coverage, capped at 60% opacity until the final LED starts filling; its cap then rises continuously to 100% as the ring closes. The moving end uses a separate fractional coverage blend: 60% opacity at half coverage, with continuous transitions at whole LED boundaries. At exact whole-LED progress the last covered LED is fully lit, except when it is the capped starting LED; at 100% all 15 LEDs are fully blue. No additional gamma/white-balance correction is applied at this stage. Actual optical appearance and direction require hardware acceptance.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Command or inspection completed; warnings can still be present. It does not imply a connected or healthy agent. |
| 2 | Invalid command or argument. |
| 3 | Explicitly selected config is missing, or config path is not a readable regular file. |
| 4 | Doctor detected an unsupported release target. |

A missing default config is a warning rather than an error until configuration is required. A missing OpenRGB executable is a warning in doctor. If multiple errors occur, the configuration error takes precedence.

## Machine-readable reports

Schema version 1 includes the command, inspection result (`ok`, `warning` or `error`), binary version, runtime and hardware state, plus the configuration path, availability and content-validation flag. Doctor adds host OS, architecture, release target boolean and OpenRGB discovery state. JSON paths use UTF-8 with lossy conversion for non-UTF-8 paths. An example status report for a readable file:

```json
{
  "schema_version": 1,
  "command": "status",
  "result": "ok",
  "version": "0.0.1",
  "runtime": "not_implemented",
  "hardware": "not_checked",
  "config": {
    "path": "/etc/notify-light/config.toml",
    "state": "readable",
    "content_validated": false
  }
}
```

Schemas may evolve during pre-1.0 development. No credentials or configuration contents are included.
