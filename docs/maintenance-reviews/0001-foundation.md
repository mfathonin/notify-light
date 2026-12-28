# Foundation maintainability review

Scope: v0.0.1 CLI/core foundation and PR #3 delivery automation, reviewed from revision `f8ca1b720f4fd42623bf4467aee866d2c7a4d9a8`. This is a source-structure review; it does not establish physical LED performance or power efficiency.

## Structure assessment

- The agent CLI has dedicated parsing, routing, help, output and command handlers. Common status/doctor inspection is shared. Configuration path handling and passive diagnostics are in the core crate.
- The workspace currently has no external Rust dependencies and no runtime or hardware backend. Maintain the established event/layout/backend boundaries when adding those features; creating empty crates now would add overhead.
- CI orchestration and scripting are separated. Preview and release use the same bounded smoke and packaging scripts. Build outputs are reused.

## Findings and follow-up

| Priority | Finding and evidence | Action / target |
|---|---|---|
| Blocking for delivery | In `.github/scripts/package-agent.sh`, conditional `readelf` pipelines could treat an inspection error as absence of dynamic linkage. | Fixed in PR #3 by checking successful inspection before interpreting results; verify rejection and real CI packaging. |
| Targeted | The workspace manifest is the version authority, but the same Python TOML version reader is repeated in three CI scripts. Preview/release also repeat target and naming assumptions. | Share version/target helpers where needed during PR #4 installer and release work; revisit target structure at ARM64 in v0.3. |
| Targeted | `cli/help.rs` duplicates the default config path from `core/src/config.rs`. Command name/help definitions can drift as commands grow. | Reuse the config constant and consolidate command metadata when adding the next CLI commands in PR #4/v0.1. |
| Targeted | `agent/src/output.rs` hand-builds JSON and passes string result states, while inspection/reporting take several boolean arguments. This is small today but becomes brittle as contracts expand. | Introduce typed report/result data and evaluate standard serialization when expanding agent/API schemas in v0.1–v0.2; cover schema compatibility in v0.3. |
| Optional | `preview-comment.py` still combines comment lookup, state detection and rendering in its main function; Python metadata helpers already isolate I/O in part. | Split rendering from discovery/update when adding preview functionality; keep fixture coverage with formal checks in v0.3. |
| Targeted | `status` collects host diagnostics (including PATH lookup) although only doctor displays them. | Revisit when adding runtime status in v0.1; measure before optimizing. |

No broad application rewrite is proposed at this stage. Revisit these items at the associated PR or milestone, and review correctness, latency, idle residency and memory once executable hardware/runtime paths exist.
