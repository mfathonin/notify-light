"""Render and update the sticky preview comment for the current PR revision."""

import json
import os
import re
import subprocess
from datetime import datetime, timezone


def api(path, *args, payload=None):
    cmd = ["gh", "api", path, *args]
    if payload is not None:
        cmd += ["--input", "-"]
    return subprocess.check_output(
        cmd, input=json.dumps(payload).encode() if payload is not None else None
    )


# Metadata is presentation-only: leave the comment usable if a read fails.
def metadata(path):
    try:
        return json.loads(api(path))
    except (subprocess.CalledProcessError, ValueError):
        print("Optional Actions metadata unavailable.")
        return {}

def utc(value):
    return datetime.fromisoformat(value.replace("Z", "+00:00")).astimezone(timezone.utc)


def elapsed(repo, run_id, attempt, state):
    if state == "pending":
        return "Running"
    path = f"repos/{repo}/actions/runs/{run_id}/attempts/{attempt}"
    run = metadata(path)
    jobs = metadata(path + "/jobs").get("jobs", [])
    finish = next((j.get("completed_at") for j in jobs
                   if j.get("name") == "compile-and-smoke"), None)
    try:
        seconds = int((utc(finish) - utc(run["run_started_at"])).total_seconds())
        if seconds < 0:
            return "Unavailable"
        minutes, seconds = divmod(seconds, 60)
        return f"{minutes}m {seconds:02d}s"
    except (KeyError, TypeError, AttributeError, ValueError):
        return "Unavailable"


def archive_size(value):
    size = int(value)
    if size >= 1_000_000:
        return f"{size / 1_000_000:.1f} MB"
    return f"{size / 1_000:.1f} KB"


def expiry(repo, artifact_id):
    artifact = metadata(f"repos/{repo}/actions/artifacts/{artifact_id}")
    try:
        return utc(artifact["expires_at"]).strftime("%Y-%m-%d %H:%M:%S UTC")
    except (KeyError, TypeError, AttributeError, ValueError):
        return "Unavailable — check artifact details"


def main():
    e = os.environ
    repo, pr = e["GITHUB_REPOSITORY"], e["PR_NUMBER"]
    head, built = e["PR_HEAD_SHA"], e["GITHUB_SHA"]
    run_id, attempt = int(e["GITHUB_RUN_ID"]), int(e["GITHUB_RUN_ATTEMPT"])
    state = e["STATE"]
    marker = "<!-- notify-light-preview -->"
    run_url = f'{e["GITHUB_SERVER_URL"]}/{repo}/actions/runs/{run_id}'

    def current():
        data = json.loads(api(f"repos/{repo}/pulls/{pr}"))
        return data["state"] == "open" and data["head"]["sha"] == head

    if not current():
        print("Skipping superseded or closed PR.")
        raise SystemExit(0)

    # Find only our own bot's marker, not a contributor-supplied comment.
    pages = json.loads(api(f"repos/{repo}/issues/{pr}/comments", "--paginate", "--slurp"))
    existing = next((c for page in pages for c in page
                     if c["user"]["login"] == "github-actions[bot]"
                     and c["body"].startswith(marker)), None)

    if existing:
        previous = re.search(r"<!-- run:(\d+):(\d+):(\d+) -->", existing["body"])
        phase = 0 if state == "pending" else 1
        if previous and tuple(map(int, previous.groups())) > (run_id, attempt, phase):
            print("Skipping older run or phase.")
            raise SystemExit(0)

    artifact_match = re.fullmatch(re.escape(run_url) + r"/artifacts/(\d+)", e["ARTIFACT_URL"])
    badge = ("running", "blue") if state == "pending" else (
        ("passed", "brightgreen") if state == "success" and artifact_match else ("failed", "red")
    )
    label, color = badge
    phase = 0 if state == "pending" else 1
    repo_url = f'{e["GITHUB_SERVER_URL"]}/{repo}'
    lines = [marker, f"<!-- run:{run_id}:{attempt}:{phase} -->",
             "## notify-light preview build", "",
             "| Build details | Value |",
             "| --- | --- |",
             f"| PR head | [`{head[:7]}`]({repo_url}/commit/{head}) |",
             f"| Built revision | [`{built[:7]}`]({repo_url}/commit/{built}) |",
             "| Target | Linux AMD64 (MUSL) |",
             f"| CI status | [![CI: {label}](https://img.shields.io/badge/CI-{label}-{color})]({run_url}) |",
             f"| Workflow | [View run]({run_url}) |",
             f"| Elapsed (to build result) | {elapsed(repo, run_id, attempt, state)} |",
             ""]
    if state == "pending":
        lines += ["> [!NOTE]", "> **Building.** Previous preview is superseded."]
    elif state == "success" and artifact_match:
        name, archive = e["ARTIFACT_NAME"], e["ARCHIVE_NAME"]
        if not re.fullmatch(r"notify-light-[a-zA-Z0-9._-]+-linux-amd64", name):
            raise ValueError("unexpected artifact name")
        if archive != name + ".tar.gz" or not e["BYTES"].isdigit():
            raise ValueError("unexpected archive metadata")
        lines += ["> [!TIP]", "> **Build and smoke checks passed.**", ">",
                  f'> **[Download preview]({e["ARTIFACT_URL"]})** • '
                  f'Archive size: {archive_size(e["BYTES"])} • '
                  f'Expires: {expiry(repo, artifact_match.group(1))}', ">",
                  "> GitHub sign-in required. Development build, not an official release.",
                  "", "---", "",
                  "<details>", "<summary>Download and verify via CLI</summary>", "",
                  "```sh",
                  f"gh run download {run_id} --repo {repo} --name {name}",
                  "sha256sum -c SHA256SUMS",
                  f"tar -xzf {archive}",
                  "./notify-light -v",
                  "./notify-light doctor",
                  "```", "", "</details>"]
    else:
        lines += ["> [!CAUTION]", "> **No preview available for this revision.**",
                  "> Build or artifact delivery did not complete successfully. Check the workflow logs."]

    # Recheck the current head immediately before writing.
    if not current():
        raise SystemExit(0)
    payload = {"body": "\n".join(lines)}
    if existing:
        api(f"repos/{repo}/issues/comments/{existing['id']}", "--method", "PATCH", payload=payload)
    else:
        api(f"repos/{repo}/issues/{pr}/comments", "--method", "POST", payload=payload)


if __name__ == "__main__":
    main()
