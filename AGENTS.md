# Development instructions

Read README.md, DESIGN.md, docs/architecture.md, docs/roadmap.md and applicable ADRs before changing behavior.

- Keep public installation independent of developer credentials and tooling. Never invoke sudo, install dependencies, change shell startup files or activate services implicitly. Require verified release authenticity and integrity; fail closed.
- Keep main reviewable; use focused branches and pull requests, conventional commits, and document trade-offs.
- No private infrastructure identities, credentials, IP addresses, secrets, or personal configuration in this public repository.
- Rust is the implementation language; frontend is minimal embedded HTML/CSS/JS. Do not introduce a mandatory frontend service or database broker.
- Maintain the event/preset/layout/backend boundaries. Keep hardware-specific behavior out of the event engine.
- Keep entry points minimal; separate CLI argument parsing, help, routing, command handlers and output. Place reusable business logic in core or the appropriate runtime/backend module, not in CLI handlers.
- Prefer focused modules and composition. Split by responsibility as functionality grows; avoid arbitrary line-count limits, premature abstractions and empty placeholder modules.
- Avoid idle polling, gratuitous dependencies, high refresh rates, or persistent processes on managed hosts unless justified by measured benefit.
- Never claim mock/CI results prove physical LED behavior or electrical power savings. Hardware validation is manual for early releases.
- Use cloud builds; do not install a general-purpose CI runner or build toolchain on a production hypervisor.
- Reuse the PR executable for one temporary agent preview artifact (three-day retention); do not upload Cargo intermediates. An explicitly dispatched server-image workflow may produce one additional three-day container preview for no-Cargo acceptance, as recorded in ADR 0004. Keep comment permissions isolated from compilation. Draft release creation is manual, from main only; publishing requires a separate maintainer action.
- Before v0.3 prioritize compile checks, a small set of essential executable smoke checks and manual acceptance. Keep existing smoke checks small and bounded; revise them only when essential build or release contracts change, not for new individual features. Comprehensive automated tests are introduced in v0.3. Never bypass a failing required check. Keep release publishing separate from pull-request verification; physical LED and power acceptance remains a manual hardware task.
- Respect DESIGN.md for frontend, terminal and physical notification UX. Keep command/output compatibility and schemas stable once v1.0 ships.
- No unrequested deployment, privileged host changes, release publication, or direct merge. Document prerequisites, failure recovery and rollback.
- License project code Apache-2.0; review third-party licensing before importing code or packaging dependencies.

## Automation and scripting

- Keep workflow YAML focused on triggers, permissions, job dependencies and short commands. Put multi-step CI logic in `.github/scripts/` and user-facing tooling in `scripts/`.
- Use Bash for internal shell automation and prefer POSIX shell for portable user-facing scripts. Prefer the Python standard library for internal structured data and API calls; avoid adding interpreter dependencies on managed hosts. Maintain the installer modules under `scripts/installer/` and regenerate `scripts/install.sh` with `sh scripts/build-installer.sh`; the generated installer must remain self-contained and safe when piped to sh. Regenerate canonical schemas with `python3 .github/scripts/config-schema.py` when needed, then synchronize the tracked public files with `python3 scripts/build-dist.py`. Keep `dist/` limited to the reviewed public installer and editor schemas; CI archives belong under `target/delivery/`. See [ADR 0005](docs/adr/0005-public-distribution.md).
- Group commands with whitespace and use comments for intent, assumptions and non-obvious behavior. Use a clear entry point for larger Python scripts and keep CI logs concise.
- Keep the comment-writing job restricted to same-repository PRs. Check out only its Python script with credential persistence disabled and keep the build job read-only.

## Code quality and review

- Follow [docs/maintainability.md](docs/maintainability.md) for code organization, pragmatic DRY and SOLID, idiomatic implementation, AI-generated code review and measured optimization.
- Review affected modules before implementation and changed code plus affected callers before merge. Review the relevant whole codebase before each milestone release and on meaningful complexity or performance triggers.
- Fix introduced blocking defects before merge; record material deferred findings with evidence, impact and a target milestone. Keep unrelated refactors focused in separate PRs.
- Keep the existing bounded CI/smoke scope before v0.3. Use manual review and focused checks for quality until formal automation is introduced.
