import hashlib
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("recovery", Path(__file__).resolve().parents[1] / "recovery.py")
recovery = importlib.util.module_from_spec(spec)
spec.loader.exec_module(recovery)


class RecoveryTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        self.root = self.base / "live"
        self.root.mkdir()
        (self.root / "data").write_bytes(b"scientific result")
        self.grants = self.base / "grants"
        self.grants.write_text('{"generation":1,"grants":["reader","previous-reader"]}')
        self.asset = dict(id="data", path="data", size=17, sha256=recovery.sha(self.root / "data"))
        self.release = dict(version="v1", lifecycle="active", assets=[self.asset])
        self.manifest = dict(schema_version=2, revision=1, namespace="climate",
                             products=[dict(id="test", versions=[self.release])])
        self.save()

    def save(self):
        (self.root / "manifest.json").write_text(json.dumps(self.manifest))

    def test_current_checkpoint_restores_and_stale_grants_or_withdrawal_fail(self):
        first = self.base / "first"
        hash_one = recovery.checkpoint(self.root, self.grants, "mode", first)
        old = (self.root / "manifest.json").read_bytes()
        self.release.update(lifecycle="withdrawn", withdrawal_reason="superseded", withdrawn_at="2026-12-03")
        self.manifest["revision"] = 2
        self.save()
        self.grants.write_text('{"generation":2,"grants":["reader"]}')
        latest = self.base / "latest"
        digest = recovery.checkpoint(self.root, self.grants, "mode", latest, (first, hash_one))
        state = recovery.read_expected(latest, digest)["state"]
        out = self.base / "quarantine"
        recovery.restore(self.root, self.grants, state, out)
        recovery.verify(out / "serving", out / "grants", state)
        (out / "grants").write_text('{"generation":1,"grants":["reader","previous-reader"]}')
        with self.assertRaises(ValueError):
            recovery.verify(out / "serving", out / "grants", state)
        self.grants.write_bytes((out / "grants").read_bytes())
        with self.assertRaises(ValueError):
            recovery.checkpoint(self.root, self.grants, "mode", self.base / "stale-grants", (latest, digest))
        (self.root / "manifest.json").write_bytes(old)
        with self.assertRaises(ValueError):
            recovery.verify(self.root, self.grants, state)
        with self.assertRaises(ValueError):
            recovery.checkpoint(self.root, self.grants, "mode", self.base / "regressed", (latest, digest))
        with self.assertRaises(ValueError):
            recovery.read_expected(first, digest)
        self.assertEqual(hashlib.sha256(latest.read_bytes()).hexdigest(), digest)

    def test_unregistered_data_excluded_and_aliases_or_tampering_rejected(self):
        private = self.root / "draft"
        private.write_bytes(b"draft")
        state = recovery.capture(self.root, self.grants, "mode")
        self.assertNotIn("draft", state["files"])
        data = self.root / "data"
        data.chmod(0o600)
        state = recovery.capture(self.root, self.grants, "mode")
        data.chmod(0o644)
        with self.assertRaises(ValueError):
            recovery.verify(self.root, self.grants, state)
        data.write_bytes(b"replaced contents")
        with self.assertRaises(ValueError):
            recovery.capture(self.root, self.grants, "mode")
        data.unlink()
        data.symlink_to(private)
        with self.assertRaises(ValueError):
            recovery.capture(self.root, self.grants, "mode")

    @unittest.skipUnless(sys.platform == "linux", "requires the Linux POSIX ACL ABI")
    def test_linux_acl_restoration(self):
        import struct
        path = self.root / "data"
        # Linux POSIX ACL v2: owner, named test UID, owning group, mask and other.
        numeric_uid = 40001 if os.geteuid() != 40001 else 40002
        acl = struct.pack("<I", 2) + b"".join(struct.pack("<HHI", *entry) for entry in
              [(1, 6, 0xffffffff), (2, 4, numeric_uid), (4, 0, 0xffffffff),
               (16, 4, 0xffffffff), (32, 0, 0xffffffff)])
        os.setxattr(path, "system.posix_acl_access", acl)
        state = recovery.capture(self.root, self.grants, "linux-posix-acl")
        out = self.base / "restore"
        recovery.restore(self.root, self.grants, state, out)
        self.assertEqual(os.getxattr(out / "serving/data", "system.posix_acl_access"), acl)
