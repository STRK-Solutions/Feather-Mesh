# Feather Mesh Python SDK

The SDK is a small supported adapter over the installed `feam` executable. It
does not discover peers or scan directories itself: Rust validates the project,
peer route, manifest revision, lifecycle, and exact inventory before Python
receives paths.

## Install and verify the SDK

From the repository root, use Python 3.11 or newer and Cargo. The `test` extra
installs the native readers, STAC client, schema validator and pytest. These
commands build the matching CLI, install the package in a fresh environment
and run the protocol and end-to-end tests.

```bash
cd feather-mesh
cargo build --locked -p mesh_cli
venv=$(mktemp -d)
python3 -m venv "$venv"
"$venv/bin/python" -m pip install './python_sdk[test]'
FEAM_E2E=1 FEAM_EXECUTABLE="$PWD/target/debug/mesh_cli" \
  "$venv/bin/python" -m pytest -q -rs python_sdk/tests
```

For v0.2.0, expect **7 passed**. The end-to-end module requires
`FEAM_E2E=1` and permission to open IPv4 loopback and private Unix sockets on the test host. It covers a
native lazy Polars query, STAC search and pagination, and a known Rasterio
window. Omitting the flag skips that module. For application use, install
`'./python_sdk[table,raster]'` from the Rust workspace. The signed HPC image
already contains the SDK and readers. [HPC image quickstart](../../docs/releases/v0.2.0.md)

`FEAM_EXECUTABLE` can also point to an installed `feam`. Callers may pass
`executable=` to `Project.open`. The Cargo artifact is named `mesh_cli`.

## Read a table

Create the pilot fixture and set `FEAM_PROJECT` to its `consumer` directory.
Use `feam` on `PATH` or set `FEAM_EXECUTABLE` in the notebook or job
environment. [Pilot fixture setup](../../infra/hpc/PILOT.md#run-the-example-locally)

```python
import os

import polars as pl
from feam import Project

project = Project.open(os.environ["FEAM_PROJECT"])
query = project.scan_table("product://climate/stations", version="v1")
result = (
    query.filter(pl.col("station") > 1)
    .select(pl.len().alias("rows"), pl.col("temperature").sum().alias("sum"))
    .collect()
)
print(result.to_dicts())  # [{'rows': 3, 'sum': 39}]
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
