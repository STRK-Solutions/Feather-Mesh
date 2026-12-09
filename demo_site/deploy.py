"""Manually publish one successful main-branch documentation build over pinned SSH."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

REPO = "STRK-Solutions/Feather-Mesh"
WORKFLOW = ".github/workflows/docs-site.yml"
HELPER = "/usr/local/libexec/feam-docs-publisher"


def api(path):
    return json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/{path}"]))


def select(run, artifacts):
    if (run["repository"]["full_name"] != REPO or run["head_repository"]["full_name"] != REPO
            or run["path"] != WORKFLOW or run["head_branch"] != "main" or run["conclusion"] != "success"
            or run["event"] not in ("push", "workflow_dispatch")
            or not re.fullmatch("[0-9a-f]{40}", run["head_sha"])):
        raise ValueError("Select a successful main push or manual Documentation site run")
    matches = [a for a in artifacts if a["name"] == "feather-mesh-doc-site" and not a["expired"]]
    if len(matches) != 1 or not re.fullmatch(r"sha256:[a-f0-9]{64}", matches[0].get("digest") or ""):
        raise ValueError("Expected one unexpired site artifact with a SHA-256 digest")
    return matches[0]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--ssh-target", type=Path, required=True, help="private JSON with host, user, identity_file")
    p.add_argument("--known-hosts", type=Path, help="use an explicit pinned host file")
    commands = p.add_subparsers(dest="action", required=True)
    commands.add_parser("install").add_argument("run_id", type=int)
    for action in ("status", "rollback", "resume"):
        commands.add_parser(action)
    a = p.parse_args()
    t = json.loads(a.ssh_target.read_text())
    if not re.fullmatch(r"[a-zA-Z0-9][\w.:-]*", t["host"]) or not re.fullmatch(r"[a-z_][\w-]*", t["user"]):
        raise ValueError("Invalid deployment target")
    ssh = ["ssh", "-o", "StrictHostKeyChecking=yes", "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
           "-o", "ConnectTimeout=10", "-i", str(Path(t["identity_file"]).expanduser())]
    if a.known_hosts:
        ssh.extend(["-o", f"UserKnownHostsFile={a.known_hosts}"])
    # The deployment account's existing noninteractive sudo rule targets root.
    # Drop to the release-store owner before opening the artifact on Ubuntu.
    ssh.extend([t["user"] + "@" + t["host"], "sudo", "-n", "/usr/sbin/runuser",
                "-u", "feam-docs", "--", HELPER, a.action])
    if a.action != "install":
        subprocess.run(ssh, check=True)
        return
    run = api(f"actions/runs/{a.run_id}")
    artifact = select(run, api(f"actions/runs/{a.run_id}/artifacts")["artifacts"])
    expected = artifact["digest"].removeprefix("sha256:")
    with tempfile.TemporaryFile() as archive:
        subprocess.run(["gh", "api", f"repos/{REPO}/actions/artifacts/{int(artifact['id'])}/zip"],
                       stdout=archive, check=True)
        archive.seek(0)
        if hashlib.file_digest(archive, "sha256").hexdigest() != expected:
            raise ValueError("Downloaded artifact differs from GitHub's recorded digest")
        archive.seek(0)
        subprocess.run(ssh + [run["head_sha"], expected, str(int(run["run_number"])), str(int(run["run_attempt"]))],
                       stdin=archive, check=True, timeout=180)


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as exc:
        raise SystemExit(f"Documentation deployment command failed (exit {exc.returncode}). Check the preceding diagnostic.") from None
