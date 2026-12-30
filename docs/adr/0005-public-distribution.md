# ADR 0005: Unified public distribution

Status: Accepted; implementation targeted for v0.1.1.

## Context

The public installer and editor schema URLs must use the same stable project
namespace and one Cloudflare redirect. The canonical installer lives under
`scripts/install.sh` while schemas live under `schemas/v1/`; their public
paths do not mirror the repository. v0.1.0 was published before the agreed
distribution layout was implemented. Its tag and release remain immutable.
Previously `dist/` was ignored and used for local CI packaging.

## Decision

Reserve a tracked `dist/` directory for the exact public layout: the
standalone installer at `dist/install.sh` and six JSON schemas in
`dist/schema/v1/`. Generate byte-identical copies from the canonical files;
never edit copies separately. Verify generation and reject unexpected entries,
symlinks or drift in both existing CI workflows before compiling. Move temporary
binary archives and checksums to ignored `target/delivery/`; preserve the
preview ZIP and signed release asset contracts. Include public distribution and
canonical schema changes in the PR build trigger.

Use one Cloudflare HTTPS wildcard Single Redirect (302) from
`https://projects.nararya.id/notify-light/*` to the reviewed immutable release
tag's `dist/${1}`. After a release passes direct tagged verification, the
maintainer updates only the tag, then verifies every public mapping. No
Cloudflare credentials, paid regex, Worker or separate hosting are required.
Schema version 1 is independent of the application version. Existing public
URLs, offline schema export, signature verification and CLI behavior stay
unchanged.

## Alternatives and consequences

Separate redirects or a Bulk Redirect list would preserve old public paths
but require multiple mappings to maintain. Moving the authoritative installer
or schemas would disrupt existing developer paths and pinned references.
Generated copies introduce small repository duplication; synchronization
checks eliminate silent drift and the exact layout bounds exposed files.
Files reside in Git, rather than only in a release artifact, because the
raw tagged source is the public distribution target. Binary assets are still
built, attested and signed separately.

Do not edit or republish v0.1.0. Deliver the change as a signed v0.1.1 patch;
retain the old redirect until publication and validation. Restore the previous
rule if promotion fails. See [delivery](../delivery.md#public-project-distribution)
and [release checklist](../releases/v0.1.1.md).
