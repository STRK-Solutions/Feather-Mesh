# Peer data-access examples

All data access is anchored to an explicit project root and a pinned version.
The examples assume a shared filesystem peer link has been configured
administratively in `.feam/project.toml`.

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
notebook and service must see the same mounted files. [Pilot fixture setup](../infra/hpc/PILOT.md#run-the-example-locally)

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

root = Path(os.environ["FEAM_PROJECT"])
feam = os.environ.get("FEAM_EXECUTABLE", "feam")
project = Project.open(root, executable=feam)
with TemporaryDirectory(prefix="feam-", dir="/tmp") as private_dir:
    socket = Path(private_dir) / "stac.sock"
    server = subprocess.Popen([feam, "--project", root, "stac", "serve", "--socket", socket])
    try:
        deadline = time.monotonic() + 10
        while not socket.is_socket():
            if server.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError("STAC did not start on the private socket")
            time.sleep(0.05)
        response = subprocess.check_output([
            "curl", "--fail", "--silent", "--show-error", "--max-time", "30",
            "--noproxy", "*", "--unix-socket", str(socket), "--get",
            "http://localhost/search", "--data-urlencode", "collections=climate--moisture",
            "--data-urlencode", "bbox=-76,45,-75,46", "--data-urlencode", "limit=1",
        ])
    finally:
        server.terminate()
        server.wait()

items = json.loads(response)["features"]
if not items:
    raise LookupError("No active moisture raster matched this footprint")
item = items[0]
record = next(a for a in item["assets"].values() if "data" in a["roles"])
asset = project.resolve_asset(record["feam:product"], version=record["feam:version"],
                              asset=record["feam:asset_id"], verify_integrity=True)
with rasterio.open(asset.path) as dataset:
    pixels = dataset.read(1, window=Window(0, 0, 2, 1))
print(item["id"], record["feam:version"], pixels.tolist())
```

The pilot returns version `v1` and pixels `[[7, 8]]`. The socket has mode
`0600` inside the notebook user's temporary directory (mode `0700`).
STAC supplies the identity. The SDK resolves that exact asset using the
consumer's current grants and verifies its digest. Rasterio then reads the
window from the shared file. Record the item ID, manifest revision, version,
asset digest and job ID alongside scientific outputs. [Workflow receipts](../feather-mesh/python_sdk/README.md#workflow-receipts)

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
