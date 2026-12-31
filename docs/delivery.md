# Builds, previews and releases

## PR previews

The CLI check uses the pinned toolchain in `rust-toolchain.toml` and builds once for `x86_64-unknown-linux-musl`. The existing small executable smoke check runs against that build. Package a stripped copy into one compressed artifact, with `SHA256SUMS` alongside the archive and `BUILD.json` inside it. The archive preserves executable permissions. No compilation intermediates are uploaded.

Open or update a PR touching the workflow, scripts, toolchain or Rust workspace to generate a preview. Same-repository PRs receive a single bot comment updated for pending, successful and unsuccessful revisions; it identifies both the PR head and actual merge commit built. Superseded runs are cancelled and comment updates check the current PR head and run/attempt. External fork builds have read-only permissions, no comment-writing job, and a download link in the Actions summary when successful. For a branch build without a PR, dispatch CLI check on that branch after the workflow is on main. Artifacts expire after three days; regenerate by running the workflow again. GitHub authentication is required to download.

Download the archive using the PR link or the command in the comment. Extract the Actions artifact ZIP if using a browser, then verify the enclosed archive in a separate temporary directory:

```sh
sha256sum -c SHA256SUMS
tar -xzf notify-light-*.tar.gz
cat BUILD.json
./notify-light -v
./notify-light doctor
```

