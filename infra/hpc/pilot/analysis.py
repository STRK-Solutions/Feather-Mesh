"""One sealed raster window and a filtered, projected Parquet input."""
import argparse
import json
from pathlib import Path
from tempfile import NamedTemporaryFile

import polars as pl
from feam import Project
from rasterio.windows import Window


def write_private(path, value):
    with NamedTemporaryFile("w", dir=path.parent, delete=False, encoding="utf-8") as tmp:
        tmp.write(json.dumps(value, sort_keys=True) + "\n")
    Path(tmp.name).replace(path)


def execute(config, result_path, receipt_path):
    run = Project.open(config["project"]).workflow_run(
        config["lock"], run_id=config["run_id"], revision=config["workflow_revision"],
        environment=config["environment"], verify_integrity=config.get("verify_integrity", True),
    )
    table = config["table"]
    raster = config["raster"]
    data = run.read_table(
        table["reference"], version=table["version"],
        query=lambda q: q.filter(pl.col(table["filter_column"]) > table["threshold"])
        .select(pl.len().alias("rows"), pl.col(table["value_column"]).sum().alias("sum")),
    )
    pixels = run.read_raster(
        raster["reference"], version=raster["version"], asset=raster["asset"],
        band=raster["band"], window=Window(*raster["window"]),
    )
    result = {"table": data.to_dicts()[0], "pixels": pixels.tolist()}
    if "expected" in config and result != config["expected"]:
        raise ValueError(f"scientific result differs from the steward's expectation: {result}")
    write_private(result_path, result)
    receipt = run.finish(output_file=result_path, store=config.get("receipt_store"))
    write_private(receipt_path, receipt)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for arg in ["config", "result", "receipt"]:
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    execute(json.loads(args.config.read_text()), args.result, args.receipt)
