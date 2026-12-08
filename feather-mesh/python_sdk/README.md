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

## Batch table job

Replace the project, product, column names and output path with those for your
job. The SDK finds `feam` on `PATH` or uses `FEAM_EXECUTABLE` if set.

```python
from feam import Project
import polars as pl

project = Project.open("/work/client-project")
query = (
    project.scan_table("product://climate/observations", version="v3")
    .filter(pl.col("station_id") == "OTTAWA")
    .select("date", "temperature")
)
query.sink_parquet("/scratch/job-123/ottawa.parquet")
```

`scan_table` returns a native lazy `polars.LazyFrame` over an exact registered
Parquet list; it uses no glob. Laziness reduces unnecessary input reads but does
not bound output memory. Use a Parquet sink, streaming-capable operations, and
the scheduler allocation appropriate to the query. A peer link, permission, or
file can change after query construction, so `.collect()`/`sink_parquet()` can
still fail at execution time.

## Notebook raster discovery and windowed read

On a shared compute node, start STAC on a private Unix socket from the notebook.
The cell below needs the 0.2 CLI on `PATH` (or `FEAM_EXECUTABLE`), the installed
SDK, Rasterio and curl. Set `FEAM_PROJECT` to the consumer's absolute project
root in the notebook environment. To reproduce the example with disposable
data, run the pilot's fixture setup and use its `consumer` directory. The
notebook and service must see the same mounted files. [Pilot fixture setup](../../infra/hpc/PILOT.md#run-the-example-locally)

```python
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import time

import rasterio
from rasterio.windows import Window
from feam import Project


def find_data_asset(socket, server):
    url = ("http://localhost/search?collections=climate--moisture"
           "&bbox=-76,45,-75,46&limit=1")
    deadline = time.monotonic() + 10
    while url:
        result = subprocess.run([
            "curl", "--fail", "--silent", "--show-error", "--max-time", "30",
            "--noproxy", "*", "--unix-socket", str(socket), url,
        ], capture_output=True, text=True)
        if result.returncode == 7 and server.poll() is None and time.monotonic() < deadline:
            time.sleep(0.05)
            continue
        if result.returncode:
            raise RuntimeError(result.stderr.strip())
        page = json.loads(result.stdout)
        for item in page["features"]:
            for asset in item["assets"].values():
                if "data" in asset["roles"]:
                    return item, asset
        url = next((link["href"] for link in page["links"] if link["rel"] == "next"), None)
    raise LookupError("No active moisture data asset matched this footprint")


root = Path(os.environ["FEAM_PROJECT"])
feam = os.environ.get("FEAM_EXECUTABLE", "feam")
project = Project.open(root, executable=feam)
with TemporaryDirectory(prefix="feam-", dir="/tmp") as private_dir:
    socket = Path(private_dir) / "stac.sock"
    server = subprocess.Popen([feam, "--project", root, "stac", "serve", "--socket", socket])
    try:
        item, record = find_data_asset(socket, server)
    finally:
        server.terminate()
        server.wait()

asset = project.resolve_asset(record["feam:product"], version=record["feam:version"],
                              asset=record["feam:asset_id"], verify_integrity=True)
with rasterio.open(asset.path) as dataset:
    pixels = dataset.read(1, window=Window(0, 0, 2, 1))
print(item["id"], record["feam:version"], pixels.tolist())
```

The pilot returns version `v1` and pixels `[[7, 8]]`. The socket has mode
`0600` inside the notebook user's temporary directory (mode `0700`).
The search follows STAC pages until it finds a data-role asset. If the catalog
changes during pagination, rerun the cell to start a fresh search. The SDK resolves that exact asset using the
consumer's current grants and verifies its digest. Rasterio then reads the
window from the shared file. Record the item ID, manifest revision, version,
asset digest and job ID alongside scientific outputs. [Workflow receipts](#workflow-receipts)

On an exclusive node where every connecting process may see the catalog
metadata, `feam --project "$FEAM_PROJECT" stac serve --addr 127.0.0.1:8080`
also supports `pystac_client.Client.open("http://127.0.0.1:8080")`.
The TCP service accepts connections from any user on that node.

## Explicit staging

Direct reads are preferred for standard shared-filesystem jobs. Stage only when
a private snapshot or storage locality is genuinely required:

```bash
feam --project /work/client-project consume \
  product://climate/observations --version v3 --out /scratch/job-123/observations
```

The command copies exactly the registered inventory and commits its provenance
receipt with the output. It rejects source/output aliases and overlaps. Removing
a peer link stops new Feather Mesh resolutions but cannot revoke already-open
Rasterio handles or data already loaded into a process.
