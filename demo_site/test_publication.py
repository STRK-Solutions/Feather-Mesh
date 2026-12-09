import hashlib
import io
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import zipfile

import build
import changes
import deploy
import publisher


class BuildTests(unittest.TestCase):
    def test_inventory_and_broken_fragment(self):
        manifest = json.loads(build.MANIFEST.read_text())
        del manifest["sections"]["Start here"]["README.md"]
        with self.assertRaisesRegex(ValueError, "README.md"):
            build.inventory(manifest)
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp)
            (p / "index.html").write_text('<a href="#missing">Section</a>')
            with self.assertRaisesRegex(ValueError, "broken rendered link"):
                build.crawl(p)

    def test_complete_push_ranges_and_dispatch(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(changes, "ROOT", Path(tmp)):
            def git(*args):
                return subprocess.check_output(["git", "-c", "user.name=Fixture", "-c", "user.email=test@example.invalid",
                                                *args], cwd=tmp).decode().strip()
            def commit(name):
                git("add", "-A")
                git("commit", "-qm", name)
                return git("rev-parse", "HEAD")
            git("init", "-q")
            guide = Path(tmp) / "guide.md"
            guide.write_text("# Guide")
            base = commit("base")
            guide.rename(Path(tmp) / "old.txt")
            commit("rename")
            code = Path(tmp) / "main.go"
            code.write_text("package main")
            head = commit("code")
            self.assertTrue(changes.should_build("push", base, head))
            self.assertFalse(changes.should_build("push", head + "^", head))
            self.assertTrue(changes.should_build("workflow_dispatch", "", head))
            self.assertTrue(changes.should_build("push", "absent", head))
            (Path(tmp) / "figure.png").write_bytes(b"image")
            image = commit("image")
            self.assertTrue(changes.should_build("pull_request", head, image))

    def test_closed_release_selection(self):
        run = dict(repository=dict(full_name=deploy.REPO), head_repository=dict(full_name=deploy.REPO),
                   path=deploy.WORKFLOW, head_branch="main", conclusion="success", event="push", head_sha="a"*40)
        artifact = dict(name="feather-mesh-doc-site", expired=False, digest="sha256:"+"b"*64)
        self.assertEqual(deploy.select(run, [artifact]), artifact)
        for field, value in (("conclusion", "failure"), ("head_branch", "feature"), ("event", "pull_request")):
            with self.assertRaises(ValueError):
                deploy.select({**run, field:value}, [artifact])
        with self.assertRaises(ValueError):
            deploy.select(run, [{**artifact,"expired":True}])


class PublicationTests(unittest.TestCase):
    def test_activation_interruption_order_rollback_resume(self):
        sha = "e"*40
        contents = {name: b"payload" for name in publisher.REQUIRED}
        contents["coverage.json"] = json.dumps({"commit":sha}).encode()
        contents["files.json"] = json.dumps({n:hashlib.sha256(b).hexdigest() for n,b in contents.items()}).encode()
        data = io.BytesIO()
        with zipfile.ZipFile(data, "w") as z:
            for name, body in contents.items():
                z.writestr(name,body)
        blob = data.getvalue()
        digest = hashlib.sha256(blob).hexdigest()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            def install(run, payload=blob):
                return publisher.change(root, "install", (sha,digest,run,1), io.BytesIO(payload))
            first = install(1)
            self.assertEqual(install(1),first)
            with self.assertRaises(ValueError):
                install(2,blob[:20])
            self.assertEqual(publisher.change(root,"status"),first)
            second = install(2)
            with self.assertRaises(ValueError):
                install(1)
            self.assertEqual(publisher.change(root,"rollback")["active"],first["active"])
            with self.assertRaises(ValueError):
                install(3)
            publisher.change(root,"resume")
            with self.assertRaises(ValueError):
                install(2)
            self.assertNotEqual(install(3)["active"],second["active"])
            self.assertEqual((root/"current/site/index.html").read_bytes(),b"payload")
