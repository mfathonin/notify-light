# notify-light

A lightweight, power-aware, self-hosted visual notification platform for homelabs. Turn infrastructure events into customizable physical RGB notifications.

**Status:** experimental Linux AMD64 agent. v0.1.0 introduces the foreground event runtime and reference-ring OpenRGB SDK control. See [releases](https://github.com/mfathonin/notify-light/releases) for published versions and [v0.1.0 release readiness](docs/releases/v0.1.0.md) for scope and verification. The v0.1.1 distribution hotfix unifies the installer and editor schema URLs without changing agent behavior. See [v0.1.1 release checklist](docs/releases/v0.1.1.md). The earlier v0.0.1 foundation has no agent runtime or hardware control.

## Why

Make infrastructure activity visible without leaving resource-intensive RGB software active when there is nothing to display. A central server receives events; local hardware agents render the appropriate effects. The server does not stream every LED frame.

## Direction

- Rust server and Linux agent; minimal embedded HTML, CSS and JavaScript frontend.
- Gotify-compatible message ingestion plus a native event/progress API; optional subscription to an existing Gotify stream.
- Hardware-independent presets, layouts and backends (OpenRGB first, WLED later).
- Power-aware operation, hardware-native effects when possible, and configurable local frame rates.
- Cloud-built releases, straightforward install script and self-hosted Docker server.

## Documentation

- [Application design](DESIGN.md)
- [Architecture](docs/architecture.md)
- [Roadmap](docs/roadmap.md)
- [Builds, previews and releases](docs/delivery.md)
- [Development instructions](AGENTS.md)
- [Contributing](CONTRIBUTING.md)

## Development CLI

The Cargo workspace contains the `notify-light-core` library and `notify-light` executable. During v0.2 development, the workspace also contains the `notify-light-server` domain library. It does not yet expose a server command or listener. On a development machine with Rust/Cargo (not a managed hypervisor):

```sh
cargo build --locked --workspace
cargo run --locked -p notify-light -- -v
cargo run --locked -p notify-light -- -h
cargo run --locked -p notify-light -- status
cargo run --locked -p notify-light -- doctor --json
```

`status` and `doctor` perform read-only inspection. They do not start an agent, probe LEDs or run OpenRGB. They validate readable TOML configuration offline; use `doctor --hardware` for explicit read-only SDK inspection. The default configuration path is `/etc/notify-light/config.toml`; `-c` / `--config` overrides it. The standalone installer supplies an optional `nlight` shorthand without replacing an existing command. See [CLI reference](docs/cli.md) for output, flags and exit codes, and [hardware acceptance](docs/hardware-acceptance.md) for experimental SDK commands.

## Installation

Install the latest published signed release on Linux AMD64:

```sh
curl -fsSL https://projects.nararya.id/notify-light/install.sh | sh
```

The installer checks prerequisites, verifies release signatures and checksums, and installs versioned binaries. It never invokes sudo or installs dependencies automatically. For an inspect-before-execute procedure, explicit installation scopes, paths, offline lifecycle commands and recovery, see [installation and lifecycle](docs/installation.md).

```sh
nlight -v
nlight doctor
```

The shorthand is optional; `notify-light` is the canonical executable. OpenRGB is optional for offline operation. Doctor may warn about a missing configuration; installation does not create configuration or start a service. With v0.1.0 or a compatible preview, use `nlight init` to select a reference ring, or `nlight init --offline` for an offline template. See [configuration](docs/configuration.md) and [opt-in backend lifecycle](docs/backend-lifecycle.md).

For opt-in development builds from an open pull request, see [PR preview installation](docs/installation.md#opt-in-pr-previews). These builds require GitHub authentication and compatible unzip, but no Python, jq or companion script. They are not signed releases.

## Local events (v0.1.0)

```sh
printf '%s\n' 'progress 25' 'progress 75' 'complete' 'idle' 'quit' | nlight agent
```

This is an offline foreground event loop. Use `--apply` only with a configured, dedicated OpenRGB SDK target. See [local agent runtime](docs/agent-runtime.md). The central server, daemon, REST ingress and Gotify integration are later milestones.

## License

Apache-2.0; see [LICENSE](LICENSE). Third-party dependencies retain their own licenses.

