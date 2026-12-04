"""Measure known-release fan-out and native reader cost under a granted project."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import math
import os
from pathlib import Path
import resource
import subprocess
import sys
import tempfile
import threading
import time


def percentiles(values):
    ranked = sorted(values)
    return {f"p{p}": ranked[math.ceil(p * len(ranked) / 100) - 1] for p in (50, 95, 99)}


def counts():
    proc = Path("/proc/self/io")
    if proc.exists():
        return {k: int(v) for k, v in (line.split(":") for line in proc.read_text().splitlines())
                if k in ("read_bytes", "rchar", "syscr")}
    return {}


def native(config, paths):
    import polars as pl
    import rasterio
    from rasterio.windows import Window
    from feam import Project
    start = time.perf_counter()
    table, raster = config["table"], config["raster"]
    if paths is None:
        project = Project.open(config["project"])
        table_paths = project.resolve_table(table["reference"], version=table["version"]).paths
        raster_path = project.resolve_asset(raster["reference"], version=raster["version"], asset=raster["asset"]).path
    else:
        table_paths, raster_path = paths["table"], paths["raster"]
    resolved = time.perf_counter()
    io = counts()
    result = (pl.scan_parquet(table_paths, glob=False, hive_partitioning=False)
              .filter(pl.col(table["filter_column"]) > table["threshold"])
              .select(pl.len().alias("rows"), pl.col(table["value_column"]).sum().alias("sum")).collect())
    with rasterio.open(raster_path) as ds:
        pixels = ds.read(raster["band"], window=Window(*raster["window"])).tolist()
    finished = time.perf_counter()
    output = dict(table=result.to_dicts()[0], pixels=pixels)
    if output != config["expected"]:
        raise ValueError("benchmark output differs from the known scientific result")
    rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return dict(resolver_seconds=resolved-start, reader_seconds=finished-resolved,
                peak_process_rss_bytes=rss if sys.platform == "darwin" else rss*1024,
                reader_io={k: v-io[k] for k, v in counts().items() if k in io})


def fanout(config, cache, jobs, repeat, strict, prewarm):
    cmd = [os.environ.get("FEAM_EXECUTABLE", "feam"), "--project", config["project"],
           "--format", "json", "resolve", config["table"]["reference"],
           "--version", config["table"]["version"]]
    if strict:
        cmd.append("--verify-integrity")
    def environment(job):
        return dict(os.environ, FEAM_CACHE_DIR=str(cache / str(job)))

    def refresh(job):
        subprocess.run(cmd[:5] + ["refresh"], env=environment(job), check=True,
                       stdout=subprocess.DEVNULL)

    def sample(job, barrier):
        env = environment(job)
        barrier.wait(timeout=60)
        start = time.perf_counter()
        subprocess.run(cmd, env=env, check=True, stdout=subprocess.DEVNULL)
        return time.perf_counter() - start

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        latencies = []
        for iteration in range(repeat):
            lanes = range(iteration*jobs, (iteration+1)*jobs)
            if prewarm:
                list(pool.map(refresh, lanes))
            barrier = threading.Barrier(jobs)
            futures = [pool.submit(sample, job, barrier) for job in lanes]
            latencies.extend(future.result() for future in futures)
    return dict(jobs=jobs, samples=len(latencies), prefilled_advisory_cache=prewarm,
                verify_integrity=strict, resolve_seconds=percentiles(latencies))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("config", type=Path)
    parser.add_argument("--native-paths", type=Path, help="approved JSON with table paths and a raster path")
    parser.add_argument("--jobs", type=int, nargs="+", default=[1, 8, 32])
    parser.add_argument("--repeat", type=int, default=3)
    parser.add_argument("--reader", choices=["native", "feam"], help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.repeat < 1 or any(n < 1 for n in args.jobs):
        parser.error("job and repeat counts must be positive")
    config = json.loads(args.config.read_text())
    if args.reader:
        paths = json.loads(args.native_paths.read_text()) if args.reader == "native" else None
        print(json.dumps(native(config, paths)))
        return
    measurements = []
    for jobs in args.jobs:
        for strict in (False, True):
            for warm in (False, True):
                with tempfile.TemporaryDirectory() as tmp:
                    measurements.append(fanout(config, Path(tmp), jobs, args.repeat, strict, warm))
    output = dict(resolve=measurements)
    if args.native_paths:
        output["readers"] = {}
        for mode in ("native", "feam"):
            cmd = [sys.executable, __file__, str(args.config), "--reader", mode, "--native-paths", str(args.native_paths)]
            output["readers"][mode] = [json.loads(subprocess.check_output(cmd)) for _ in range(args.repeat)]
    print(json.dumps(output, indent=2))


if __name__ == "__main__":
    main()
