#!/usr/bin/env python3
"""Install a signed Feather Mesh SIF and atomically select the cluster default."""

import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile


def digest_hex(value):
    if not re.fullmatch(r"sha256:[0-9a-f]{64}", value):
        raise ValueError(f"invalid OCI digest: {value!r}")
    return value.split(":")[1]


def image_path(root, digest):
    return root / "images" / (digest_hex(digest) + ".sif")


def current_digest(root):
    link = root / "current.sif"
    if not link.is_symlink() and not link.exists():
        return None
    target = os.readlink(link)
    match = re.fullmatch(r"images/([0-9a-f]{64})\.sif", target)
    if not match or not (root / target).is_file():
        raise ValueError(f"invalid installed image link: {link}")
    return "sha256:" + match[1]


def import_image(args, candidate):
    # OCI manifest bytes bind the approved registry digest to the SIF file hash.
    raw = args.manifest.read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest_hex(args.digest):
        raise ValueError("offline OCI manifest digest mismatch")
    layers = json.loads(raw)["layers"]
    if not isinstance(layers, list) or len(layers) != 1:
        raise ValueError("expected one SIF layer in the OCI manifest")
    layer = layers[0]
    expected = digest_hex(layer["digest"])
    shutil.copyfile(args.image, candidate)
    with candidate.open("rb") as stream:
        actual = hashlib.file_digest(stream, "sha256").hexdigest()
    if actual != expected or candidate.stat().st_size != layer["size"]:
        raise ValueError("offline SIF does not match its OCI manifest")


def install(args):
    root = args.root.resolve()
    root.mkdir(parents=True, exist_ok=True)
    with (root / ".update.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        active = current_digest(root)
        if args.action == "update":
            auth = ["--registry-config", str(args.authfile)] if args.authfile else []
            digest = subprocess.check_output(
                ["oras", "resolve", *auth, f"{args.repository}:{args.channel}"], text=True
            ).strip()
        else:
            digest = args.digest
        destination = image_path(root, digest)
        held = root / "held" / digest_hex(digest)
        if args.action == "unhold":
            held.unlink(missing_ok=True)
            print(f"Allowed {digest}")
            return
        if args.action != "rollback" and held.exists():
            print(f"Held {digest}")
            return
        if active == digest:
            print(f"Already active: {destination}")
            return

        destination.parent.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(prefix=".stage-", dir=root) as directory:
            stage = Path(directory)
            installed = destination.is_file() and not destination.is_symlink()
            candidate = destination if installed else stage / "feam.sif"
            if args.action == "rollback":
                if not installed:
                    raise ValueError(f"rollback image has never been installed: {digest}")
            elif not installed:
                if args.action == "import":
                    import_image(args, candidate)
                else:
                    auth = ["--authfile", str(args.authfile)] if args.authfile else []
                    subprocess.run([
                        "apptainer", "pull", "--disable-cache", *auth, str(candidate),
                        f"oras://{args.repository}@{digest}",
                    ], check=True)

            subprocess.run(["apptainer", "verify", "--key", args.key, candidate], check=True)
            if args.action == "rollback":
                if active:
                    # Persist the hold first so a scheduled poll cannot undo rollback.
                    held.parent.mkdir(exist_ok=True)
                    (held.parent / digest_hex(active)).touch()
                held.unlink(missing_ok=True)
            else:
                canary_env = os.environ.copy()
                canary_env.pop("FEAM_HPC_AUTHFILE", None)
                subprocess.run([*args.canary, str(candidate)], check=True, env=canary_env)
                if not installed:
                    candidate.chmod(0o444)
                    candidate.rename(destination)

            next_link = stage / "next.sif"
            next_link.symlink_to(destination.relative_to(root))
            os.replace(next_link, root / "current.sif")
            print(f"Activated {digest} at {destination}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, type=Path, help="site-owned shared software directory")
    commands = parser.add_subparsers(dest="action", required=True)
    update = commands.add_parser("update", help="check the registry channel")
    update.add_argument("--repository", default="ghcr.io/strk-solutions/feather-mesh-hpc")
    update.add_argument("--channel", default="stable-amd64")
    update.add_argument("--authfile", type=Path, default=os.environ.get("FEAM_HPC_AUTHFILE"),
                        help="private Docker-format registry credentials (also FEAM_HPC_AUTHFILE)")
    offline = commands.add_parser("import", help="install a transferred SIF and raw OCI manifest")
    offline.add_argument("--image", required=True, type=Path)
    offline.add_argument("--manifest", required=True, type=Path)
    rollback = commands.add_parser("rollback", help="activate a previously accepted digest and hold the displaced one")
    unhold = commands.add_parser("unhold", help="allow a held digest to pass the canary again")
    for command in (offline, rollback, unhold):
        command.add_argument("digest", help="approved sha256:... OCI manifest digest")
    for command in (update, offline, rollback):
        command.add_argument("--key", required=True, type=Path, help="site-provisioned release public PEM")
    for command in (update, offline):
        command.add_argument("--canary", required=True, nargs=argparse.REMAINDER,
                             help="final option with the blocking command that receives the image path")
    args = parser.parse_args()
    if hasattr(args, "canary") and not args.canary:
        parser.error("--canary requires a command")
    try:
        install(args)
    except (OSError, ValueError, KeyError, TypeError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{parser.prog}: {error}\n")


if __name__ == "__main__":
    main()
