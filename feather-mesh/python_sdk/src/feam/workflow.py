"""Record completed native reader calls against a portable Feather Mesh lock."""
from __future__ import annotations

import json
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from .project import Project


class WorkflowRun:
    def __init__(self, project: Project, lock: Path, run_id: str, revision: str, environment: str, verify_integrity: bool = True):
        self.project = project
        # Freeze the lock used by the process. A changed file cannot silently
        # become the lock credited to previously completed reads.
        self._lock_bytes = Path(lock).read_bytes()
        self.run_id = run_id
        self.revision = revision
        self.environment = environment
        self._verify_integrity = verify_integrity
        self._observed: dict[tuple[str, str], dict] = {}

    def _with_lock(self, arguments: list[str]) -> dict:
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "workflow.lock.json"
            path.write_bytes(self._lock_bytes)
            return self.project._call(["workflow", *arguments, "--lock", str(path)])

    def _select(self, reference: str, version: str, assets: list[str]) -> dict:
        args = ["resolve", "--reference", reference, "--version", version]
        if not self._verify_integrity:
            args.append("--metadata-only")
        for asset in assets:
            args.extend(["--asset", asset])
        return self._with_lock(args)

    def _completed(self, pin: dict) -> None:
        key = (pin["reference"], pin["version"])
        if key in self._observed:
            self._observed[key]["assets"].update(pin["assets"])
        else:
            self._observed[key] = pin

    def read_table(self, reference: str, *, version: str, query=None, assets=()):
        """Collect a Polars query and record its logical input only on success."""
        import polars as pl

        selection = self._select(reference, version, list(assets))
        paths = [asset["project_access_path"] for asset in selection["assets"]]
        frame = pl.scan_parquet(paths, glob=False, hive_partitioning=False)
        result = (query(frame) if query is not None else frame).collect()
        self._completed(selection["input"])
        return result

    def read_raster(self, reference: str, *, version: str, asset: str, band: int = 1, window=None):
        """Read one band or window and record the exact selected asset."""
        import rasterio

        selection = self._select(reference, version, [asset])
        with rasterio.open(selection["assets"][0]["project_access_path"]) as dataset:
            pixels = dataset.read(band, window=window)
        self._completed(selection["input"])
        return pixels

    def finish(self, *, output_file=None, output_release=None, store=None) -> dict:
        evidence = {
            "run_id": self.run_id,
            "workflow_revision": self.revision,
            "input_check": "full_hash" if self._verify_integrity else "sealed_descriptor",
            "environment": self.environment,
            "observed": list(self._observed.values()),
            "output_release": output_release,
        }
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "observations.json"
            path.write_text(json.dumps(evidence), encoding="utf-8")
            args = ["record", "--evidence", str(path)]
            if output_file is not None:
                args.extend(["--output-file", str(Path(output_file).resolve())])
            if store is not None:
                args.extend(["--store", str(Path(store).resolve())])
            return self._with_lock(args)["receipt"]
