"""Exercise the installed-file and subprocess contracts on a real filesystem."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


UPDATER = Path(__file__).resolve().parents[1] / "update.py"
D1 = "sha256:" + "a" * 64
D2 = "sha256:" + "b" * 64


class UpdateTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.work = Path(temporary.name).resolve()
        self.root = self.work / "shared software"
        self.current = self.root / "current.sif"
        self.log = self.work / "calls"
        self.log.touch()
        self.env = dict(os.environ, PATH=f"{self.work}:{os.environ['PATH']}", CALLS=str(self.log),
                        DIGEST=D1, PAYLOAD="first signed image")
        self.env.pop("FEAM_HPC_AUTHFILE", None)
        self.command("oras", 'echo "$@" >> "$CALLS"; echo "$DIGEST"')
        self.command("apptainer", '''
            echo "$@" >> "$CALLS"
            case "$1" in
                pull)
                    shift 2
                    if [ "$1" = --authfile ]; then shift 2; fi
                    printf '%s' "$PAYLOAD" > "$1"
                    test -z "${FAIL_PULL:-}" ;;
                verify)
                    test "$2" = --key && test -s "$4" && test -z "${FAIL_VERIFY:-}" ;;
                *) exit 77 ;;
            esac''')
        self.command("probe", '''
            echo "probe $*" >> "$CALLS"
            test "$1" = "site fixture" && test -s "$2" && test -z "${FEAM_HPC_AUTHFILE:-}" &&
                test -z "${FAIL_CANARY:-}"''')

    def command(self, name, body):
        exe = self.work / name
        exe.write_text("#!/bin/sh\n" + body + "\n")
        exe.chmod(0o755)

    def argv(self, *arguments):
        return [sys.executable, str(UPDATER), "--root", str(self.root), *map(str, arguments)]

    def invoke(self, *arguments, success=True):
        result = subprocess.run(self.argv(*arguments), env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode == 0, success, result.stdout + result.stderr)
        return result

    def update_args(self):
        return ["update", "--key", "site.pem", "--canary", "probe", "site fixture"]

    def test_polling_pins_digest_and_submitted_jobs_keep_old_bytes(self):
        self.env["FEAM_HPC_AUTHFILE"] = str(self.work / "private credentials")
        self.invoke(*self.update_args())
        pin = self.current.resolve(strict=True)
        self.invoke(*self.update_args())
        self.assertEqual(self.log.read_text().count("probe "), 1)
        self.assertIn("oras://ghcr.io/strk-solutions/feather-mesh-hpc@" + D1, self.log.read_text())
        self.assertIn("resolve --registry-config " + self.env["FEAM_HPC_AUTHFILE"], self.log.read_text())
        self.assertIn("pull --disable-cache --authfile " + self.env["FEAM_HPC_AUTHFILE"], self.log.read_text())
        self.env.update(DIGEST=D2, PAYLOAD="second signed image")
        self.invoke(*self.update_args())
        self.assertEqual(pin.read_text(), "first signed image")
        self.assertEqual(self.current.read_text(), "second signed image")
        self.assertEqual(pin.stat().st_mode & 0o777, 0o444)

    def test_failed_pull_signature_or_canary_never_activates_candidate(self):
        self.invoke(*self.update_args())
        pin = self.current.resolve()
        self.env.update(DIGEST=D2, PAYLOAD="candidate")
        for flag in ("FAIL_PULL", "FAIL_VERIFY", "FAIL_CANARY"):
            with self.subTest(flag=flag):
                self.env[flag] = "1"
                self.invoke(*self.update_args(), success=False)
                del self.env[flag]
                self.assertEqual(self.current.resolve(), pin)
                self.assertEqual(list((self.root / "images").iterdir()), [pin])
                self.assertFalse(any(self.root.glob(".stage-*")))
        self.invoke(*self.update_args())
        self.assertEqual(self.current.read_text(), "candidate")

    def test_rollback_persists_hold_until_explicit_retry(self):
        self.invoke(*self.update_args())
        self.invoke("rollback", D2, "--key", "site.pem", success=False)
        self.env.update(DIGEST=D2, PAYLOAD="next")
        self.invoke(*self.update_args())
        self.invoke("rollback", D1, "--key", "site.pem")
        self.assertIn("Held", self.invoke(*self.update_args()).stdout)
        self.assertEqual(self.current.read_text(), "first signed image")
        self.invoke("unhold", D2)
        self.invoke(*self.update_args())
        self.assertEqual(self.current.read_text(), "next")
        self.assertEqual(self.log.read_text().count("probe "), 3)

    def test_offline_import_checks_both_digests(self):
        image = self.work / "transfer.sif"
        image.write_bytes(b"transferred")
        manifest = self.work / "manifest.json"
        layer = {"digest": "sha256:" + hashlib.sha256(image.read_bytes()).hexdigest(), "size": 11}
        manifest.write_text(json.dumps({"layers": [layer]}))
        digest = "sha256:" + hashlib.sha256(manifest.read_bytes()).hexdigest()
        args = ["--image", image, "--manifest", manifest, "--key", "site.pem",
                "--canary", "probe", "site fixture"]
        self.invoke("import", D1, *args, success=False)
        image.write_bytes(b"substituted")
        self.invoke("import", digest, *args, success=False)
        self.assertFalse(self.current.exists())
        self.assertEqual(self.log.read_text(), "")
        image.write_bytes(b"transferred")
        self.invoke("import", digest, *args)
        self.assertEqual(self.current.read_bytes(), image.read_bytes())
        self.assertNotIn("resolve", self.log.read_text())

    def test_concurrent_polls_run_one_canary(self):
        procs = [subprocess.Popen(self.argv(*self.update_args()), env=self.env,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE) for _ in range(3)]
        for proc in procs:
            _, err = proc.communicate(timeout=15)
            self.assertEqual(proc.returncode, 0, err)
        self.assertEqual(self.log.read_text().count("probe "), 1)

    def test_invalid_channel_result_and_empty_canary_fail_closed(self):
        self.env["DIGEST"] = "../untrusted"
        self.invoke(*self.update_args(), success=False)
        self.invoke("update", "--key", "site.pem", "--canary", success=False)
        self.assertFalse(self.current.exists())
        self.assertNotIn("pull", self.log.read_text())
