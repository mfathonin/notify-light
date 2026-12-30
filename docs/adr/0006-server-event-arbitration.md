# ADR 0006: Server-side event arbitration

Accepted for the v0.2 development milestone.

Keep the central server's domain logic in a separate workspace library
(`notify-light-server`). The installed agent does not depend on it. The
existing validated progress value moves into a hardware-independent core
module; retain the existing renderer import as a re-export.

An active notification is identified by its authenticated source, correlation
ID and routed logical target (not an OpenRGB device index). Persist one current
record for each such key. Represent determinate progress, indeterminate
progress and persistent alerts separately. A progress value of 0 or 100 is
still progress; completion and recovery are explicit lifecycle updates.

Choose the effective active notification per target, using higher signed
integer priority first, then the most recently accepted update by a
server-assigned revision. Assign revisions transactionally in the eventual
storage layer; do not trust a caller's timestamp or priority authorization.
Receiving a duplicate must not allocate a new revision or change precedence.
Expiry is evaluated against a caller-supplied server time (UTC Unix seconds,
exclusive expiry boundary); no candidate means idle. Updating a preempted
notification must not lose its latest state.

Completion, recovery and acknowledgment remove the corresponding active
record; a completion effect is a bounded transition, not a persistent active
record. Its delivery, replay protection and interaction with competing events
will be implemented with durable storage and the agent transport. Do not
replay an effect merely because an agent reconnects. Restore the latest
eligible notification after a higher-priority event clears.

The first implementation is a pure snapshot selector, not an event store,
HTTP endpoint, or agent transport. Linear selection over a target's active
snapshot is straightforward and replayable; the storage layer must constrain
snapshot size and may use indexed selection if measurements justify it.
No external dependency, background timer, or changes to the released agent
are needed. The server will later use SQLite as the durable source of truth,
with deduplication, bounded input, authenticated identities, transactional
revisions and expiry scheduling at that boundary. Defer the specific wire
schema, retry and acknowledgment contract until those interfaces are built.

## Verification

The arbitration contract is an essential server boundary with no executable
or hardware interface to exercise manually. Run its two focused tests in the
existing PR build job, reusing the pinned MUSL target and build outputs. No
additional runner, artifacts or local development toolchain are required for
maintainer acceptance. This is a bounded contract check, not the comprehensive
quality pipeline planned for v0.3. Physical LED acceptance remains separate.
