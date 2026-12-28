# Contributing

This project is at the foundation stage. Open an issue to discuss substantial changes. Use a short-lived branch, focused pull request and conventional commit message. Read AGENTS.md, DESIGN.md and [the maintainability guide](docs/maintainability.md).

Describe the change, manual verification, impacted hardware and limitations. Distinguish simulation from physical results. Keep real credentials and private lab configuration out of examples and logs. Do not require production machines to run CI.

Review the affected code against the maintainability checklist before submitting a PR. Document significant findings, verification and any justified follow-up. Milestone reviews also cover the broader codebase and technical debt.

Until v0.3, use lightweight compilation and manual smoke checks; formal test infrastructure is scheduled for v0.3. Release artifacts must be built from versioned source in GitHub Actions. Do not publish unverified builds as stable.

Contributions are licensed under Apache-2.0 unless otherwise agreed.
