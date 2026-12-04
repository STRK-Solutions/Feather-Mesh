"""Real CLI/SDK/Polars/Rasterio/STAC integration; enabled by FEAM_E2E=1 in CI."""

from __future__ import annotations

import json
import os
import socket
import shutil
import subprocess
import time
import urllib.error
import urllib.request
from pathlib import Path

import pytest

if os.environ.get("FEAM_E2E") != "1":
    pytest.skip("set FEAM_E2E=1 with pyarrow, polars, rasterio, and pystac-client installed", allow_module_level=True)

import numpy as np
import polars as pl
import pyarrow as pa
import pyarrow.parquet as pq
import rasterio
from jsonschema import validate as validate_json_schema
from pystac_client import Client
from rasterio.transform import from_bounds
from rasterio.windows import Window

from feam import Project


EXE = os.environ["FEAM_EXECUTABLE"]


def cli(*arguments: str, cwd: Path | None = None) -> dict:
    completed = subprocess.run([EXE, *arguments], cwd=cwd, check=True, text=True, capture_output=True)
    return json.loads(completed.stdout)


def metadata_table() -> dict:
    return {
        "schema_version": 1,
        "namespace": "climate",
        "product_id": "observations",
        "name": "Observations",
        "version": "v1",
        "data_kind": "table",
        "data_format": "parquet",
        "description": "known values",
        "intended_use": "test lazy access",
        "limitations": "none",
        "owner_team": "Climate",
        "producer": "Climate Lab",
        "contact": "climate@example.test",
        "usage_policy": "internal",
        "classification": "internal",
        "quality": "production",
        "assets": [
            {"id": "part-000", "path": "datasets/observations/v1/part-000.parquet", "role": "data", "media_type": "application/vnd.apache.parquet"},
            {"id": "part-001", "path": "datasets/observations/v1/part-001.parquet", "role": "data", "media_type": "application/vnd.apache.parquet"},
        ],
        "lineage": [],
        "table": {
            "column_meanings": {"station_id": "identifier", "temperature": "daily temperature"},
            "column_units": {"station_id": "not_applicable", "temperature": "celsius"},
            "partition_columns": [],
        },
    }


def metadata_raster(version: str, filename: str) -> dict:
    return {
        "schema_version": 1,
        "namespace": "climate",
        "product_id": "temperature",
        "name": "Temperature",
        "version": version,
        "data_kind": "raster",
        "data_format": "geotiff",
        "description": "known pixels",
        "intended_use": "test windows",
        "limitations": "none",
        "owner_team": "Climate",
        "producer": "Climate Lab",
        "contact": "climate@example.test",
        "usage_policy": "internal",
        "classification": "internal",
        "quality": "production",
        "assets": [{"id": "data", "path": f"datasets/temperature/{version}/{filename}", "role": "data", "media_type": "image/tiff; application=geotiff"}],
        "lineage": [],
        "raster": {"datetime": "2026-01-01T00:00:00Z", "bbox": [-76, 45, -75, 46], "semantics": {"band_1": "temperature"}},
    }


def publish(provider: Path, serving: Path, metadata: dict, filename: str) -> None:
    metadata_path = provider / filename
    metadata_path.write_text(json.dumps(metadata), encoding="utf-8")
    cli("--project", str(provider), "--format", "json", "serve", str(serving), "--metadata", str(metadata_path))


