# Authenticated GitHub previews are explicitly opt-in, never release-signed.
# Use gh's built-in jq engine for API JSON, not a separate interpreter.
preview_api() (
    export GH_PROMPT_DISABLED=1 GH_PAGER=cat GH_DEBUG=
    timeout 120 gh api --hostname github.com --method GET "$@" </dev/null
)

# GitHub can regenerate a synthetic PR merge commit even when its parents and
# tree have not changed. Verify the full commit's ordered parents and tree.
preview_merge_tree() (
    commit_sha=$1
    base_sha=$2
    head_sha=$3
    for identity in "$commit_sha" "$base_sha" "$head_sha"; do
        preview_sha "$identity" || die "invalid merge commit identity"
    done
    tree=$(preview_api "repos/$REPO/git/commits/$commit_sha" --jq "
        if .sha == \"$commit_sha\" and (.parents | length) == 2
            and .parents[0].sha == \"$base_sha\" and .parents[1].sha == \"$head_sha\"
            and (.tree.sha | test(\"^[0-9a-f]{40}$\"))
        then .tree.sha else error(\"merge parents do not match current PR base and head\") end") ||
        die "cannot verify merge commit $commit_sha against the current PR"
    preview_sha "$tree" || die "invalid merge tree identity"
    printf '%s\n' "$tree"
)

preview_sha() {
    case "$1" in *[!0-9a-f]*) return 1 ;; esac
    [ "${#1}" -eq 40 ]
}

# The only interpolated query values are validated identifiers and base64 refs.
# Return an immutable snapshot with no executable shell syntax.
preview_snapshot() (
    base="repos/$REPO"
    workflow_path=.github/workflows/cli-check.yml
    pull=$(preview_api "$base/pulls/$pr" --jq '
        if .state == "open" and .draft == false
            and .head.repo.full_name == "mfathonin/notify-light"
            and .base.repo.full_name == "mfathonin/notify-light" and .base.ref == "main"
            and .mergeable == true
            and (.head.sha | test("^[0-9a-f]{40}$"))
            and (.base.sha | test("^[0-9a-f]{40}$"))
            and (.merge_commit_sha | test("^[0-9a-f]{40}$"))
        then [.head.sha, .base.sha, .merge_commit_sha, (.head.ref | @base64)] | join("|")
        else error("PR must be open, ready, same-repository, mergeable and target main")
        end') || die "cannot resolve PR #$pr (retry if merge revision is being calculated)"
    IFS='|' read -r head base_sha merge_sha branch64 extra <<EOF
$pull
EOF
    [ -z "$extra" ] || die "invalid PR response"
    preview_sha "$head" && preview_sha "$base_sha" && preview_sha "$merge_sha" || die "invalid PR commit identity"
    merge_tree=$(preview_merge_tree "$merge_sha" "$base_sha" "$head") || die "cannot verify current PR merge tree"
    case "$branch64" in ''|*[!A-Za-z0-9+/=]*) die "invalid PR branch identity" ;; esac

    workflow=$(preview_api "$base/actions/workflows/cli-check.yml" --jq '
        if .path == ".github/workflows/cli-check.yml" then .id
        else error("unexpected workflow identity") end') || die "cannot resolve CLI workflow"
    preview_number "$workflow" || die "invalid workflow ID"

    run=$(preview_api "$base/actions/workflows/$workflow/runs?event=pull_request&head_sha=$head&per_page=100" --jq "
        if .total_count > 100 then error(\"too many runs\") else
        [.workflow_runs[] | select(.event == \"pull_request\" and .head_sha == \"$head\"
            and (.head_branch | @base64) == \"$branch64\"
            and .workflow_id == $workflow and .path == \"$workflow_path\"
            and .repository.full_name == \"$REPO\" and .head_repository.full_name == \"$REPO\")]
        | if length == 0 then error(\"no current CLI build\") else
            max_by([.run_number, .run_attempt, .id])
            | if .status == \"completed\" and .conclusion == \"success\"
              then [.id, .run_attempt] | map(tostring) | join(\"|\")
              else error(\"latest CLI build has not succeeded\") end
          end
        end") || die "wait for the latest successful CLI build; no fallback to older runs"
    IFS='|' read -r run_id attempt extra <<EOF
$run
EOF
    [ -z "$extra" ] && preview_number "$run_id" && preview_number "$attempt" || die "invalid run identity"
    artifact=$(preview_api "$base/actions/runs/$run_id/artifacts?per_page=100" --jq "
        if .total_count > 100 then error(\"too many artifacts\") else
        [.artifacts[] | select(.name | test(\"^notify-light-pr$pr-[0-9a-f]{12}-$ASSET_TARGET$\"))]
        | if length != 1 then error(\"latest run has no unique PR preview\") else
            .[0] | if .expired == false and (.digest | test(\"^sha256:[0-9a-f]{64}$\"))
                and (.size_in_bytes | type == \"number\") and .size_in_bytes > 0 and .size_in_bytes <= 33554432
            then [.name, .id, .digest, .size_in_bytes] | map(tostring) | join(\"|\")
            else error(\"preview expired or artifact digest/size invalid\") end
          end
        end") || die "cannot identify one valid PR artifact from the latest run"
    IFS='|' read -r name artifact_id zip_digest zip_size extra <<EOF
$artifact
EOF
    [ -z "$extra" ] && preview_number "$artifact_id" && preview_number "$zip_size" || die "invalid artifact identity"
    short=${name#notify-light-pr$pr-}
    short=${short%-$ASSET_TARGET}
    case "$short" in *[!0-9a-f]*) die "invalid artifact revision" ;; esac
    [ "${#short}" -eq 12 ] && [ "$name" = "notify-light-pr$pr-$short-$ASSET_TARGET" ] || die "invalid artifact name"
    [ "$zip_size" -le 33554432 ] || die "unexpected ZIP size"
    case "$zip_digest" in sha256:*) ;; *) die "missing artifact digest" ;; esac
    hash=${zip_digest#sha256:}
    case "$hash" in *[!0-9a-f]*) die "invalid artifact digest" ;; esac
    [ "${#hash}" -eq 64 ] || die "invalid artifact digest"
    # Deliberately omit the volatile synthetic merge SHA; retain its tree.
    printf '%s|%s|%s|%s|%s|%s|%s|%s|%s\n' "$head" "$base_sha" "$merge_tree" "$run_id" "$attempt" "$short" "$artifact_id" "$zip_digest" "$zip_size"
)

preview_number() {
    case "$1" in ''|0*|*[!0-9]*) return 1 ;; esac
    [ "${#1}" -le 15 ]
}

# Bound both downloaded and expanded files. POSIX sh implementations may use
# different block sizes for ulimit; the explicit byte check enforces the limit.
preview_file() (
    output_path=$1
    shift
    (ulimit -f 65536 && "$@" </dev/null > "$output_path") || die "preview download or extraction failed"
    size=$(stat -c %s -- "$output_path") || die "cannot inspect preview file"
    [ "$size" -gt 0 ] && [ "$size" -le 33554432 ] || die "preview file exceeds size limit or is empty"
)

# Only use ZIP members as data, never extract their paths or permissions.
preview_zip() (
    unset UNZIP UNZIPOPT ZIPINFO ZIPINFOOPT
    export LC_ALL=C
    zip_path=$work/artifact.zip
    members=$(unzip -Z -1 "$zip_path") || die "cannot list preview ZIP"
    sorted=$(printf '%s\n' "$members" | LC_ALL=C sort)
    [ "$sorted" = "$(printf '%s\n' SHA256SUMS "$archive")" ] || die "unexpected ZIP members"
    listing=$(unzip -Z -l "$zip_path") || die "cannot inspect preview ZIP"
    printf '%s\n' "$listing" | awk -v archive="$archive" '
        $NF == "SHA256SUMS" || $NF == archive {
            if ($1 !~ /^[-?]/ || $4 !~ /^[0-9]+$/ || $4 == 0 || $4 > 33554432) exit 1
            count++
        }
        END { if (count != 2) exit 1 }
    ' || die "invalid ZIP entry type or size"
    for member in SHA256SUMS "$archive"; do
        preview_file "$work/$member" unzip -p "$zip_path" "$member"
    done
)

# BUILD.json is a fixed canonical packaging contract, not arbitrary JSON.
# Read the numeric version and compare the entire file to expected metadata.
# This avoids requiring a second JSON interpreter on minimal Linux hosts.
preview_metadata() (
    metadata=$work/extracted/BUILD.json
    version=$(LC_ALL=C awk -F '"' 'NR == 2 && $2 == "version" {print $4}' "$metadata")
    normalized=$(normalize_version "$version") || die "invalid preview workspace version"
    [ "$normalized" = "v$version" ] || die "invalid preview workspace version"
    cat > "$work/expected-build.json" <<EOF
{
  "version": "$version",
  "channel": "preview",
  "target": "x86_64-unknown-linux-musl",
  "source_sha": "$source",
  "pr_head_sha": "$head",
  "pr_number": "$pr",
  "run_id": "$run_id",
  "run_attempt": "$attempt"
}
EOF
    cmp -s "$metadata" "$work/expected-build.json" || die "preview build metadata mismatch; rebuild with current workflow"
    printf 'notify-light %s+pr.%s.%s\n' "$version" "$pr" "$short" > "$work/binary-version"
)

download_preview() {
    work=$(mktemp -d)
    plan=$(preview_snapshot) || die "cannot resolve a verified current preview"
    IFS='|' read -r head base_sha merge_tree run_id attempt short artifact_id zip_digest zip_size <<EOF
$plan
EOF
    archive=notify-light-pr$pr-$short-$ASSET_TARGET.tar.gz
    info "downloading PR #$pr preview"
    preview_file "$work/artifact.zip" preview_api "repos/$REPO/actions/artifacts/$artifact_id/zip"
    [ "$(stat -c %s -- "$work/artifact.zip")" = "$zip_size" ] || die "artifact ZIP size mismatch"
    [ "sha256:$(digest "$work/artifact.zip")" = "$zip_digest" ] || die "artifact ZIP digest mismatch"
    preview_zip
    expected_hash=$(digest "$work/$archive") || die "cannot hash preview archive"
    printf '%s  %s\n' "$expected_hash" "$archive" > "$work/expected-checksum"
    cmp -s "$work/SHA256SUMS" "$work/expected-checksum" || die "preview archive checksum mismatch"
    preview_file "$work/expanded.tar" gzip -dc "$work/$archive"
    extract_archive "$work/expanded.tar" ""
    # Extract the exact full built commit identity from the digest-verified
    # metadata, then check the canonical metadata and actual Git commit.
    source=$(LC_ALL=C awk -F '"' 'NR == 5 && $2 == "source_sha" {print $4}' "$work/extracted/BUILD.json")
    preview_sha "$source" && [ "$(printf '%.12s' "$source")" = "$short" ] ||
        die "preview build commit does not match artifact name"
    preview_metadata
    built_tree=$(preview_merge_tree "$source" "$base_sha" "$head") ||
        die "preview was not built from the current base and head; rebuild PR"
    [ "$built_tree" = "$merge_tree" ] || die "preview merge tree differs from current PR; rebuild PR"
    tag=pr$pr-$source-$run_id-$attempt
    [ "$(normalize_tag "$tag")" = "$tag" ] || die "invalid preview identity"
    [ "$(preview_snapshot)" = "$plan" ] || die "PR or workflow changed during download; retry"
    expected=$(cat "$work/binary-version")
    [ "$("$work/extracted/notify-light" --version)" = "$expected" ] || die "downloaded preview version mismatch"
}
