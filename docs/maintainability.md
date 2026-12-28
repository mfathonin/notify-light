# Code quality and maintainability

These rules apply to Rust, embedded web assets, installer and CI scripts, configuration and documentation. Use them alongside [architecture](architecture.md), [design](../DESIGN.md), [roadmap](roadmap.md) and [AGENTS.md](../AGENTS.md).

## Design and organization

- Keep responsibilities clear and dependencies directed toward stable domain contracts. Keep entry points, transport, CLI handlers and UI thin. Domain logic must not depend on terminal output, HTTP, storage or a specific RGB controller.
- Organize by responsibility and feature. Keep related types and behavior together, expose the smallest useful public interface, and split modules when responsibilities or reasons to change diverge. Avoid arbitrary file-size thresholds, catch-all utility modules, circular dependencies, empty placeholders and speculative layers.
- Apply DRY to shared knowledge, policy, validation and contracts. Prefer a single authoritative source for versions, defaults, schemas and state transitions. Reuse the existing implementation before introducing another. Similar-looking code with different reasons to change can remain separate.
- Apply SOLID pragmatically in Rust and other languages:
  - **Single responsibility:** each module, type or function has a focused reason to change.
  - **Open/closed:** extend established behavior through bounded interfaces where actual variation exists.
  - **Liskov substitution:** implementations of a trait or protocol honor the same observable contract, including errors, capabilities and lifecycle.
  - **Interface segregation:** use focused traits and APIs suited to their callers.
  - **Dependency inversion:** domains depend on narrow contracts; compose concrete implementations at the runtime boundaries.
- Favor composition, explicit ownership, typed state and straightforward control flow. Introduce a trait, generic or new crate when it solves a demonstrated boundary or variation. Avoid abstractions that merely move complexity elsewhere.
- Follow idiomatic language practices and existing naming/style; use descriptive names and comments explaining intent, invariants or trade-offs. Prefer standard libraries or maintained, justified dependencies. Review dependency maintenance, license, security, transitive cost and binary size.
- Keep contracts consistent across CLI, API, serialization, configuration, documentation and installer paths. Treat schema and compatibility changes explicitly, including migration, errors and rollback where applicable.

## Code review checklist

Inspect the actual behavior and changed code, including how callers use it. Apply the same standard to human- and AI-authored changes.

- **Correctness and boundaries:** cover relevant normal, edge and failure paths; validate inputs at trust boundaries; preserve documented contracts and clean up resources on errors, cancellation and shutdown.
- **Maintainability and duplication:** look for repeated business rules, redundant paths, excessive coupling, long mixed-responsibility functions, brittle stringly typed state, hidden side effects and avoidable complexity.
- **AI-generated code quality (slop):** remove unused imports, variables and functions, speculative public APIs, empty scaffolding, obsolete branches, canned comments and duplicated logic. Verify that every introduced dependency, API call, option and claimed capability exists and serves a concrete requirement. Avoid fabricated success, swallowed errors, meaningless tests and explanations that contradict the implementation.
- **Efficiency:** check plausible hot paths, idle behavior, unnecessary allocations, copies, I/O, polling, timers, N+1 queries, repeated serialization, unbounded queues or retries and high-frequency logging. Prefer simpler algorithms and bounded work; use profiling or reproducible comparisons for material optimizations.
- **Security and operability:** check permissions, dependency exposure, credentials, resource limits, deterministic recovery, diagnostics, installation/upgrade/rollback and concurrent event handling as applicable.
- **Verification:** run relevant existing checks and verify the affected entry points. Record what was actually exercised, any assumptions and remaining limitations. Distinguish mock results from hardware validation.

## Optimization and power efficiency

Correctness, user-visible latency and idle efficiency are product requirements. Do not trade away correctness or clear ownership for unmeasured micro-optimizations.

Measure before and after material performance changes with the same workload and environment. Select relevant metrics: CPU wakeups and idle residency (PowerTOP/turbostat where applicable), wall power if measured, memory/RSS, startup time, event-to-frame latency, frame rate, throughput, binary/image size and CI cost. Record measurement conditions and hardware. Prefer eliminating unnecessary work, hardware-native effects, event-driven waits, backpressure, coalescing duplicate frames and bounded resources. Keep the normal/idle state especially inexpensive. Add instrumentation only when justified and avoid introducing permanent high-frequency polling for measurement.

## Review cadence and delivery gates

| When | Scope | Expected outcome |
|---|---|---|
| Before implementing a feature or changing an interface | Inspect related modules, existing contracts and reuse opportunities | Choose the smallest coherent design; document consequential decisions |
| Every pull request, before merge | Review the changed code and affected callers against the checklist | Fix introduced defects and meaningful new debt; disclose validation and unresolved findings |
| Before a milestone release (including 0.0.x, 0.1, 0.2, 0.3 and later) | Review the whole relevant codebase, dependency graph, contracts, obsolete code, performance and technical debt | Record findings and disposition; address release blockers before publication |
| When a module gains another responsibility, a rule is duplicated, a new backend/storage/API is introduced, or measurements show a regression | Targeted review of the affected boundary or hot path | Refactor while the scope is understood, or track justified follow-up |
| Before v1.0 | Full architecture, compatibility, maintainability, security, recovery and measured performance review | Resolve release blockers and document supported behavior |

Small cleanups directly related to a change can be included in its PR. Keep larger cross-cutting refactors focused and reviewable separately. Preserve behavior during refactoring; separate intentional contract changes and verify them explicitly.

Record material findings in the PR/issue or a milestone review note. Include affected code, concrete evidence, impact, proposed action and target milestone. Classify them as blocking (correctness, security, data loss, significant regression or unacceptable contract violation), targeted follow-up (identified maintainability/efficiency debt) or optional improvement. Do not merge a PR with an introduced blocking defect; do not publish with unresolved release blockers. Review follow-ups at the next milestone and avoid repeatedly deferring the same problem without justification.

## Automation budget

Keep review and architecture judgment independent of the CI minute budget. Before v0.3, retain the existing bounded build and smoke checks plus manual review and focused local checks. Introduce formal automated tests, formatting/linting and regression checks in v0.3 as scoped in the roadmap; evaluate their runtime and value before making them required. Apply formatting and lints locally when available, without broad formatting churn. Avoid a mandatory new job per review rule. Reuse build outputs and keep release verification separate from PR verification.
