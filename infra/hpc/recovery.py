"""Checkpoint and verify a provider's registered inventory and current site grants."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import sys

ACL = ("system.posix_acl_access", "system.posix_acl_default")


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def permissions(path, model):
    info = path.lstat()
    if not (stat.S_ISREG(info.st_mode) or stat.S_ISDIR(info.st_mode)):
        raise ValueError("checkpoint requires regular files and real directories")
    result = dict(uid=info.st_uid, gid=info.st_gid, mode=stat.S_IMODE(info.st_mode))
    if model == "linux-posix-acl":
        if sys.platform != "linux":
            raise ValueError("Linux POSIX ACL evidence requires a Linux filesystem")
        names = os.listxattr(path, follow_symlinks=False)
        result["acl"] = {key: os.getxattr(path, key, follow_symlinks=False).hex()
                         for key in ACL if key in names}
    return result


def capture(root, grants, model):
    # Take this inventory against a site snapshot or a quiescent provider.
    manifest_file = root / "manifest.json"
    permissions(root, model)
    permissions(manifest_file, model)
    raw = manifest_file.read_bytes()
    manifest = json.loads(raw)
    if manifest["schema_version"] not in (1, 2):
        raise ValueError("unsupported manifest schema")
    entries = {Path("manifest.json"): hashlib.sha256(raw).hexdigest()}
    directories = {Path(".")}
    if (root / ".feam-releases").exists():
        directories.add(Path(".feam-releases"))
    withdrawn = {}
    for product in manifest["products"]:
        for release in product["versions"]:
            seal = release.get("sealed")
            if seal and (root / ".feam-releases" / (".build-" + seal["digest"]) / "activate").exists():
                raise ValueError("reconcile the pending promotion before checkpointing")
            if release["lifecycle"] == "withdrawn":
                key = product["id"] + "@" + release["version"]
                withdrawn[key] = [release.get("withdrawn_at"), release.get("withdrawal_reason")]
            for asset in release["assets"]:
                relative = Path(asset["path"])
                if relative.is_absolute() or ".." in relative.parts or relative == Path("."):
                    raise ValueError("invalid registered asset path")
                for parent in reversed(relative.parents):
                    permissions(root / parent, model)
                    directories.add(parent)
                path = root / relative
                permissions(path, model)
                if not path.is_file() or path.stat().st_size != asset["size"]:
                    raise ValueError("snapshot differs from its registered inventory")
                digest = sha(path)
                if asset.get("sha256", digest) != digest:
                    raise ValueError("registered byte digest differs from snapshot")
                entries[relative] = digest
    files = {str(p): dict(permissions(root / p, model), sha256=h) for p, h in entries.items()}
    dirs = {str(p): permissions(root / p, model) for p in directories}
    if manifest_file.read_bytes() != raw:
        raise ValueError("manifest changed during checkpoint")
    grant_bytes = grants.read_bytes()
    grant_export = json.loads(grant_bytes)
    generation = grant_export["generation"]
    if type(generation) is not int or generation < 0 or "grants" not in grant_export:
        raise ValueError("grant export requires a nonnegative integer generation and grants")
    return dict(schema=1, access_model=model, namespace=manifest["namespace"],
                revision=manifest["revision"], grant_generation=generation,
                grants_sha256=hashlib.sha256(grant_bytes).hexdigest(),
                withdrawn=withdrawn, files=files, directories=dirs)


def read_expected(path, digest):
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError("checkpoint differs from the independently retained digest")
    return json.loads(raw)


def checkpoint(root, grants, model, out, previous=None):
    state = capture(root, grants, model)
    prior_hash = None
    if previous:
        path, prior_hash = previous
        prior = read_expected(Path(path), prior_hash)["state"]
        if (state["namespace"] != prior["namespace"] or state["revision"] < prior["revision"]
            or state["grant_generation"] < prior["grant_generation"]
            or (state["grant_generation"] == prior["grant_generation"]
                and state["grants_sha256"] != prior["grants_sha256"])
            or (state["revision"] == prior["revision"]
                and state["files"]["manifest.json"]["sha256"] != prior["files"]["manifest.json"]["sha256"])
            or any(state["withdrawn"].get(k) != v for k, v in prior["withdrawn"].items())):
            raise ValueError("provider or grant history regressed from the previous checkpoint")
    raw = json.dumps(dict(state=state, previous_sha256=prior_hash),
                     sort_keys=True, separators=(",", ":")).encode()
    with os.fdopen(os.open(out, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as stream:
        stream.write(raw)
        stream.flush()
        os.fsync(stream.fileno())
    sync_dir(out.parent)
    return hashlib.sha256(raw).hexdigest()


def sync_dir(path):
    handle = os.open(path, os.O_RDONLY)
    try:
        os.fsync(handle)
    finally:
        os.close(handle)


def verify(root, grants, state):
    if capture(root, grants, state["access_model"]) != state:
        raise ValueError("restore disagrees with the current checkpoint, grants, ownership or bytes")


def apply_permissions(path, record):
    info = path.stat()
    if (info.st_uid, info.st_gid) != (record["uid"], record["gid"]):
        os.chown(path, record["uid"], record["gid"])
    path.chmod(record["mode"])
    if "acl" in record:
        existing = os.listxattr(path)
        for key in ACL:
            if key in record["acl"]:
                os.setxattr(path, key, bytes.fromhex(record["acl"][key]))
            elif key in existing:
                os.removexattr(path, key)


def restore(source, grants, state, out):
    verify(source, grants, state)
    if (out.parent.stat().st_mode & 0o077 or out.parent.stat().st_uid != os.geteuid()
            or out.resolve().is_relative_to(source.resolve())):
        raise ValueError("use a separate, operator-owned 0700 quarantine parent")
    # An existing path cannot be overwritten or selected for cleanup.
    out.mkdir(mode=0o700)
    # A failed restore stays in quarantine. Retry in a fresh directory.
    root = out / "serving"
    dirs = sorted(state["directories"], key=lambda p: len(Path(p).parts))
    for name in dirs:
        (root / name).mkdir(mode=0o700)
    for name, record in state["files"].items():
        target = root / name
        shutil.copyfile(source / name, target)
        apply_permissions(target, record)
        with target.open("rb") as stream:
            os.fsync(stream.fileno())
    grants_copy = out / "grants"
    with grants.open("rb") as source_stream, grants_copy.open("xb") as dest:
        shutil.copyfileobj(source_stream, dest)
        dest.flush()
        os.fsync(dest.fileno())
    for name in reversed(dirs):
        apply_permissions(root / name, state["directories"][name])
        sync_dir(root / name)
    verify(root, grants_copy, state)
    sync_dir(out)
    sync_dir(out.parent)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    for name in ("checkpoint", "verify", "restore"):
        action = actions.add_parser(name)
        action.add_argument("--serving", type=Path, required=True)
        action.add_argument("--grants", type=Path, required=True, help="canonical site grant export")
        if name in ("restore", "checkpoint"):
            action.add_argument("--out", type=Path, required=True)
        if name == "checkpoint":
            action.add_argument("--access-model", choices=["mode", "linux-posix-acl"], required=True)
            action.add_argument("--previous", nargs=2, metavar=("WITNESS", "TRUSTED_SHA256"))
        else:
            action.add_argument("--witness", type=Path, required=True)
            action.add_argument("--expected-sha256", required=True)
    args = parser.parse_args()
    if args.action == "checkpoint":
        print(checkpoint(args.serving, args.grants, args.access_model, args.out, args.previous))
    else:
        state = read_expected(args.witness, args.expected_sha256)["state"]
        if args.action == "restore":
            restore(args.serving, args.grants, state, args.out)
        else:
            verify(args.serving, args.grants, state)
        print(json.dumps({"verified_revision": state["revision"]}))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError) as error:
        raise SystemExit(str(error)) from error
