#!/usr/bin/env bash
# Validate release inputs and write the tag and archive name to GitHub Actions.

set -euo pipefail

# Verify the requested version and the checked-out source.
[[ "$REQUESTED" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]
actual="$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')"
[[ "$REQUESTED" == "$actual" ]]
[[ "$(git rev-parse HEAD)" == "$GITHUB_SHA" ]]
tag="v$actual"

# Check for existing releases and tags only when creating a draft.
if [[ "$CREATE_DRAFT" == true ]]; then
  # Query all releases (including drafts), fail on API errors.
  existing="$(gh api --paginate "repos/$GITHUB_REPOSITORY/releases" --jq '.[].tag_name')"
  if grep -Fxq "$tag" <<< "$existing"; then
    echo 'error: release already exists' >&2
    exit 1
  fi
  existing_tag="$(git ls-remote --tags origin "refs/tags/$tag")"
  [[ -z "$existing_tag" ]] || { echo 'error: tag already exists' >&2; exit 1; }
fi

# Pass the validated values to later workflow steps.
echo "tag=$tag" >> "$GITHUB_OUTPUT"
echo "name=notify-light-$tag-linux-amd64" >> "$GITHUB_OUTPUT"