The checksum detects corruption, not publisher authenticity. Inspect the exact PR revision and workflow before executing a development build. Use a disposable or dedicated review installation. Opt-in PR installation and stable rollback are part of v0.1; see [preview installation](installation.md#opt-in-pr-previews). The preview version includes PR number and the actual built commit's short SHA. GitHub artifact digest and metadata validation are not release signing. The first builds target Linux AMD64 only.

The distributed installer remains a single generated POSIX script, built deterministically from source modules and checked within the existing jobs. See [installer maintenance](installation.md#standalone-installer-maintenance).

## Official release

The root `Cargo.toml` workspace version is the single application version source; update `Cargo.lock` when changing it. The tagged version is `v<version>`. The manual Release workflow only runs its build job on main. Enter the numeric version from Cargo.toml. Leave Create draft unchecked for a dry run: compile, execute the same small smoke check, package, and report size without creating a tag or release or uploading intermediate artifacts. Once the installer is verified, check Create draft to attest the archive and checksum file, verify both against the release workflow, main ref and source commit, sign SHA256SUMS using the configured project key, then create an unpublished draft release pinned to the source SHA. Existing tags/releases are rejected; no clobber or auto-publish.

Review the draft assets, source revision, attestation and installation readiness before publishing manually. If a draft creation partially fails, inspect and clean up the incomplete draft manually before retrying. Do not replace published release assets. Keep release immutability enabled; v0.0.1 was published with immutability enabled.

Distribution files:

```text
notify-light-v0.0.1-linux-amd64.tar.gz
SHA256SUMS
SHA256SUMS.sig
```

Each archive contains the executable, LICENSE and BUILD.json. GitHub stores attestation records separately. A reviewer with GitHub CLI can verify a downloaded release archive using the actual source SHA from the release workflow:

```sh
sha256sum -c SHA256SUMS
gh attestation verify notify-light-v0.0.1-linux-amd64.tar.gz \
  --repo mfathonin/notify-light \
  --signer-workflow mfathonin/notify-light/.github/workflows/release.yml \
  --source-ref refs/heads/main \
  --source-digest SOURCE_COMMIT_SHA
```

Apply the same provenance verification to SHA256SUMS. A checksum alone is not publisher authentication. The standalone installer instead verifies the signed checksum using the embedded project public key, the exact archive filename and digest, and the executable version. CI verifies GitHub provenance before signing. This separates maintainer provenance from anonymous end-user verification. See [installation and lifecycle](installation.md). Each new signed release must be validated before claiming its installation path is verified. No release is published by this workflow. All pre-1.0 versions are experimental.

## Release signing

The installer has one embedded public key (inspect with `sh scripts/install.sh --print-release-public-key`). The initial key is embedded through a reviewed PR. For initial setup or future rotation, a maintainer generates a dedicated signing key offline, updates the embedded public PEM through review, and sets the matching private PEM as the GitHub Actions repository secret `RELEASE_SIGNING_KEY`. For example, on a trusted administrator workstation:

```sh
umask 077
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out notify-light-release-private.pem
openssl pkey -in notify-light-release-private.pem -pubout -out notify-light-release-public.pem
```

Never commit or share the private PEM, including in logs or chat. Keep an encrypted offline backup and restrict repository write/workflow and secret management permissions; prefer approval-protected release execution. The CI signer checks that the private key matches the installer's public key; only the resulting signature is published. Dry runs require neither a signing secret nor a configured key. Draft creation fails closed without both.

For independent verification, obtain the public key from a previously trusted installer revision:

```sh
sh install.sh --print-release-public-key > release-public.pem
openssl dgst -sha256 -verify release-public.pem -signature SHA256SUMS.sig SHA256SUMS
sha256sum -c SHA256SUMS
```

This trust model authenticates releases to the project signing key, not directly to GitHub workflow identity on the host. The signing workflow still validates both GitHub attestations before signing. If the key is lost or compromised, pause releases, remove the secret, communicate revocation through trusted project channels and publish a reviewed installer with a replacement public key; old installers must be replaced before trusting new releases. Existing signed releases require the corresponding previously trusted key. Document key transitions and never silently bypass signature verification.

## Public project distribution

The public umbrella is `projects.nararya.id`. The official installer endpoint is `https://projects.nararya.id/notify-light/install.sh`. Starting with v0.1.1, the immutable release tag contains a dedicated, tracked `dist/` tree whose paths mirror the public namespace. GitHub Releases remains the binary source; no Worker, origin server, tunnel or extra artifact store is needed. See [ADR 0005](adr/0005-public-distribution.md).

### Maintain the distribution tree

After editing installer modules or schema sources, regenerate canonical files as applicable, then synchronize the public tree:

```sh
sh scripts/build-installer.sh
python3 .github/scripts/config-schema.py
python3 scripts/build-dist.py
```

Commit the generated files with the source changes. The existing CLI and Release workflows check canonical generation and exact public contents before building. The public directory contains only the seven approved files; extra paths and symlinks fail the check. Temporary binary archives and checksums are staged under ignored `target/delivery/`, never in `dist/`. The release assets and preview ZIP layout are unchanged. No Python is needed on installation hosts.

### Cloudflare promotion

Keep the existing redirect until the new signed release is published and direct tagged installation passes. Use one HTTPS Single Redirect with **Wildcard pattern**:

| Setting | Value |
|---|---|
| Request URL | `https://projects.nararya.id/notify-light/*` |
| Target URL | `https://raw.githubusercontent.com/mfathonin/notify-light/v0.1.1/dist/${1}` |
| Status code | 302 |
| Preserve query string | Disabled |

One asterisk captures the remaining path, including nested schema paths. Do not use a moving branch or an unpublished tag. The hostname must be proxied. The installer revision and selected binary version are independent. A new release promotion changes only the tag in the target URL. The earlier v0.0.1 and v0.1.0 tags lack this distribution tree; keep their original installer path for pinned historical downloads.

| Public path | Path under tagged base |
|---|---|
| `/notify-light/install.sh` | `dist/install.sh` |
| `/notify-light/schema/v1/config.json` | `dist/schema/v1/config.json` |
| `/notify-light/schema/v1/fragment.json` | `dist/schema/v1/fragment.json` |
| `/notify-light/schema/v1/{backends,layouts,presets,devices}.json` | `dist/schema/v1/{backends,layouts,presets,devices}.json` (matching filename) |

### Distribution release checklist

- Publish only after maintainer review and signing/provenance checks.
- Verify the signed release using the tagged installer before promoting an updated installer revision.
- After verifying all seven tagged files, manually update the Cloudflare rule to the reviewed published tag. Keep the previous target for recovery. Do not grant CI DNS or Cloudflare credentials for this step.
- Verify the HTTPS response and redirect target; download all seven files through both the official endpoints and tagged GitHub URLs and compare SHA-256 digests. Confirm unknown paths do not expose unrelated source files. Validate prerequisite checks and installation on a representative host.
- If the endpoint or new installer fails acceptance, restore the previously verified installer target where compatible with the release signing key and distribution contract. Redirect rollback does not roll back already installed binaries; use the local lifecycle commands. Never disable signature verification.

### Initial distribution acceptance

Maintainer-reported native Alpine Linux AMD64 verification on 2026-12-28:

| Check | Result |
|---|---|
| HTTPS endpoint | HTTP 302 to the v0.0.1 tagged installer |
| Official endpoint vs tagged source | Matching SHA-256 digests |
| Local `check` and `status` | Passed; v0.0.1 active |
| Public one-line install | Successfully reinstalled v0.0.1 with release signature and checksum verification |
| `nlight -v` | `notify-light 0.0.1` |

Both installer downloads reported SHA-256 `e389c82e8af886c5ee761e8dda0867fd9cabebd0225066586f432eb4b7ea1fc6`. The [v0.0.1 release](https://github.com/mfathonin/notify-light/releases/tag/v0.0.1) had previously been installed from its tagged source on the same platform. This is evidence of initial delivery, not native validation of all distributions, cross-version upgrade/rollback or hardware control.

## CI scope

A single AMD64 agent preview build and native server contract tests per PR, no nightly schedules, one three-day agent artifact per successful run, and the fixed essential smoke check. Server-affecting PRs also build and verify a server image. An explicitly dispatched image workflow may retain one additional three-day image preview for Docker-host acceptance without Cargo, as recorded in ADR 0004. Only same-repository PRs receive write-token comments. Comment jobs use a sparse checkout of `.github/scripts/preview-comment.py` at the workflow revision without persisting checkout credentials. The build job uses a read-only token. Release workflow is independent and manually dispatched. Comprehensive tests and ARM64 arrive in v0.3; server image publishing follows the server milestone.
