# Roadmap

All milestones are proposed development scope, not released functionality.

| Milestone | Scope |
|---|---|
| v0.0.x | Project docs, Rust workspace, lightweight compilation check, AMD64 MUSL preview artifacts, manual draft-release workflow, version-aware installer, manual smoke verification |
| v0.1.0 | 15-LED ring reference prototype, OpenRGB SDK, suspend/resume, progress and completion effects, manual hardware acceptance |
| v0.2.0 | Docker server, REST API, Gotify-compatible ingress, SQLite, enrollment, routing/priority |
| v0.3.0 | Formal unit/integration/installer testing, formatting/linting and regression checks, opt-in preview installation and stable rollback, mock backend, generic ring/linear/perimeter/single RGB layouts, per-device color-calibration model, WLED, ARM64, security checks |
| v0.4.0 | Embedded web UI, Dark/Light/Auto appearance, resizable device cards, per-device color-calibration wizard, layout editor, preview, presets and routing |
| v0.9.0 | Gotify subscriber, multi-device beta, security/recovery/upgrade verification and docs |
| v1.0.0 | Stable APIs/contracts, verified per-device calibration and layout behavior, documented hardware list, verified installer, reproducible multi-architecture delivery and measured power characteristics |

Initial versions are experimental; do not claim stable hardware behavior. Avoid nightly builds and broad build matrices at first. Release approvals and manual hardware testing remain separate. Include developer-readable design rules from day one.

## Maintainability checkpoints

Review affected code on each PR and the relevant whole codebase before each milestone release, following [the maintainability guide](maintainability.md). Track and prioritize actionable findings; formal automated quality checks remain part of v0.3.
The [foundation review](maintenance-reviews/0001-foundation.md) records initial findings and follow-up targets.