@pytest.fixture()
def peer_projects(tmp_path: Path):
    provider = tmp_path / "provider"
    client = tmp_path / "client with spaces"
    cli("--project", str(provider), "--format", "json", "init", "--namespace", "climate", "--serving-dir", "serving", "--owner-team", "Climate")
    serving = provider / "serving"
    table = serving / "datasets/observations/v1"
    table.mkdir(parents=True)
    pq.write_table(pa.table({"station_id": [1, 2], "temperature": [11, 12]}), table / "part-000.parquet")
    pq.write_table(pa.table({"station_id": [3, 4], "temperature": [13, 14]}), table / "part-001.parquet")
    pq.write_table(pa.table({"station_id": [99], "temperature": [99]}), table / "unregistered.parquet")
    publish(provider, serving, metadata_table(), "table.json")
    for version, filename in [("v1", "temperature.tiff"), ("v2", "temperature-v2.tiff")]:
        target = serving / f"datasets/temperature/{version}/{filename}"
        target.parent.mkdir(parents=True)
        with rasterio.open(target, "w", driver="GTiff", width=2, height=2, count=1, dtype="uint8", crs="EPSG:4326", transform=from_bounds(-76, 45, -75, 46, 2, 2), nodata=255) as dataset:
            dataset.write(np.array([[7, 8], [9, 10]], dtype="uint8"), 1)
        publish(provider, serving, metadata_raster(version, filename), f"raster-{version}.json")
    cli("--project", str(client), "--format", "json", "init", "--namespace", "consumer")
    peers = client / "peers"
    peers.mkdir()
    (peers / "local-alias").symlink_to(serving, target_is_directory=True)
    (client / ".feam/project.toml").write_text(
        "schema_version = 1\nnamespace = 'consumer'\n\n[[peers]]\nalias = 'local-alias'\nnamespace = 'climate'\npath = 'peers/local-alias'\n",
        encoding="utf-8",
    )
    cli("--project", str(client), "--format", "json", "refresh", cwd=tmp_path)
    return provider, client, serving


def test_sdk_returns_native_lazy_frame_with_only_registered_shards(peer_projects):
    _, client, serving = peer_projects
    project = Project.open(client, executable=EXE)
    table = project.resolve_table("product://climate/observations", version="v1")
    assert len(table.paths) == 2
    assert all("unregistered" not in str(path) for path in table.paths)
    query = project.scan_table("product://climate/observations", version="v1")
    assert isinstance(query, pl.LazyFrame)
    rows = query.filter(pl.col("station_id") > 1).select("station_id", "temperature").collect().to_dicts()
    assert rows == [{"station_id": 2, "temperature": 12}, {"station_id": 3, "temperature": 13}, {"station_id": 4, "temperature": 14}]
    pq.write_table(pa.table({"station_id": [100], "temperature": [100]}), serving / "datasets/observations/v1/late-unregistered.parquet")
    assert project.scan_table("product://climate/observations", version="v1").collect().height == 4


