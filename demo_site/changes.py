"""Classify a complete Git diff before building documentation."""
import argparse
import json
import os
from pathlib import Path
import subprocess

from build import DOCUMENTS, MEDIA, MANIFEST, ROOT


def relevant(path, downloads):
    return (path.startswith("demo_site/") or path == ".github/workflows/docs-site.yml"
            or path in downloads or Path(path).suffix.lower() in DOCUMENTS | MEDIA)


def should_build(event, base, head):
    if event == "workflow_dispatch":
        return True
    diff = subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z",
                           base + ("..." if event == "pull_request" else "..") + head, "--"],
                          cwd=ROOT, capture_output=True)
    if diff.returncode:
        return True
    downloads = json.loads(MANIFEST.read_text())["downloads"]
    return any(relevant(os.fsdecode(p), downloads) for p in diff.stdout.split(b"\0") if p)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    for name in ("event", "base", "head"):
        p.add_argument(name)
    a = p.parse_args()
    print(str(should_build(a.event, a.base, a.head)).lower())
