# ADR 0007: Durable event ledger and active projection in SQLite

Accepted for v0.2 development, building on [ADR 0006](0006-server-event-arbitration.md).

## Contract

Use SQLite as the single durable source of truth, with no external database
service. The initial schema and parameterized statements live in
`crates/server/sql/` and are exercised directly by the bounded CI check.
The subsequent Rust storage adapter must use these same statements rather
than a second implementation. This PR does not open a database from the agent
or provide a running server; driver integration and deployment follow.

- Each accepted, **normalized per-target** update is appended to an event
  ledger. SQLite assigns a monotonically increasing signed integer revision
  (`AUTOINCREMENT`, mapped to the server domain's nonnegative revision).
  No client timestamp controls precedence. Gaps are allowed.
- Request identity is `(source, target, request_id)`. Retry with the same
  correlation, kind, progress, priority and absolute expiry is an idempotent
  no-op and returns the original revision via lookup. Reusing an identity for
  different content fails. The trusted server acceptance time is not compared.
  Retry producers must reuse the same request ID and normalized content.
  Future API TTL normalization and multi-target fan-out must preserve this
  contract; do not recalculate absolute expiry on retries or acknowledge
  a partially accepted fan-out.
- A projection keyed by `(target, source, correlation)` references the latest
  active update. A single insert atomically updates the ledger and projection
  via triggers. Complete, recover and acknowledge remove only that correlation
  from the target's active projection. Terminal records do not themselves
  select an effect; effect delivery and acknowledgment semantics are separate.
- The active snapshot omits records whose expiry is at or before the supplied
  server time; an expired latest update never exposes an older update.
  The Rust arbitration selector remains authoritative for ordering priorities.
  No timer or background polling is introduced by the schema.
- The ledger is append-only through the supported statements. No deletion or
  compaction policy is implemented yet; bounded retention must preserve
  deduplication for an explicitly documented retry window before production.
  Distinct out-of-order request IDs are accepted in server order; enforcing
  a producer-specific ordering policy is deferred to the ingress contract.

Schema version 1 uses SQLite STRICT tables and RETURNING, requiring SQLite
3.37 or newer. The connection owner must enable foreign keys and validate the
schema version before using the database. Apply the transactional initial
migration only to a new empty database; refuse unsupported versions.
Future migrations, connection serialization, transaction boundaries for
multi-target routing, input authorization, resource limits, backup/recovery
and durability settings belong to the Rust adapter and server startup path.
A caller should use one transaction, consume the returned revision or perform
the duplicate lookup, and commit before reporting acceptance.

Identifiers are bounded text at the SQL boundary. The application must still
validate normalized identities, authorization and byte limits before binding.
Priority must fit a signed 32-bit integer; progress must be determinate only
for progress events and between 0 and 100. Terminal events have no priority,
progress or expiry.

## Verification

The standard-library Python check is developer/CI tooling only. It exercises
the actual SQL against temporary SQLite databases, including database reopen,
duplicate and conflicting requests, revision allocation, projection changes,
expiry, terminal-event retries, draft transaction rollback and target isolation.
It adds no runtime interpreter dependency, no extra CI runner and no artifacts.
The existing Rust arbitration tests continue to cover priority selection.
