# Roadmap

Milestones describe development scope; consult release notes for shipped functionality. The v0.0.1 CLI and installer foundation has been published and the initial public distribution path verified.

| Milestone | Scope |
|---|---|
| v0.0.x | Project docs, Rust workspace, lightweight compilation check, AMD64 MUSL preview artifacts, manual draft-release workflow, version-aware signed installer, branded distribution endpoint, manual smoke verification |
| v0.1.0 | Opt-in PR preview installation and stable rollback, 15-LED ring reference prototype, OpenRGB SDK, typed TOML configuration and initialization, editor schemas and offline export, suspend/resume, progress and completion effects, foreground stdin agent runtime, manual hardware acceptance |
| v0.1.1 | Distribution hotfix: one release-pinned public path for the installer and editor schemas; deterministic synchronization and CI checks ([ADR 0005](adr/0005-public-distribution.md)) |
| v0.2.0 | Docker server, REST API, Gotify-compatible ingress, SQLite, enrollment, routing/priority |
| v0.2.x | Installer and CLI output hierarchy, concise default summaries and opt-in diagnostic detail ([#6](https://github.com/mfathonin/notify-light/issues/6)) |
| v0.3.0 | Formal unit/integration/installer testing, formatting/linting and regression checks, mock backend, generic ring/linear/perimeter/single RGB layouts, per-device color-calibration model, WLED, ARM64, security checks |
| v0.4.0 | Embedded web UI, Dark/Light/Auto appearance, resizable device cards, per-device color-calibration wizard, layout editor, preview, presets and routing |
| v0.9.0 | Gotify subscriber, multi-device beta, security/recovery/upgrade verification and docs |
| v1.0.0 | Stable APIs/contracts, verified per-device calibration and layout behavior, documented hardware list, verified installer, reproducible multi-architecture delivery and measured power characteristics |

Initial versions are experimental; do not claim stable hardware behavior. Avoid nightly builds and broad build matrices at first. Release approvals and manual hardware testing remain separate. Include developer-readable design rules from day one.

An opt-in per-device six-bit output correction is available for affected LED
controllers; it does not implement the broader v0.3 calibration model or WLED.

## v0.2 implementation sequence

Deliver the server milestone through focused reviewable changes; these are
development steps, not separate published releases.

1. Event domain and deterministic per-target priority arbitration
   ([ADR 0006](adr/0006-server-event-arbitration.md)).
2. SQLite-backed event lifecycle, revision assignment, deduplication and expiry.
   The [storage contract and Rust adapter](adr/0007-sqlite-event-storage.md)
   provide durable acceptance and active snapshots.
3. [Server configuration, HTTP service and health endpoint](server-runtime.md),
   followed by [authenticated native event ingress](server-events.md).
4. [Named routes](server-events.md) and [Gotify-compatible message submission](server-gotify.md).
5. Agent enrollment, authenticated state delivery and reconnect/recovery;
   keep LED frame rendering and lifecycle control local.
6. Docker image/Compose usage, persistent volumes, delivery and upgrade
   documentation, end-to-end acceptance and release readiness review.

Keep the signed agent installer and existing CLI functional through these
changes. Do not enable network services implicitly on managed hosts.
Exact PR boundaries may change with review; only claim functionality after
implementation and verification.

## Maintainability checkpoints

Review affected code on each PR and the relevant whole codebase before each milestone release, following [the maintainability guide](maintainability.md). Track and prioritize actionable findings; formal automated quality checks remain part of v0.3.
The [foundation review](maintenance-reviews/0001-foundation.md) records initial findings and follow-up targets. See [v0.1.0 release readiness](releases/v0.1.0.md) for milestone acceptance and [v0.1.1 release checklist](releases/v0.1.1.md) for the distribution promotion gates.