def test_loopback_stac_paginates_and_round_trips_identity_to_rasterio(peer_projects):
    provider, client, _ = peer_projects
    with socket.socket() as socket_probe:
        socket_probe.bind(("127.0.0.1", 0))
        port = socket_probe.getsockname()[1]
    process = subprocess.Popen([EXE, "--project", str(client), "stac", "serve", "--addr", f"127.0.0.1:{port}"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    base = f"http://127.0.0.1:{port}"
    try:
        for _ in range(50):
            try:
                with urllib.request.urlopen(base + "/", timeout=0.25) as response:
                    assert response.status == 200
                    break
            except (urllib.error.URLError, ConnectionError):
                time.sleep(0.1)
        else:
            raise AssertionError("STAC server did not start")
        catalog = Client.open(base)
        result = catalog.search(collections=["climate--temperature"], bbox=[-76, 45, -75, 46], datetime="2026-01-01T00:00:00Z/2026-01-01T00:00:00Z", limit=1, max_items=2)
        found = list(result.items())
        assert len(found) == 2
        schema = json.loads((Path(__file__).parents[2] / "mesh_core/tests/data/peer_access/stac-item-profile-v1.1.0.json").read_text())
        validate_json_schema(found[0].to_dict(), schema)
        empty = catalog.search(collections=["climate--temperature"], bbox=[0, 0, 1, 1], max_items=10)
        assert list(empty.items()) == []
        with urllib.request.urlopen(base + "/search?collections=climate--temperature&limit=1", timeout=1) as response:
            next_link = next(link["href"] for link in json.load(response)["links"] if link["rel"] == "next")
        cli("--project", str(provider), "--format", "json", "withdraw", "product://climate/temperature", "--version", "v2", "--reason", "pagination test")
        with pytest.raises(urllib.error.HTTPError) as changed:
            urllib.request.urlopen(next_link, timeout=1)
        assert changed.value.code == 409
        asset = Project.open(client, executable=EXE).resolve_asset("product://climate/temperature", version="v1", asset="data")
        with rasterio.open(asset.path) as dataset:
            assert dataset.crs.to_string() == "EPSG:4326"
            assert dataset.nodata == 255
            assert dataset.read(1, window=Window(0, 0, 2, 1)).tolist() == [[7, 8]]
    finally:
        process.terminate()
        process.wait(timeout=5)


def test_climatology_interval_cli_sdk_schema_http_and_pixels(peer_projects):
    provider, client, serving = peer_projects
    target = serving / "datasets/temperature/normal/normal.tiff"
    target.parent.mkdir(parents=True)
    shutil.copyfile(serving / "datasets/temperature/v1/temperature.tiff", target)
    metadata = metadata_raster("normal", "normal.tiff")
    metadata["raster"].update(datetime=None, start_datetime="1991-01-01T00:00:00Z", end_datetime="2020-12-31T23:59:59Z")
    metadata["raster"]["semantics"]["band_1"] = "synthetic January 1991-2020 climatology"
    publish(provider, serving, metadata, "normal.json")
    descriptor = cli("--project", str(client), "--format", "json", "resolve", "product://climate/temperature", "--version", "normal")
    assert descriptor["raster"]["datetime"] is None
    assert descriptor["raster"]["start_datetime"] == "1991-01-01T00:00:00Z"
    asset = Project.open(client, executable=EXE).resolve_asset("product://climate/temperature", version="normal", asset="data")
    with rasterio.open(asset.path) as dataset:
        assert dataset.read(1, window=Window(0, 0, 2, 1)).tolist() == [[7, 8]]
    for patch in ({"datetime": "2020-12-31T23:59:59Z"}, {"end_datetime": "1980-01-01T00:00:00Z"}, {"start_datetime": None}):
        invalid = json.loads(json.dumps(metadata))
        invalid["version"] = "invalid-time"
        invalid["raster"].update(patch)
        path = provider / "invalid-time.json"
        path.write_text(json.dumps(invalid))
        failed = subprocess.run([EXE, "--project", str(provider), "--format", "json", "validate-metadata", str(path)], capture_output=True, text=True)
        assert failed.returncode == 3
        assert failed.stdout == ""
        assert json.loads(failed.stderr)["protocol"] == "feam.peer.v1"
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    process = subprocess.Popen([EXE, "--project", str(client), "stac", "serve", "--addr", f"127.0.0.1:{port}"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        for _ in range(50):
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=.25):
                    break
            except (urllib.error.URLError, ConnectionError):
                time.sleep(.1)
        else:
            raise AssertionError("STAC interval server did not start")
        catalog = Client.open(f"http://127.0.0.1:{port}")
        found = list(catalog.search(collections=["climate--temperature"], datetime="2000-01-01T00:00:00Z", limit=1).items())
        assert len(found) == 1
        assert found[0].datetime is None
        assert found[0].properties["start_datetime"] == "1991-01-01T00:00:00Z"
        assert found[0].properties["end_datetime"] == "2020-12-31T23:59:59Z"
        schema = json.loads((Path(__file__).parents[2] / "mesh_core/tests/data/peer_access/stac-item-profile-v1.1.0.json").read_text())
        validate_json_schema(found[0].to_dict(), schema)
        assert list(catalog.search(collections=["climate--temperature"], datetime="2021-01-01T00:00:00Z/2022-01-01T00:00:00Z").items()) == []
        collection = catalog.get_collection("climate--temperature").to_dict()
        assert collection["extent"]["temporal"]["interval"] == [["1991-01-01T00:00:00Z", "2026-01-01T00:00:00Z"]]
    finally:
        process.terminate()
        process.wait(timeout=5)


def test_projected_granule_and_mask_on_private_stac_socket(peer_projects):
    import http.client
    import tempfile
    from affine import Affine
    from rasterio.warp import transform

    provider, client, serving = peer_projects
    request = metadata_raster("granules", "example.tiff")
    request["schema_version"] = 2
    profile = request.pop("raster")
    profile["semantics"]["period"] = "weekly observation"
    first = request["assets"][0]
    first.update(path="datasets/temperature/v1/temperature.tiff", raster=profile)
    affine = Affine(10_000, 2_000, -8_400_000, 1_000, -9_000, 5_600_000)
    corners = [(affine.a*i + affine.b*j + affine.c, affine.d*i + affine.e*j + affine.f)
               for i, j in [(0, 0), (2, 0), (2, 2), (0, 2)]]
    x, y = transform("EPSG:3857", "EPSG:4326", *zip(*corners))
    bounds = [min(x), min(y), max(x), max(y)]
    with rasterio.open(serving / "mask.tiff", "w", driver="GTiff", width=2, height=2,
                       count=1, dtype="int16", crs="EPSG:3857", transform=affine, nodata=-99) as ds:
        ds.write(np.array([[1, 0], [1, 1]], dtype="int16"), 1)
    request["assets"].append(dict(id="quality", path="mask.tiff", role="quality",
        media_type="image/tiff; application=geotiff", raster=dict(datetime=None,
        start_datetime="1991-01-01T00:00:00Z", end_datetime="2020-12-31T23:59:59Z",
        bbox=bounds, semantics={"period": "climatology", "band_1": "quality mask"})))
    metadata = provider / "granules.json"
    metadata.write_text(json.dumps(request))
    args = ["--project", str(provider), "--format", "json", "release"]
    cli(*args, "init-store")
    candidate = cli(*args, "prepare", "--metadata", str(metadata))
    cli(*args, "promote", "--metadata", str(metadata), "--digest", candidate["digest"],
        "--expected-revision", str(candidate["parent_revision"]), "--request-id", "weekly-granules")
    selected = Project.open(client, executable=EXE).resolve_asset(
        "product://climate/temperature", version="granules", asset="quality", verify_integrity=True)
    assert selected.verification == "verified" and selected.raster["crs"] == "EPSG:3857"
    with rasterio.open(selected.path) as ds:
        assert ds.read(1, window=Window(0, 0, 2, 1)).tolist() == [[1, 0]]
    invalid = json.loads(json.dumps(request))
    invalid["version"] = "wrong-extent"
    invalid["assets"][1]["raster"]["bbox"][0] += 0.1
    with pytest.raises(subprocess.CalledProcessError):
        publish(provider, serving, invalid, "wrong-extent.json")

    # A short path also works with macOS's Unix socket path-length limit.
    with tempfile.TemporaryDirectory(dir="/tmp") as private:
        path = Path(private) / "catalog.sock"
        cmd = [EXE, "--project", str(client), "stac", "serve", "--socket", str(path)]
        Path(private).chmod(0o755)
        assert subprocess.run(cmd, capture_output=True, timeout=5).returncode != 0
        Path(private).chmod(0o700)
        process = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            for _ in range(100):
                if path.exists():
                    break
                time.sleep(.025)
            assert path.stat().st_mode & 0o777 == 0o600
            def get_items():
                with socket.socket(socket.AF_UNIX) as connection:
                    connection.connect(str(path))
                    connection.sendall(b"GET /search?collections=climate--temperature&limit=20 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                    response = http.client.HTTPResponse(connection)
                    response.begin()
                    assert response.status == 200
                    return json.load(response)["features"]
            items = [i for i in get_items() if i["properties"]["feam:version"] == "granules"]
            assert len(items) == 2
            mask = next(i for i in items if "quality" in i["assets"])
            assert mask["properties"]["feam:semantics"]["period"] == "climatology"
            bands = mask["assets"]["quality"]["bands"]
            assert bands == [{"data_type":"int16","description":"quality mask","nodata":-99}]
            vertices = mask["geometry"]["coordinates"][0]
            assert vertices[0] == vertices[-1]
            assert sorted((round(a, 6), round(b, 6)) for a, b in vertices[:-1]) == sorted(
                (round(a, 6), round(b, 6)) for a, b in zip(x, y))
            schema = json.loads((Path(__file__).parents[2] / "mesh_core/tests/data/peer_access/stac-item-profile-v1.1.0.json").read_text())
            validate_json_schema(mask, schema)
            # Revoking the project route must affect the already-running endpoint.
            (client / ".feam/project.toml").write_text("schema_version=1\nnamespace='consumer'\npeers=[]\n")
            assert get_items() == []
        finally:
            process.terminate()
            process.wait(timeout=5)
