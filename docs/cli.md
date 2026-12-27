# CLI reference

The CLI foundation uses a single native executable, `notify-light`. The standalone installer will optionally add `nlight` as a symlink, skipping any existing unrelated command. The shorthand is not installed by Cargo. Use the canonical name in automation.

## Module organization

The agent entry point delegates to `cli/mod.rs`. Argument parsing and command definitions live in `cli/args.rs`; usage text lives in `cli/help.rs`. Each implemented command has a handler under `cli/commands/`. Shared inspection, exit-code handling and orchestration stay in the command module; reusable configuration and diagnostic logic stays in `notify-light-core`. `output.rs` formats terminal and JSON reports. Add modules as functionality requires, not as empty placeholders.

## Commands

| Command | Behavior |
|---|---|
| `notify-light -v`, `notify-light --version` | Print the binary version. |
| `notify-light -h`, `notify-light --help` | Show help; also the default when no command is supplied. |
| `notify-light status` | Inspect local configuration availability and report the foundation's runtime and hardware state. |
| `notify-light doctor` | Inspect the host OS/architecture, configuration availability and whether an OpenRGB executable is discoverable on PATH. |
| `notify-light help status`, `notify-light status -h` | Show command-specific help. |

## Options

Inspection options work before or after the command.

| Option | Behavior |
|---|---|
| `-c PATH`, `--config PATH`, `--config=PATH` | Select an alternate configuration file. Default: `/etc/notify-light/config.toml`. |
| `--json` | Write a single JSON report to stdout, including on inspection failures. Errors go to stderr. |
| `--no-color` | Disable color; output also respects NO_COLOR, non-TTY stdout and TERM=dumb. |

The configuration parser, enrollment, agent daemon, hardware backend, installer and server are not part of this CLI foundation. Configuration inspection checks only whether the path points to a readable regular file; no file contents are parsed or displayed. The OpenRGB check is passive and does not execute the program. OpenRGB is optional at this stage. Linux x86_64 is the first release target.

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
