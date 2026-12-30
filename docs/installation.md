# Standalone installation and lifecycle

The agent foundation targets Linux AMD64 (x86_64). The installer is a standalone POSIX shell script using GNU/Linux utilities. It installs a native binary and does not install OpenRGB, configure LEDs, create service units, or start an agent. All versions before v1.0 are experimental.

The first signed release, [v0.0.1](https://github.com/mfathonin/notify-light/releases/tag/v0.0.1), and the public distribution endpoint are available. The initial endpoint and installation were validated on Alpine Linux AMD64. Starting with v0.1.0, the installer supports explicit PR preview opt-in with a separate development trust model. Preview artifacts are not signed releases.

## Prerequisites

- Linux AMD64, a trusted POSIX shell and compatible Linux utilities. GNU tools are supported; BusyBox commands are accepted if they implement the required options and semantics.
- For installation/upgrade: curl with HTTPS support, OpenSSL, CA certificates, tar, and the local integrity/filesystem utilities reported by preflight. No GitHub account, GitHub CLI or jq.
- Root only for system installation. The installer never invokes sudo or installs missing prerequisites.

After saving the installer (see [download and install](#download-and-install)), run an independent, local prerequisite check before downloading release assets:

```sh
sh install.sh check --user
# On a server, run as root or explicitly elevate:
sudo sh install.sh check --system
```

The normal installer runs the same preflight before resolving/downloading a release or changing managed files. It reports all missing command groups and their purposes, tests available critical capabilities in a temporary directory (filesystem inspection, atomic link/version moves, file locking and archive extraction), and recommends packages for Alpine, Debian/Ubuntu/Proxmox, Fedora/RHEL derivatives and Arch. For an unknown distribution, it reports package names without guessing a command. Commands are suggestions only. POSIX shell and a usable temporary directory are assumed. Common CA bundle locations are checked advisorially; actual HTTPS always enforces certificate validation, including custom trust stores. Preflight also validates curl's HTTPS support and OpenSSL command availability without contacting a server.

For signed releases, the check action uses installation prerequisites and validates existing scope directories. It does not contact GitHub, inspect the release signing key, execute an agent, or create installation directories. Successful prerequisite checks do not imply release availability or hardware access. Status, rollback and uninstall skip the network/signature requirements; all use the applicable local utilities and isolated lock probe.

Examples when only OpenSSL is missing (run with appropriate privileges):

| Distribution | Suggested command |
|---|---|
| Alpine | `apk add openssl` |
| Debian/Ubuntu/Proxmox | `apt install openssl` |
| Fedora/RHEL derivatives | `dnf install openssl` |
| Arch | `pacman -S openssl` |

On minimal Alpine, some BusyBox utilities may not support the required options. If the capability check identifies an incompatible implementation, install only the indicated replacement, such as `coreutils`, `tar` or `flock`. A tar implementation that uses external gzip may also need the `gzip` package; the compressed archive probe reports it when necessary. A full GNU toolchain is not required if the existing commands pass. Distribution suggestions are not a claim of native end-to-end validation on every distribution; see PR acceptance evidence and the release validation status.

## Download and install

Download and inspect the installer from the official endpoint before executing it:

```sh
curl -fsSL https://projects.nararya.id/notify-light/install.sh -o install.sh
# Review the downloaded script before executing it.
cat install.sh
sh install.sh --help
sudo sh install.sh --system --version 0.1.0 # after publication
```

The public endpoint redirects to a reviewed, published installer revision. For a pinned direct download or independent comparison, use the installer from the selected published tag, e.g. [v0.0.1](https://raw.githubusercontent.com/mfathonin/notify-light/v0.0.1/scripts/install.sh) or [v0.1.0](https://raw.githubusercontent.com/mfathonin/notify-light/v0.1.0/scripts/install.sh). Starting with v0.1.1, the same standalone installer is also published at `dist/install.sh` in the release tag. The installer revision and the application release selected by `--version` are independent. Trust the installer through the selected source revision and HTTPS; inspect it before executing it, especially with elevated privileges. The embedded project verification key authenticates release assets, not the installer itself.

Specify a numeric version (with or without the v prefix), or omit it for the latest published stable release. Public assets are downloaded over HTTPS from the fixed GitHub repository. The signed archive name and executable version must match the selected tag. The default path accepts only official signed releases; draft assets are not publicly accessible. PR previews require explicit opt-in and follow a separate trust model.

For a trusted installer endpoint, the one-line convenience command is:

```sh
curl -fsSL https://projects.nararya.id/notify-light/install.sh | sh
```

Root defaults to system scope; a non-root caller without an explicit scope chooses system, user or cancel via the controlling terminal (not the script's stdin). Selecting system without root prints instructions and stops without making changes. Without a controlling terminal, non-root callers must explicitly specify a scope. Explicit options never prompt; conflicting scopes are rejected.

| Scope | Version root | Binary directory |
|---|---|---|
| `--system` (root) | /opt/notify-light | /usr/local/bin |
| `--user` (non-root) | ~/.local/opt/notify-light | ~/.local/bin |
| `--prefix DIRECTORY` | DIRECTORY/notify-light | DIRECTORY/bin |

```sh
# Explicit user choice for automation or personal installation.
sh install.sh --user
sh install.sh status --user
# Explicit system choice when elevated access is intentional.
sudo sh install.sh --system
```

Scopes apply to all lifecycle actions. Root cannot use --user; run as the intended user. The prefix must already exist, be owned by the caller and not be group/world writable. User scope requires an owned home and real, privately writable managed directories. The installer reports PATH guidance but never edits shell startup files.

## Layout and lifecycle

```text
/opt/notify-light/
  .managed
  .lock
  versions/
    v0.0.1/
      notify-light
      LICENSE
      BUILD.json
      .binary-sha256
  current -> versions/v0.0.1
  previous -> versions/<prior-version>   (after a successful switch)
/usr/local/bin/notify-light -> /opt/notify-light/current/notify-light
/usr/local/bin/nlight -> /usr/local/bin/notify-light   (optional)
```

The canonical executable is `notify-light`. An unrelated command, file or symbolic link is never overwritten. The optional alias is skipped on collision; use `--no-alias` to omit or remove only the managed alias.

Keep a copy of the installer for offline lifecycle operations. Execute the saved script using the same privileges and installation prefix:

```sh
sudo sh install.sh status
sudo sh install.sh upgrade
sudo sh install.sh upgrade --version 0.1.0 # after publication
sudo sh install.sh rollback
sudo sh install.sh rollback --version 0.0.1
sudo sh install.sh uninstall
```

Upgrade performs the same verification as a fresh install. Verified assets are staged in a temporary directory on the installation filesystem; existing version directories cannot silently be replaced by differing binaries. Activation atomically switches the current symlink. A failed download or verification leaves the active version intact. A serialized lifecycle lock protects concurrent installer operations. A power loss between changing the previous and current links may leave the previous pointer redundant, in which case use an explicit installed version for rollback. Installed versions are retained until explicit uninstall; automated pruning is deferred. The prior binary is checked against its recorded local digest before use. Configuration and application state are not migrated by this version of the installer.

Uninstall removes the managed command and alias links, version binaries and current/previous/last-stable links. It preserves unrelated links, `/etc/notify-light`, `/var/lib/notify-light`, existing services, OpenRGB configuration and the small managed directory/lock marker. It is safe to repeat. No uninstall option deletes application configuration or data.

For a private installation without root, create a directory owned by the calling user and pass the same prefix to every lifecycle operation:

```sh
mkdir -m 700 "$HOME/.local/notify-light-install"
sh install.sh install --prefix "$HOME/.local/notify-light-install"
```

This creates `DIRECTORY/notify-light` and `DIRECTORY/bin`. Add the bin directory to PATH yourself if desired. Use an administrator-controlled path for elevated operations and avoid writable shared ancestors.

## Trust and failure behavior

1. Resolve the selected numeric tag via the public latest-release redirect or explicit version; use HTTPS only and restrict redirects to HTTPS.
2. Download the version-specific AMD64 archive, SHA256SUMS and SHA256SUMS.sig from the fixed repository.
3. Verify the manifest with OpenSSL and the project public key embedded in the trusted installer. Require the exact archive name and SHA-256 hash.
4. Enforce the expected archive members and regular-file types. BUILD.json is authenticated within the archive; its channel, source and target are validated by the signing workflow rather than parsed on the host. The release workflow independently verifies GitHub provenance against the main source commit before signing.
5. Check the executable version before staging. For later local activation, verify the recorded local binary hash and version again.

There is no skip-verification option or fallback to unsigned assets. A missing or unconfigured public key, unavailable release, invalid signature, dependency failure or checksum mismatch stops installation before creating installation directories. A failed verification cannot switch the active executable. Local status, rollback and uninstall need no network or OpenSSL. The recorded local digest checks corruption of already verified installations; root or the prefix owner remains trusted.

The installer embeds the project's public verification key (see [release signing](delivery.md#release-signing)). Draft creation additionally requires the matching private key in GitHub Actions; the signer checks the pair before creating a draft. No release may be installed until signed assets are published. See [public distribution verification](delivery.md#public-project-distribution) for actual release acceptance evidence. Manual fixtures are not evidence of actual GitHub release delivery.

## Opt-in PR previews

Development reviewers only. A preview is not a signed release. Review the exact PR changes and workflow before installation; use a disposable VM or isolated prefix, not a production host. Until the public redirect is promoted, the endpoint may still serve the v0.0.1 installer, which does not understand preview directories. Keep the newer installer for **all** lifecycle operations after a preview has been activated.

Download only the generated `scripts/install.sh` from a reviewed, pinned revision (or use a trusted checkout). The same standalone script supports file execution and `curl | sh -s -- install --pr NUMBER`. A preview requires GitHub CLI authenticated as the user running the installer, Info-ZIP-compatible unzip (including ZIP member inspection), tar, gzip and the applicable existing Linux utilities. It does not require Python, jq, a companion script or OpenSSL. The signed-release path does not require gh or unzip. On minimal Alpine, install only missing/incompatible tools reported by `check --pr NUMBER` (for example `apk add gh unzip`).

```sh
gh auth login --hostname github.com
sh scripts/install.sh check --pr 9 --user
sh scripts/install.sh install --pr 9 --user
nlight -v
sh scripts/install.sh upgrade --pr 9 --user
sh scripts/install.sh status --user
sh scripts/install.sh rollback --stable --user
```

The example PR number must be an open, non-draft, same-repository PR targeting main with a successful current CLI build created by the updated workflow. Closed, failed, stale, ambiguous and expired previews are rejected. GitHub can regenerate a temporary merge commit for the same base and head. Verify the actual built commit's ordered base/head parents and tree against the current PR merge tree, rather than comparing synthetic merge commit IDs. Recheck the base, head, tree, run and artifact before activation. The installer verifies GitHub's ZIP digest and artifact identity, archive checksum, bounded archive contents, canonical BUILD.json (exact packaging format) and executable version before activation; this is not a release-signature check. GitHub and the reviewed PR/workflow are trusted. A preview executable runs with the invoking user's privileges. Do not forward personal GitHub credentials to root. System-scope preview installation requires separate authorized GitHub authentication for the executing root user; prefer a non-root review prefix.

Preview directories use `pr<PR>-<full-merge-SHA>-<run-ID>-<attempt>`. Both commands point to the same current version. A preview reports `notify-light VERSION+pr.PR.SHORTSHA` with `-v` and warns on human-readable commands (stderr; JSON remains machine-readable). Every preview install/upgrade resolves and verifies the current artifact; no automatic preview updates occur.

When switching from a signed release to a preview, the installer retains the last stable version locally. `rollback --stable` switches back without network access or GitHub credentials; an installation that has never had a signed release needs to install one first. Plain rollback selects the previous local version but cannot switch a signed release back to a preview without explicit PR opt-in. A normal install/upgrade without `--pr` always selects a signed release. Neither channel starts or restarts services.


### Standalone installer maintenance

Edit the POSIX modules in `scripts/installer/`, then run `sh scripts/build-installer.sh` to regenerate the tracked `scripts/install.sh` (the canonical generated installer). Do not edit generated content directly. The generator checks shell syntax; existing CLI/release CI verifies deterministic synchronization with `sh scripts/build-installer.sh --check`. Then run `python3 scripts/build-dist.py` and commit the generated public copy under `dist/install.sh`. Both existing CI workflows check the source and public copies without a new job or artifact. Python is required only for development synchronization, not installation. No source files are fetched by the installer at runtime. The generated script uses a complete outer shell group so a truncated input pipe cannot begin execution. Preview API JSON is filtered by the GitHub CLI itself; the local BUILD.json comparison intentionally requires the fixed canonical format emitted by the packaging script. Change that format and the verifier together.
