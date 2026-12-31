# ADR 0004: Cloud-first releases

Use a public GitHub repository, standard hosted runners, AMD64-first statically linked MUSL builds with a pinned Rust toolchain and a manual release workflow. Publish compressed agent binaries and checksums in GitHub Releases and server images in GHCR. Minimize CI workload and temporary artifact retention; defer formal tests to v0.3, retain minimal smoke checks and manual validation. No scheduled nightly builds initially. Supply a version-aware standalone installer; no automatic production updates. Use SHA-256 and GitHub Artifact Attestations for release integrity and provenance; verify the release workflow, source ref and source commit. Prepare a draft release and publish only after maintainer review and installer readiness. Apache-2.0.

Install versioned executables in `/opt/notify-light/versions/<version>/notify-light`; use an atomic `/opt/notify-light/current` symlink and point `/usr/local/bin/notify-light` to the current executable. Preserve `/etc/notify-light` configuration and `/var/lib/notify-light` state across updates; use `/run/notify-light` for ephemeral resources. Keep current and previous versions by default, validate rollback schema compatibility, and separate installation from enrollment and starting hardware services. Future package-managed installations use their distribution paths and must not conflict with the standalone installer.

Reuse the existing PR build for one compressed preview artifact with a three-day retention period. Keep the executable smoke checks bounded and unchanged for routine feature development. Update a single comment on same-repository PRs, with read-only build permissions and isolated comment-writing jobs; fork previews are linked in the workflow summary. Explicit same-repository PR installs and offline stable rollback enter v0.1; broader preview channels and formal tests remain deferred. Use the same executable links, immutable preview directories with PR/build/run identity, an embedded preview version, and a separate last-stable pointer. Preview authentication and validation do not weaken signed installation. The public project distribution namespace is `https://projects.nararya.id/notify-light/`, with GitHub Releases as the binary source; domain deployment is separate.

For v0.2 server acceptance, server-affecting PRs also build and verify a
Linux AMD64 container image. An explicitly dispatched workflow can retain
one additional compressed image preview for three days, allowing the
maintainer to test on a Docker host without Cargo. This manual exception to
the original one-artifact budget incurs additional CI time. It does not
publish to a registry or alter the agent installer archive.

The public namespace implementation is refined by [ADR 0005: Unified public distribution](0005-public-distribution.md).
