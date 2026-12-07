"""Create a disposable two-project release pilot; no facility data is fetched."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

import numpy as np
import pyarrow as pa
import pyarrow.parquet as pq
import rasterio
from rasterio.transform import from_bounds

from analysis import execute


def cli(project, *args):
    binary = os.environ.get("FEAM_EXECUTABLE", "feam")
    process = subprocess.run([binary, "--project", str(project), "--format", "json", *map(str, args)],
                             check=True, text=True, stdout=subprocess.PIPE)
    return json.loads(process.stdout)


def promote(provider, path, request_id):
    candidate = cli(provider, "release", "prepare", "--metadata", path)
    cli(provider, "release", "promote", "--metadata", path, "--digest", candidate["digest"],
        "--request-id", request_id, "--expected-revision", candidate["parent_revision"])
    return candidate


def create(root):
    if root.exists() and any(root.iterdir()):
        raise ValueError("fixture directory must be empty")
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    provider, client = root / "provider", root / "consumer"
    # Supply the promotion-owned root explicitly, even under a build's permissive umask.
    serving = provider / "serving"
    serving.mkdir(mode=0o700, parents=True)
    cli(provider, "init", "--namespace", "climate", "--serving-dir", "serving")
    cli(client, "init", "--namespace", "independent")
    (client / "climate").symlink_to(serving, target_is_directory=True)
    config_file = client / ".feam/project.toml"
    config_file.write_text(config_file.read_text().replace("peers = []", ""))
    with config_file.open("a") as file:
        file.write('\n[[peers]]\nalias="source"\nnamespace="climate"\npath="climate"\n')
    for part, ids in enumerate(([1, 2], [3, 4])):
        pq.write_table(pa.table({"station": ids, "temperature": [10+x for x in ids]}), serving/f"part-{part}.parquet")
    extent = [-76, 45, -75, 46]
    with rasterio.open(serving/"moisture.tif", "w", driver="GTiff", width=2, height=2, count=1,
                       dtype="uint8", crs="EPSG:4326", transform=from_bounds(*extent, 2, 2), nodata=255) as ds:
        ds.write(np.array([[7, 8], [9, 10]], dtype="uint8"), 1)
    common = dict(schema_version=2, namespace="climate", version="v1", description="Disposable Ottawa-area fixture",
                  intended_use="verify reader and release behavior", limitations="synthetic values",
                  owner_team="climate", producer="pilot", contact="pilot@example.test",
                  usage_policy="fixture", classification="internal", quality="unverified", lineage=[])
    table = dict(common, product_id="stations", name="Stations", data_kind="table", data_format="parquet",
                 table=dict(column_meanings={"station":"station ID","temperature":"daily reading"},
                            column_units={"station":"not_applicable","temperature":"celsius"}),
                 assets=[dict(id=f"part-{i}",path=f"part-{i}.parquet",role="data",media_type="application/vnd.apache.parquet") for i in range(2)])
    raster = dict(common, product_id="moisture", name="Moisture", data_kind="raster", data_format="geotiff",
                  raster=dict(datetime="2026-01-01T00:00:00Z",bbox=extent,semantics={"band_1":"synthetic moisture","period":"weekly observation"}),
                  assets=[dict(id="data",path="moisture.tif",role="data",media_type="image/tiff; application=geotiff")])
    cli(provider, "release", "init-store")
    inputs = []
    for meta in (table,raster):
        path = provider / (meta["product_id"] + ".json")
        path.write_text(json.dumps(meta))
        candidate = promote(provider, path, meta["product_id"] + "-v1")
        inputs.append(dict(reference=candidate["reference"], version="v1"))
    specs = root/"inputs.json"
    specs.write_text(json.dumps(inputs))
    lock = root/"workflow.lock.json"
    cli(client, "workflow", "lock", "--inputs", specs, "--out", lock)
    config = dict(project=str(client),lock=str(lock),run_id="fixture-v1",workflow_revision="synthetic-fixture-v1",
                  environment="disposable-local-pilot",table=dict(inputs[0],filter_column="station",threshold=1,value_column="temperature"),
                  raster=dict(inputs[1],asset="data",band=1,window=[0,0,2,1]),
                  expected={"table":{"rows":3,"sum":39},"pixels":[[7,8]]})
    (root/"analysis.json").write_text(json.dumps(config,indent=2))
    return config


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, help="retain fixture in a new or empty directory")
    args = parser.parse_args()
    if args.root:
        create(args.root.resolve())
    else:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            config = create(root)
            print(json.dumps(execute(config, root/"result.json", root/"receipt.json")))
