"""Exercise correction, rerun, impact and withdrawal on disposable synthetic projects."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import pyarrow as pa
import pyarrow.parquet as pq
from feam import Project
from feam.exceptions import WithdrawnVersionError

from analysis import execute
from fixture import cli, create, promote


def recovery(root, serving, grants, operation, *args, check=True):
    command = [sys.executable, str(Path(__file__).resolve().parents[1] / "recovery.py"),
               operation, "--serving", str(serving), "--grants", str(grants), *map(str, args)]
    return subprocess.run(command, cwd=root, capture_output=True, text=True, check=check)


def witness(root, serving, grants, name, *previous):
    path = root / name
    model = "linux-posix-acl" if sys.platform == "linux" else "mode"
    digest = recovery(root, serving, grants, "checkpoint", "--access-model", model,
                      "--out", path, *previous).stdout.strip()
    return ("--witness", path, "--expected-sha256", digest)


def qualify(root):
    config = create(root)
    provider = root / "provider"
    project = Project.open(config["project"])
    original = execute(config, root / "first.json", root / "first-receipt.json")
    table = json.loads((provider / "stations.json").read_text())
    draft = provider / "draft.json"
    unrelated = dict(table, product_id="unrelated")
    draft.write_text(json.dumps(unrelated))
    promote(provider, draft, "another-publication")

    config["run_id"] = "replay"
    config["verify_integrity"] = False
    assert execute(config, root / "replay.json", root / "replay-receipt.json") == original
    first = json.loads((root / "first-receipt.json").read_text())
    replay = json.loads((root / "replay-receipt.json").read_text())
    assert first["run"]["input_check"] == "full_hash"
    assert replay["run"]["input_check"] == "sealed_descriptor"
    assert first["run"]["observed"] == replay["run"]["observed"]
    assert first["lock_digest"] == replay["lock_digest"]
    assert first["output_file_sha256"] == replay["output_file_sha256"]

    pq.write_table(pa.table({"station": [1, 2], "temperature": [11, 112]}),
                   provider / "serving/part-0.parquet")
    table["version"] = "v2"
    table["quality_evidence"] = {"known_rows": "synthetic-pilot:corrected-sum-139"}
    draft.write_text(json.dumps(table))
    review = cli(provider, "release", "review", "--metadata", draft, "--from", "v1")
    candidate = promote(provider, draft, "stations-correction")
    assert review["candidate_digest"] == candidate["digest"]
    assert any(change["field"] == "asset/part-0" for change in review["changes"])
    assert cli(provider, "release", "reconcile", "--request-id", "stations-correction")["release"]["digest"] == candidate["digest"]

    reference = config["table"]["reference"]
    inputs = json.loads((root / "inputs.json").read_text())
    inputs[0]["version"] = "v2"
    specs = root / "corrected-inputs.json"
    specs.write_text(json.dumps(inputs))
    corrected_lock = root / "corrected.lock.json"
    cli(config["project"], "workflow", "lock", "--inputs", specs, "--out", corrected_lock)
    config.update(run_id="corrected", lock=str(corrected_lock))
    config["table"]["version"] = "v2"
    config["expected"]["table"]["sum"] = 139
    corrected = execute(config, root / "corrected.json", root / "corrected-receipt.json")

    serving = provider / "serving"
    grants = root / "site-grants.json"
    grants.write_text(json.dumps({"generation": 1, "grants": ["independent", "retiring-team"]}))
    prior = witness(root, serving, grants, "before.checkpoint")
    prior_restore = root / "previous-backup"
    recovery(root, serving, grants, "restore", *prior, "--out", prior_restore)
    cli(provider, "withdraw", reference, "--version", "v1", "--reason", "corrected synthetic input")
    assert project.affected_runs(reference, version="v1") == ["fixture-v1", "replay"]
    assert project.affected_runs(reference, version="v2") == ["corrected"]
    grants.write_text(json.dumps({"generation": 2, "grants": ["independent"]}))
    current = witness(root, serving, grants, "current.checkpoint", "--previous", prior[1], prior[3])
    stale = recovery(root, prior_restore / "serving", prior_restore / "grants", "verify", *current, check=False)
    assert stale.returncode != 0 and "disagrees" in stale.stderr
    restored = root / "restored"
    recovery(root, serving, grants, "restore", *current, "--out", restored)
    recovery(root, restored / "serving", grants, "verify", *current)
    route = Path(config["project"]) / "climate"
    route.unlink()
    route.symlink_to(restored / "serving", target_is_directory=True)
    recovered = project.resolve(reference, version="v2", verify_integrity=True)
    assert recovered.metadata["sealed"]["digest"] == candidate["digest"]
    try:
        project.resolve(reference, version="v1", verify_integrity=True)
    except WithdrawnVersionError:
        pass
    else:
        raise AssertionError("withdrawn release still resolves")
    return dict(original=original, replay=original, corrected=corrected,
                affected_original=["fixture-v1", "replay"], withdrawal_enforced=True, stale_restore_refused=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        print(json.dumps(qualify(Path(temp).resolve()), sort_keys=True))
