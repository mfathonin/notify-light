# notify-light

A lightweight, power-aware, self-hosted visual notification platform for homelabs. Turn infrastructure events into customizable physical RGB notifications.

**Status:** experimental CLI foundation; no installable release yet.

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

The Cargo workspace contains the `notify-light-core` library and `notify-light` executable. The server crate is introduced with the server milestone. On a development machine with Rust/Cargo (not a managed hypervisor):

```sh
cargo build --locked --workspace
cargo run --locked -p notify-light -- -v
cargo run --locked -p notify-light -- -h
cargo run --locked -p notify-light -- status
cargo run --locked -p notify-light -- doctor --json
```

`status` and `doctor` perform read-only inspection. They do not start an agent, probe LEDs, run OpenRGB or validate the contents of the configuration file. The default configuration path is `/etc/notify-light/config.toml`; `-c` / `--config` overrides it. The standalone installer supplies an optional `nlight` shorthand without replacing an existing command. See [CLI reference](docs/cli.md) for output, flags and exit codes.

## Installation

The standalone installer is available in the source tree. A signed, published release and the public installer endpoint are still pending. See [installation and lifecycle](docs/installation.md) for prerequisites, paths, verification and manual recovery.

## License

Apache-2.0; see [LICENSE](LICENSE). Third-party dependencies retain their own licenses.
