#!/usr/bin/python3
"""Install a verified Actions artifact in the portal's local release store."""
import argparse
import hashlib
import json
import os
import re
import shutil
import stat
import sys
import tempfile
import uuid
import zipfile
from pathlib import Path, PurePosixPath

STORE = Path("/opt/feam/docs")
MAX_BYTES = 64 * 1024 * 1024
TYPES = {".html", ".js", ".json", ".png", ".pdf", ".css", ".map", ".xml", ".gz",
         ".svg", ".webp", ".gif", ".jpg", ".jpeg", ".woff", ".woff2"}
REQUIRED = {"index.html", "coverage.json", "search/search_index.json", "downloads/product-definition.pdf"}


def digest(source):
    return hashlib.file_digest(source, "sha256").hexdigest()


def write_manifest(site):
    hashes = {}
    for p in sorted(site.rglob("*")):
        if p.is_file() and p.name != "files.json":
            with p.open("rb") as f:
                hashes[p.relative_to(site).as_posix()] = digest(f)
    (site / "files.json").write_text(json.dumps(hashes, sort_keys=True))


def unpack(archive, target, sha):
    with zipfile.ZipFile(archive) as bundle:
        infos = [i for i in bundle.infolist() if not i.is_dir()]
        if len(infos) > 4096 or sum(i.file_size for i in infos) > MAX_BYTES:
            raise ValueError("Artifact exceeds documentation size limits")
        names = {i.filename for i in infos}
        if len(names) != len(infos) or not REQUIRED | {"files.json"} <= names:
            raise ValueError("Incomplete or ambiguous site inventory")
        for item in infos:
            name = PurePosixPath(item.filename)
            mode = stat.S_IFMT(item.external_attr >> 16)
            if (name.is_absolute() or ".." in name.parts or "\\" in item.filename
                    or str(name) != item.filename or name.suffix not in TYPES
                    or mode not in (0, stat.S_IFREG)):
                raise ValueError("Invalid archive entry")
        hashes = json.loads(bundle.read("files.json"))
        if set(hashes) != names - {"files.json"}:
            raise ValueError("File manifest disagrees with archive")
        if json.loads(bundle.read("coverage.json"))["commit"] != sha:
            raise ValueError("Artifact source revision disagrees with workflow")
        for item in infos:
            dest = target / item.filename
            dest.parent.mkdir(parents=True, exist_ok=True)
            with bundle.open(item) as src, dest.open("xb") as out:
                shutil.copyfileobj(src, out)
            if item.filename in hashes:
                with dest.open("rb") as src:
                    if digest(src) != hashes[item.filename]:
                        raise ValueError("File digest mismatch")


def activate(store, state):
    # One pointer commits the page tree, rollback target, hold and high-water mark together.
    states = store / "states"
    states.mkdir(exist_ok=True)
    record = states / uuid.uuid4().hex
    record.mkdir()
    (record / "state.json").write_text(json.dumps(state))
    (record / "site").symlink_to(Path("../../releases") / state["active"])
    link = store / ("next-" + uuid.uuid4().hex)
    link.symlink_to(record.relative_to(store))
    os.replace(link, store / "current")


def change(store, action, metadata=None, archive=None):
    import fcntl

    with (store / "lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            state = json.loads((store / "current/state.json").read_text())
        except FileNotFoundError:
            if (store / "current").is_symlink():
                raise ValueError("Incomplete active release")
            state = {}
        if action == "status":
            return state
        if action in ("rollback", "resume"):
            if not state:
                raise ValueError("No active release")
            if action == "rollback":
                if state["held"] or not state["previous"]:
                    raise ValueError("Rollback unavailable")
                state["previous"], state["active"] = state["active"], state["previous"]
            state["held"] = action == "rollback"
        else:
            sha, expected, run, attempt = metadata
            if not re.fullmatch("[a-f0-9]{40}", sha) or not re.fullmatch("[a-f0-9]{64}", expected) or min(run, attempt) < 1:
                raise ValueError("Invalid release metadata")
            if state.get("held") or [run, attempt] < state.get("order", []):
                raise ValueError("Publication is held or this run is stale")
            release = f"{run}-{attempt}-{sha}-{expected}"
            if [run, attempt] == state.get("order"):
                if release != state["active"]:
                    raise ValueError("Conflicting delivery for existing run")
                return state
            releases = store / "releases"
            releases.mkdir(exist_ok=True)
            with tempfile.TemporaryDirectory(dir=store) as tmp:
                temp = Path(tmp)
                package = temp / "bundle.zip"
                with package.open("wb") as out:
                    remaining = MAX_BYTES
                    while chunk := archive.read(1024 * 1024):
                        remaining -= len(chunk)
                        if remaining < 0:
                            raise ValueError("Archive exceeds transfer limit")
                        out.write(chunk)
                with package.open("rb") as src:
                    if digest(src) != expected:
                        raise ValueError("Artifact digest mismatch")
                site = temp / "site"
                unpack(package, site, sha)
                if not (releases / release).exists():
                    os.rename(site, releases / release)
            state = dict(active=release, previous=state.get("active"), order=[run, attempt], held=False)
        activate(store, state)
        return state


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    install = actions.add_parser("install")
    install.add_argument("sha")
    install.add_argument("digest")
    install.add_argument("run", type=int)
    install.add_argument("attempt", type=int)
    for action in ("rollback", "resume", "status"):
        actions.add_parser(action)
    args = parser.parse_args()
    os.umask(0o022)
    metadata = (args.sha, args.digest, args.run, args.attempt) if args.action == "install" else None
    print(json.dumps(change(STORE, args.action, metadata, sys.stdin.buffer)))
