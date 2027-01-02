# Architecture

## Components

A Rust central server ingests events, applies rules and priorities, stores minimal state (SQLite initially), and distributes desired notification state. A minimal embedded frontend is served by the server. Local Rust agents render and drive hardware. OpenRGB and later WLED are interchangeable backends. Keep networking and rendering separate; high-FPS frames are generated locally, not sent by the central server.

```text
Gotify-compatible ingress / native API / Gotify subscriber
                       |
             events and routing
                       |
                device policy
                       |
                local agent
                       |
              preset + layout
                       |
          device color calibration
                       |
                RGB backend
```

Events distinguish determinate progress, unknown progress, persistent alerts, completion, recovery and expiry. Use actual source progress, correlation IDs, deduplication and priorities. Standard Gotify messages do not inherently provide lifecycle; advanced structured metadata is optional. Only claim submission compatibility after it is tested.

An optional per-device output correction runs on software-rendered RGB frames immediately before OpenRGB output. It defaults to identity and is independent of logical presets, UI theme and layout geometry. Its shared color operation can be reused by future backends, but WLED is not yet implemented. The broader per-device calibration model remains planned; corrections must be applied once before backend output. Native effects follow backend capabilities; preserve a mode that needs no idle frame updates. See DESIGN.md for the planned interaction model.

## Server event arbitration (v0.2 development)

The server domain library selects the current notification independently for
each logical target. A higher-priority alert preempts progress; when it
expires or is removed, selection restores the most recent eligible state.
Equal priorities are resolved by a server-assigned revision, not client
timestamps. The progress value is shared with the existing renderer without
linking the installed agent to the server. See
[ADR 0006](adr/0006-server-event-arbitration.md). This initial domain module
does not yet serve HTTP, enroll agents or deliver state.

The SQLite storage contract uses an append-only accepted-event ledger and a
transactionally maintained active projection. A routed update has a
source/target/request identity for idempotency and a database-assigned revision.
Current snapshots exclude expired latest records and feed the existing
arbitration selector. See [ADR 0007](adr/0007-sqlite-event-storage.md).
The Rust connection adapter executes canonical SQL and commits acceptance
before returning receipts. The [foreground server runtime](server-runtime.md)
owns that connection and provides a loopback HTTP health endpoint after setup.

## OpenRGB SDK prototype

The agent implements a small synchronous client for OpenRGB SDK protocol versions
3–5 using the Rust standard library. It requests controller metadata, validates
a configured identity or explicit index target, and sends zone-local RGB frames on a single TCP connection.
This avoids process startup and a new asynchronous dependency for every frame;
the trade-off is maintaining a bounded wire parser against the
[upstream SDK specification](https://github.com/CalcProgrammer1/OpenRGB/blob/master/Documentation/OpenRGBSDK.md).
It is not a replacement for OpenRGB, a full SDK implementation, or a daemon.
The renderer in core does not know about the SDK. A newer SDK must negotiate
backward-compatible indexed IDs. No automatic mode or zone-size changes occur.
Stop on unsolicited SDK data or a socket error, rather than retrying stale
indices. With indexed IDs, concurrent hotplug/rescan is unsupported and cannot
be made race-free by checking the socket alone. Named targets are resolved against the current discovery snapshot, rejecting ambiguous controller or zone names (with optional serial disambiguation); explicit index overrides remain available. Session writes are foreground
and bounded; no process is kept alive by notify-light.

## Local configuration

The agent reads a versioned TOML document from /etc/notify-light/config.toml
(or an explicit path). Logical devices reference a backend endpoint, reference
layout and preset independently. Names and optional controller serials resolve
to current SDK indices only when connecting. Offline preview and validation
do not touch hardware. Explicit relative fragments are optional; duplicate
definitions are errors rather than order-dependent merges. See
[configuration](configuration.md) for precedence, initialization and limitations.

Serde and TOML are used for typed parsing rather than maintaining a custom TOML
parser. No additional managed-host dependency, process or network service is
required. Rendering uses the resolved parameters within a foreground session;
test and benchmark restore the configured idle frame.

## Power aware hardware sessions

The lifecycle coordinator keeps foreground session ownership separate from rendering. OpenRGB is the first optional process-control implementation; other backends need not support suspension. OpenRGB can be initialized once, then suspended while idle where validated. Resume before SDK commands; a TCP connection cannot itself resume a suspended server. Keep one serialized writer per controller, coalesce redundant frames, prefer hardware-native effects, and support on-demand/terminated fallback. Verify same-PID resume, breathing, physical frame rate and idle residency before promising a warm-standby policy. Recover safely from errors and stale hardware handles, and do not leave a suspended process blocking shutdown. Bind OpenRGB to loopback; do not expose its SDK directly. The prototype uses an exact IPv4 listener and executable identity, pinned Linux process descriptors and a per-process advisory lock. External management is opt-in; unmanaged configurations keep their existing behavior. The lock coordinates only participating notify-light invocations, not arbitrary external SDK clients. See [backend lifecycle](backend-lifecycle.md).

## Installation

Cloud-built native Linux AMD64 executable first. For the independent installer, use /opt/notify-light/versions/<version>/notify-light and an atomic current symlink; link /usr/local/bin/notify-light to current/notify-light. Provide an optional `/usr/local/bin/nlight` symlink to the canonical executable, only if the name is available or already owned by notify-light. Package manager distributions should instead follow their own paths (typically /usr/bin). Use /etc/notify-light for configuration, /var/lib/notify-light for persistent state and /run/notify-light for ephemeral runtime resources. Use journald on systemd. An on-demand agent is preferred initially; install service units only when necessary, never modify existing RGB settings implicitly. Keep current and previous version links; retain verified local versions until explicit uninstall (automatic retention/pruning is deferred); preserve configuration and persistent state, and verify state-schema compatibility before rollback. Do not auto-update by default. Avoid conflicting standalone and package-managed installations. Apply least privileges and narrowly scoped hardware/process control; no broad root network listener. The standalone installer uses a serialized local lifecycle, anonymous HTTPS downloads and project-signed checksums before executing a downloaded binary. GitHub provenance verification is retained in release CI. Root defaults to system scope; non-root users choose explicitly (or via a terminal prompt), without automatic escalation. User-local binaries use ~/.local/opt/notify-light and ~/.local/bin; custom private prefixes use the same lifecycle. Installation and hardware/service permissions remain separate. See [installation and lifecycle](installation.md).

## Delivery

Public source repository. GitHub Actions cloud builds use a pinned Rust toolchain and AMD64 MUSL target; PR preview artifacts expire after three days and are not release assets. Permanent agent releases use GitHub Releases, and server images use GHCR. Separate release and deployment. Never require a production hypervisor to act as an unrestricted CI runner. Secure versioned downloads and verify integrity/authenticity before installation. Keep private deployment configuration outside this project.

The public project distribution namespace is `https://projects.nararya.id/notify-light/`; the domain and installer endpoint are deployed separately. See [builds, previews and releases](delivery.md).

## Local foreground runtime

The v0.1 local runtime is an on-demand stdin event loop. It accepts progress,
completion, idle and quit events, keeps rendering in core, and optionally owns
one backend session for the duration of the input stream. It has no network
listener, service unit, persistent queue or background polling. This provides a
small event-to-render contract before the v0.2 server adds ingress, routing and
durable event state. See [local agent runtime](agent-runtime.md).

