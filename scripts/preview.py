#!/usr/bin/env python3
"""Resolve and fetch explicitly trusted same-repository PR previews.

Never executes a downloaded binary or changes installation paths.
SPDX-License-Identifier: Apache-2.0
"""
import hashlib
import io
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tarfile
import zipfile

REPO = "mfathonin/notify-light"
WORKFLOW = ".github/workflows/cli-check.yml"
LIMIT = 32 * 1024 * 1024
SHA = re.compile(r"[0-9a-f]{40}")
NUMBER = re.compile(r"[1-9][0-9]*")
VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def gh_api(endpoint, output=None):
    env = os.environ.copy()
    env["GH_PROMPT_DISABLED"] = "1"
    env.pop("GH_DEBUG", None)
    result = subprocess.run(
        ["gh", "api", "--hostname", "github.com", "--method", "GET", endpoint],
        env=env, stdout=output if output is not None else subprocess.PIPE,
        check=True, timeout=120,
    )
    if output is None:
        return json.loads(result.stdout)


def snapshot(pr):
    base = f"repos/{REPO}"
    pull = gh_api(f"{base}/pulls/{pr}")
    require(pull["state"] == "open" and not pull["draft"], "PR must be open and ready for review")
    require(pull["head"]["repo"]["full_name"] == REPO, "fork previews are not supported")
    require(pull["base"]["repo"]["full_name"] == REPO and pull["base"]["ref"] == "main",
            "PR must target main in the project repository")
    head = pull["head"]["sha"]
    source = pull["merge_commit_sha"]
    require(pull["mergeable"] is True and SHA.fullmatch(head or "") and SHA.fullmatch(source or ""),
            "PR merge revision unavailable; retry after GitHub calculates it")
    workflow = gh_api(f"{base}/actions/workflows/cli-check.yml")
    require(workflow["path"] == WORKFLOW, "unexpected workflow identity")
    runs = gh_api(f"{base}/actions/workflows/{workflow['id']}/runs?event=pull_request&head_sha={head}&per_page=100")
    require(runs["total_count"] <= 100, "too many matching workflow runs; refusing ambiguity")
    matching = [
        r for r in runs["workflow_runs"]
        if r["event"] == "pull_request" and r["head_sha"] == head
        and r["head_branch"] == pull["head"]["ref"]
        and r["workflow_id"] == workflow["id"] and r["path"] == WORKFLOW
        and r["repository"]["full_name"] == REPO and r["head_repository"]["full_name"] == REPO
    ]
    require(matching, "no CLI build for the current PR head")
    run = max(matching, key=lambda r: (r["run_number"], r["run_attempt"], r["id"]))
    require(run["status"] == "completed" and run["conclusion"] == "success",
            "latest CLI build has not succeeded; do not fall back to an older build")
    run_id, attempt = str(run["id"]), str(run["run_attempt"])
    require(NUMBER.fullmatch(run_id) and NUMBER.fullmatch(attempt), "invalid run identity")
    name = f"notify-light-pr{pr}-{source[:12]}-linux-amd64"
    listing = gh_api(f"{base}/actions/runs/{run_id}/artifacts?per_page=100")
    require(listing["total_count"] <= 100, "too many artifacts; refusing ambiguity")
    artifacts = [a for a in listing["artifacts"] if a["name"] == name]
    require(len(artifacts) == 1, "current merge revision has no unique preview; rebuild the PR")
    artifact = artifacts[0]
    require(artifact["expired"] is False, "preview expired; rerun the build")
    digest = artifact.get("digest") or ""
    require(re.fullmatch(r"sha256:[0-9a-f]{64}", digest), "artifact digest unavailable")
    size = artifact["size_in_bytes"]
    require(isinstance(size, int) and 0 < size <= LIMIT, "unexpected ZIP size")
    artifact_id = str(artifact["id"])
    require(NUMBER.fullmatch(artifact_id), "invalid artifact identity")
    return {
        "pr": pr, "head": head, "source": source, "run_id": run_id, "attempt": attempt,
        "name": name, "artifact_id": artifact_id, "digest": digest, "size": size,
        "tag": f"pr{pr}-{source}-{run_id}-{attempt}",
    }


def hash_bytes(data):
    return hashlib.sha256(data).hexdigest()


def unpack(plan, work):
    archive_name = plan["name"] + ".tar.gz"
    zip_path = work / "artifact.zip"
    with zip_path.open("wb") as output:
        gh_api(f"repos/{REPO}/actions/artifacts/{plan['artifact_id']}/zip", output)
    require(zip_path.stat().st_size == plan["size"], "artifact ZIP size mismatch")
    require("sha256:" + hash_bytes(zip_path.read_bytes()) == plan["digest"], "artifact ZIP digest mismatch")
    with zipfile.ZipFile(zip_path) as zipped:
        files = zipped.infolist()
        require(sorted(i.filename for i in files) == sorted([archive_name, "SHA256SUMS"]),
                "unexpected ZIP members")
        for item in files:
            mode = stat.S_IFMT(item.external_attr >> 16)
            require(not item.is_dir() and mode in (0, stat.S_IFREG)
                    and 0 < item.file_size <= LIMIT, "invalid ZIP entry")
        archive = zipped.read(archive_name)
        checksum = zipped.read("SHA256SUMS")
    require(checksum == f"{hash_bytes(archive)}  {archive_name}\n".encode(),
            "preview archive checksum mismatch")
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as tar:
        files = {}
        for member in tar:
            require(member.name in {"BUILD.json", "LICENSE", "notify-light"}
                    and member.name not in files, "unexpected archive member")
            require(member.isfile() and 0 < member.size <= LIMIT,
                    "archive entries must be bounded regular files")
            files[member.name] = tar.extractfile(member).read()
        require(set(files) == {"BUILD.json", "LICENSE", "notify-light"},
                "missing archive members")
    metadata = json.loads(files["BUILD.json"])
    version = metadata.get("version")
    require(isinstance(version, str) and VERSION.fullmatch(version), "invalid workspace version")
    expected = {
        "channel": "preview", "target": "x86_64-unknown-linux-musl",
        "source_sha": plan["source"], "pr_head_sha": plan["head"], "pr_number": plan["pr"],
        "run_id": plan["run_id"], "run_attempt": plan["attempt"],
    }
    require(all(metadata.get(k) == v for k, v in expected.items()), "preview build metadata mismatch; rebuild with current workflow")
    require(snapshot(plan["pr"]) == plan, "PR or workflow changed during download; retry")
    dest = work / "extracted"
    dest.mkdir()
    for name, data in files.items():
        (dest / name).write_bytes(data)
    (dest / "notify-light").chmod(0o755)
    (work / "binary-version").write_text(
        f"notify-light {version}+pr.{plan['pr']}.{plan['source'][:12]}\n", encoding="utf-8"
    )


def main():
    if len(sys.argv) != 4 or sys.argv[1] not in ("resolve", "download"):
        raise ValueError("usage: preview.py resolve|download PR WORKDIR")
    action, pr, path = sys.argv[1:]
    require(NUMBER.fullmatch(pr), "invalid PR number")
    work = Path(path)
    if action == "resolve":
        plan = snapshot(pr)
        (work / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
        (work / "tag").write_text(plan["tag"] + "\n", encoding="utf-8")
    else:
        plan = json.loads((work / "plan.json").read_text(encoding="utf-8"))
        require(plan["pr"] == pr, "preview plan mismatch")
        unpack(plan, work)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError,
            zipfile.BadZipFile, tarfile.TarError) as error:
        print(f"notify-light: preview error: {error}", file=sys.stderr)
        sys.exit(1)
