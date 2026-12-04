# Feather Mesh Python SDK

The SDK is a small supported adapter over the installed `feam` executable. It
does not discover peers or scan directories itself: Rust validates the project,
peer route, manifest revision, lifecycle, and exact inventory before Python
receives paths.

Install from a clean environment, outside this source directory:

```bash
python3 -m venv /tmp/feam-sdk-venv
/tmp/feam-sdk-venv/bin/python -m pip install ./python_sdk[table,raster,test]
FEAM_EXECUTABLE="$(pwd)/target/debug/mesh_cli" \
  /tmp/feam-sdk-venv/bin/python -m pytest python_sdk/tests
```

`FEAM_EXECUTABLE` may instead point to an installed `feam`; callers can also
pass `executable=` to `Project.open`. The Cargo artifact remains `mesh_cli`.

```python
from feam import Project

project = Project.open("/work/client-project")
table = project.resolve_table("product://climate/observations", version="v3")
query = project.scan_table("product://climate/observations", version="v3")
result = query.filter(...).select(...).collect()
```

`query` is a native `polars.LazyFrame` built with `glob=False` from the pinned
registered paths. It is intentionally lazy: a removed peer link, changed bytes,
or permission change after construction can surface during `collect()`. Raster
callers use `resolve_asset(...)` and pass its local path to Rasterio.

The protocol is `feam.peer.v1`. Success is one stdout JSON object; failure is a
structured stderr object. The SDK rejects missing executables, malformed output,
and incompatible protocols, and maps Rust error kinds to typed exceptions.


## Workflow receipts

`Project.resolve(..., verify_integrity=True)` and `resolve_asset(..., verify_integrity=True)` require observed per-asset verification from the installed CLI. Use the 0.2 CLI/SDK pair for sealed releases. A normal `scan_table` stays lazy. The workflow reader records a selection after Polars collects it or Rasterio reads the requested window.

```python
from feam import Project
from rasterio.windows import Window

project = Project.open(consumer_root)
run = project.workflow_run(lock_path, run_id=run_id, revision=git_revision, environment=image_digest)
frame = run.read_table(table_reference, version=table_version,
                       query=lambda lazy: lazy.select("station", "temperature"))
pixels = run.read_raster(raster_reference, version=raster_version, asset=asset_id,
                         window=Window(0, 0, 2, 1))
# Write the scientific output, then bind its digest to the completed reads.
receipt = run.finish(output_file=result_path)
affected = project.affected_runs(table_reference, version=table_version)
```

The lockfile contains release identities and digests. Runtime paths come from the executing project's current grants. The included example compares known results before writing a receipt. [Snakemake pilot](../../infra/hpc/PILOT.md)
