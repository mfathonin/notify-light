# notify-light

A lightweight, power-aware, self-hosted visual notification platform for homelabs. Turn infrastructure events into customizable physical RGB notifications.

**Status:** planned / experimental; no installable version yet.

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
- [Development instructions](AGENTS.md)
- [Contributing](CONTRIBUTING.md)

## Installation

Not yet available. The first milestone is a cloud-built Linux AMD64 binary and version-aware installer. No deployment commands are published as working until verified.

## License

Apache-2.0; see [LICENSE](LICENSE). Third-party dependencies retain their own licenses.
