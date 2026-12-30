# ADR 0007: Durable event ledger and active projection in SQLite

Accepted for v0.2 development, building on [ADR 0006](0006-server-event-arbitration.md).

## Contract

Use SQLite as the single durable source of truth, with no external database
service. The initial schema and parameterized statements live in
`crates/server/sql/` and are exercised directly by the bounded CI check.
The Rust storage adapter uses these same statements via rusqlite with bundled
SQLite and no default driver features. The agent does not depend on the server
or open a database. A running service and deployment are separate steps.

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

Schema version 1 uses SQLite STRICT tables and RETURNING. The Rust connection
owner enables foreign keys, disables trusted schema, uses FULL synchronous
mode and a five-second busy timeout. It checks both application_id (NLIT)
and user_version in an immediate transaction before migrating an empty
database; refuse unknown databases and versions. The caller supplies an
explicit path in a private application-owned directory; symlink database
paths are refused. Directory creation, ownership and backup policy belong
to server startup. Each acceptance is committed before a receipt is returned.
The storage owner serializes mutations; multi-target routing transactions and
authorization are deferred to ingress. Schema v1 has not been deployed yet.

Limit eligible active notifications to 1024 per target. Reject an overflowing
new active update inside the write transaction; reads fail rather than
silently discard records if the limit is exceeded (including clock rollback).
This is not a ledger retention limit. Expired rows remain in the projection
until replaced or closed; retention and cleanup need a separate policy.

Build the independent agent for MUSL as before. Test the SQLite-backed Rust
server natively on the same AMD64 CI runner (the bundled driver compiles C);
server image packaging will include both root and server-only license notices.
No Python, SQLite system package or C compiler is required on agent hosts.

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
Rust tests also exercise the actual adapter, including durable reopen,
conflicting retries, priority/expiry, terminal updates, incompatible databases,
input validation and transactional capacity rejection. The existing arbitration
tests continue to cover priority selection.
