# Standalone installation and lifecycle

The agent foundation targets Linux AMD64 (x86_64). The installer is a standalone POSIX shell script using GNU/Linux utilities. It installs a native binary and does not install OpenRGB, configure LEDs, create service units, or start an agent. All versions before v1.0 are experimental.

The first signed release and public distribution endpoint are pending. The examples below describe the intended installation procedure once a published release exists. Preview artifacts are outside the installer's trust contract; preview installation is planned for v0.3.

## Prerequisites

- Linux AMD64, a trusted shell and GNU utilities (including coreutils, tar, find, awk, grep, sort and util-linux flock).
- For initial installation and upgrade, a current GitHub CLI (`gh`) that supports `gh attestation verify` with source digest, signer workflow and self-hosted runner constraints, plus `jq`.
- GitHub CLI authentication for the user running the installer. For a system installation this means root's GitHub CLI session, or an explicitly supplied read-capable GitHub token via the normal GitHub CLI environment. Do not pass credentials as installer arguments or embed them in scripts. Install GitHub CLI from its official distribution; the installer does not install dependencies.
- Root for the standard system paths. An explicit `--prefix DIRECTORY` can be used for a private, user-owned local installation.

## Download and install

Download and inspect the installer from the repository's tagged source after that version is published:

```sh
curl -fsSL https://raw.githubusercontent.com/mfathonin/notify-light/v0.0.1/scripts/install.sh -o install.sh
sh install.sh --help
sudo sh install.sh install --version 0.0.1
```

The planned convenience URL is `https://projects.nararya.id/notify-light/install.sh`. It is not deployed by the repository. The installer itself is trusted through the selected source revision and HTTPS; inspect the script before executing it, especially with elevated privileges. This does not replace the cryptographic verification of the downloaded release.

To install the latest published non-prerelease version, omit `--version`. Versions may be written as `0.0.1` or `v0.0.1`. The installer rejects draft, prerelease and nonnumeric versions. It uses only the fixed project repository on GitHub, regardless of where the installer is run from.

The future piped convenience command, assuming prerequisites and authentication are already configured:

```sh
curl -fsSL https://projects.nararya.id/notify-light/install.sh | sudo sh
```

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
sudo sh install.sh upgrade --version 0.0.2
sudo sh install.sh rollback
sudo sh install.sh rollback --version 0.0.1
sudo sh install.sh uninstall
```

Upgrade performs the same verification as a fresh install. Verified assets are staged in a temporary directory on the installation filesystem; existing version directories cannot silently be replaced by differing binaries. Activation atomically switches the current symlink. A failed download or verification leaves the active version intact. A serialized lifecycle lock protects concurrent installer operations. A power loss between changing the previous and current links may leave the previous pointer redundant, in which case use an explicit installed version for rollback. Installed versions are retained until explicit uninstall; automated pruning is deferred. The prior binary is checked against its recorded local digest before use. Configuration and application state are not migrated by this version of the installer.

Uninstall removes the managed command and alias links, version binaries and current/previous links. It preserves unrelated links, `/etc/notify-light`, `/var/lib/notify-light`, existing services, OpenRGB configuration and the small managed directory/lock marker. It is safe to repeat. No uninstall option deletes application configuration or data.

For a private installation without root, create a directory owned by the calling user and pass the same prefix to every lifecycle operation:

```sh
mkdir -m 700 "$HOME/.local/notify-light-install"
sh install.sh install --prefix "$HOME/.local/notify-light-install"
```

This creates `DIRECTORY/notify-light` and `DIRECTORY/bin`. Add the bin directory to PATH yourself if desired. Use an administrator-controlled path for elevated operations and avoid writable shared ancestors.

## Trust and failure behavior

1. Resolve the selected published release tag to a commit using GitHub.
2. Download only the expected AMD64 archive and SHA256SUMS.
3. Require successful GitHub provenance verification for both assets, scoped to the project, release workflow, `refs/heads/main`, tag commit and GitHub-hosted runners.
4. Verify the exact checksum manifest, enforce the expected archive members and regular-file types, and compare BUILD.json version, release channel, target and commit.
5. Check the executable version before staging. For later local activation, verify the locally recorded binary hash and version again.

There is no skip-verification option or fallback to unsigned assets. If a release, tag, authentication, dependency or attestation is unavailable, the installer fails and does not switch the active executable. Local status, rollback and uninstall do not need GitHub credentials. The recorded local digest is a corruption check for already verified installations; root or the prefix owner remains trusted.

The full release workflow dry run succeeded before this milestone. During installer development, isolated lifecycle fixtures exercising verified/failed mock responses are manual checks, not evidence of live attestation verification. Validate installation with the first actual signed release before announcing the public endpoint as working.
