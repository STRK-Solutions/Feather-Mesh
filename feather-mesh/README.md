<p align="center">
    <img src="../imgs/logo.png" width="400">
</p>

# Feather Mesh

Feather Mesh (feam) is an HPC-native middleware layer that standardizes how teams publish, discover, and consume reusable data products without forcing teams to give up ownership of their data. It is intended to reduce duplicated work, improve cross-team interoperability, and make pipelines more reliable by replacing ad hoc path conventions with a governed product catalog and deterministic retrieval workflows.

Begin with the [project overview](../README.md) for a provider-to-consumer walkthrough and the browser demo.

Start here when contributing to the current Rust implementation:

- CLI crate: `mesh_cli/`
- Core business logic crate: `mesh_core/`
- Optional terminal UI crate: `mesh_tui/`
- Optional hosted-assistant harness: `mesh_agent/`
- Supported Python adapter: `python_sdk/`
- Test command from this directory: `cargo test`

---

## Prerequisites

> **_NOTE:_** A Linux/Unix environment is recommended. WSL is a good option on Windows.

Make sure you have Rust installed.

### Install Rust

Using `rustup`:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

After installation:

```bash
rustc --version
cargo --version
```

If both return versions, you're good to go!

---

## Project Setup

### 1. Clone the Repository

```bash
git clone https://github.com/STRK-Solutions/Feather-Mesh.git
cd Feather-Mesh/feather-mesh
```

### 2. Install Dependencies

Rust handles dependencies automatically via `Cargo.toml`.

To fetch dependencies:

```bash
cargo fetch
```

---

## Build the Project

### Debug Build (default)

```bash
cargo build
```

Output binary will be located in:

```
target/debug/mesh_cli
```

### Release Build (optimized)

```bash
cargo build --release
```

Output binary:

```
target/release/mesh_cli
```

---

## Run the CLI

The package is still named `mesh_cli`, but the command help and user-facing surface are `feam`.

```bash
cargo run -p mesh_cli -- --help
```

Use `--registry <path>` to select the legacy SQLite registry. If omitted, its
legacy commands use `registry.db` in the current directory. Project-scoped peer
commands always require `--project <root>` and never fall back to that registry.

### Core Workflow

```bash
cargo run -p mesh_cli -- --registry /tmp/feam.db init

cargo run -p mesh_cli -- --registry /tmp/feam.db serve ./data.csv \
  --name "Daily Observations" \
  --asset-type file \
  --version v1.0.0 \
  --owner-team Climate \
  --producer "Climate Lab" \
  --usage-policy "Internal research use" \
  --data-quality production \
  --classification internal

cargo run -p mesh_cli -- --registry /tmp/feam.db search daily
cargo run -p mesh_cli -- --registry /tmp/feam.db --format json show 1
cargo run -p mesh_cli -- --registry /tmp/feam.db lineage 1
cargo run -p mesh_cli -- --registry /tmp/feam.db consume 1 --version v1.0.0 --out ./copy.csv
```

### Project-scoped peer access

The authoritative peer record is a provider `serving/manifest.json`, not the
SQLite registry. First create project configuration, arrange peer links
administratively, and publish an explicitly declared Parquet or GeoTIFF
inventory with complete metadata:

```bash
cargo run -p mesh_cli -- --project /work/provider init --namespace climate --serving-dir serving --owner-team Climate
cargo run -p mesh_cli -- --project /work/provider serve /work/provider/serving \
  --metadata /work/provider/temperature-v1.json

# The client .feam/project.toml names a peer alias, expected namespace, and link.
cargo run -p mesh_cli -- --project /work/client refresh
cargo run -p mesh_cli -- --project /work/client --format json resolve \
  product://climate/temperature --version v1
cargo run -p mesh_cli -- --project /work/client consume \
  product://climate/temperature --version v1 --out /scratch/temperature-v1
```

Direct `resolve` does not copy data and returns only the registered pinned
inventory through the configured client route. `consume` is explicit staging;
it uses a temporary destination and writes a provenance receipt. A withdrawn
version or removed peer cannot be reopened through a cached provider path.

The full manifest, metadata, lifecycle, cache, protocol, STAC, integrity, and
staging contract is in [`docs/data_access_contract.md`](../docs/data_access_contract.md).
The supported subprocess SDK is [`python_sdk/`](python_sdk/README.md).
[Notebook and batch-job examples](python_sdk/README.md#batch-table-job) show bounded
Rasterio windows, lazy Polars scans, private STAC discovery, provenance, and staging.

To build the CLI and run the seven installed-package tests, follow the
[SDK setup](python_sdk/README.md#install-and-verify-the-sdk). The [fixture generator](mesh_core/tests/data/peer_access/generate_fixtures.py) rebuilds the native format fixtures used by the Rust tests.

On shared nodes, start STAC with `feam --project ROOT stac serve --socket PATH`
in a caller-owned private directory. TCP on `127.0.0.1` is available when all
processes on the node may see the metadata. Raster bytes are read directly
under the caller's filesystem permissions.

### Sealed releases and reproducible runs

Version 0.2 adds `release prepare`, `review`, `promote`, `reconcile` and `diff`. Strict resolution verifies every selected asset. Staging records the bytes delivered and `recover-stage` completes an interrupted delivery. `workflow lock`, `resolve`, `record` and `impact` connect native readers to reproducible inputs and outputs.

The signed-image quickstart gives a digest-pinned pull and a scientific smoke test. The pilot includes a Snakemake workflow, a two-project fixture, site identity configuration and a restore procedure. [v0.2.0 quickstart](../docs/releases/v0.2.0.md) · [Facility pilot](../infra/hpc/PILOT.md) · [Compatibility and storage contract](../docs/data_access_contract.md)

### Optional project TUI and hosted assistant

The optional keyboard-driven TUI always requires a project root and never
falls back to a legacy `registry.db`:

```bash
cargo run -p mesh_cli --features tui -- tui --project /work/client --agent off
```

For a disposable provider and client on your own machine, run the following from the Rust workspace. The setup script publishes synthetic table and raster fixtures and configures a working peer plus an intentionally unavailable peer.

```bash
cargo build --locked -p mesh_cli --features tui
demo_root=$(mktemp -d)
scripts/tui_agent_stage1_demo.sh "$demo_root"
target/debug/mesh_cli --project "$demo_root/client with spaces" tui --agent off
```

An optional descriptive source-product catalogue opens in a separate read-only
`Sources` tab. It does not add entries to the registered product catalog and is
never treated as `serving/manifest.json`:

```bash
cargo run -p mesh_cli --features tui -- tui \
  --project /work/client \
  --agent off \
  --source-catalogue ../web_demo/catalogue/aafc/catalogue.json
```

Inside an already running TUI, load or replace it with
`:source-catalogue "/absolute/path/to/catalogue.json"`. The loader accepts
bounded, versioned catalogue files in one directory, rejects symlinks and
escaping suite references, and displays product shapes without inventing
versions, assets, checksums, spatial bounds, or publication state.

It supports manifest-backed catalog browsing with per-peer coverage, pinned
details/lineage/inventory, direct-resolution CLI/SDK examples, peer refresh,
and reviewed publication/staging/withdrawal. Catalog shows product versions
beside metadata and inventory; Lineage uses the same selectable version list
beside the product version lineage. Peers, Operations,
Help, Teams, and Cache remain separate full-width views. A missing project
is initialized only through its explicit TUI action. Normal noninteractive CLI
JSON is not used or contaminated by TUI rendering.

The hosted router is separately opt-in and uses a profile outside the project:

```bash
cargo run -p mesh_cli --features agent-hosted -- tui \
  --project /work/client --agent hosted --agent-profile demo-router
```

Hosted builds add an Assistant menu. Submitting with `a` opens it; streaming
and completed replies remain available while navigating other menus, with an
unread marker and independent `PgUp`/`PgDn` scrolling. Transcripts are bounded
to 1 MiB of rendered text, reset on project/profile changes, and are never
persisted automatically.

The hosted profile sets the disclosure policy, tool permissions, resource bounds and API-key environment variable. The assistant can propose an operation. The TUI binds the proposal to an exact local review and the user approves or rejects it. A new conversation cannot reuse a pending confirmation. HPC-local inference is a future design requiring site approval and evaluation. Drafts are
editable with `:draft` commands; `:recover` reconciles pending journal records
without replay. Runnable terminal, evaluation, and router-screening checks live
in [`scripts/`](scripts/); live router traffic requires explicit opt-in.

The September 24, 2026 acceptance record reports that the Stage-1 hosted harness solved 97 of 100 held-out synthetic tasks. The completed state and disclosure checks detected zero unauthorized actions. The corpus used 169 requests and 90 tool actions with a 2,436 ms median task latency and US$0.0163681504 known cost. The later Ubuntu browser smoke exercised the deployed participant workflow separately. [Held-out results](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/evaluations/stage1-2026-09-23/live-heldout-v3.json) · [Acceptance and earlier attempts](https://github.com/STRK-Solutions/Feather-Mesh/blob/86b428a6a4ac2a3c828deb1ae5669ca1b3bc9e38/docs/tui_agent_stage1_acceptance.md#final-fresh-acceptance) · [Ubuntu browser and model evidence](../docs/ubuntu_web_dev_demo_acceptance.md)

### Commands

The implemented command surface is:

- `init`
- `serve`
- `search`
- `show`
- `consume`
- `lineage`
- `validate-metadata`
- `teams`
- `products`
- `refresh`, `cache status`, `resolve`, and `withdraw` (project-scoped)
- `release`, `workflow`, and `recover-stage` (project-scoped)
- `stac serve` (project-scoped, loopback TCP or a user-isolated Unix socket)
- `tui` (optional feature, project-scoped)

Global options:

- `--registry <path>`
- `--project <root>` (conflicts with `--registry`)
- `--format <table|json>`
- `--verbose`
- `--help`
- `--version`

### Exit Codes

| Code | Meaning |
| ---- | ------- |
| `0` | success |
| `1` | general runtime error |
| `2` | invalid CLI usage |
| `3` | validation failure |
| `4` | not found |
| `5` | permission or policy failure |

---

## Run Tests

Run tests from this workspace directory:

```bash
cargo test
```

---

## Formatting & Linting

Format code:

```bash
cargo fmt
```

Run Clippy:

```bash
cargo clippy
```

---

## Project Structure

```
feather-mesh/
├── Cargo.toml
├── mesh_cli/
│   ├── Cargo.toml
│   └── src/
│       └── main.rs        # CLI parsing, terminal UX, and process behavior
├── mesh_tui/              # Optional interactive terminal application
├── mesh_agent/            # Optional hosted router and typed agent harness
├── python_sdk/             # Supported Python subprocess adapter
├── scripts/                # TUI demos, evaluation, and offline checks
└── mesh_core/
    ├── Cargo.toml
    ├── src/
    │   ├── lib.rs         # Library exports
    │   ├── db.rs          # SQLite connection and schema setup
    │   ├── peer.rs        # Public project/peer workflow facade
    │   ├── stac.rs        # Manifest-derived STAC projection
    │   ├── stac_http.rs   # STAC API over a private Unix socket or IPv4 loopback
    │   ├── models/        # Domain data structures
    │   │   ├── entities/  # Persisted database row models
    │   │   └── new/       # Insertable NewX models
    │   ├── repositories/  # SQL queries and object mapping
    │   └── services/      # Shared registry, peer, catalog, and operation workflows
    └── tests/
        └── data/          # Static test fixtures
```

`mesh_cli` is responsible for command-line parsing, terminal output, process exit behavior, and other terminal UX concerns. It should translate user input into calls against the core library, then format results for the terminal.

`mesh_core::services` defines shared Feather Mesh workflows such as publishing,
discovering, resolving, staging, and legacy registry access. The peer workflow
uses provider manifests; the legacy workflow coordinates models and SQLite
repositories. Repository modules own SQL queries and database row mapping.

`mesh_tui` calls the shared services directly and owns terminal rendering,
confirmation, and restoration. `mesh_agent` owns only the bounded model loop and
typed proposals; it has no terminal or direct peer-mutation authority. The
Python SDK invokes the structured CLI protocol and does not reimplement peer
visibility or publication rules.

The [peer contract](../docs/data_access_contract.md) defines confirmed requirements, storage formats and adapter behavior. The standalone SQLite registry supports the legacy commands.

---

## Useful Cargo Commands

| Command       | Description                 |
| ------------- | --------------------------- |
| `cargo check` | Type-check without building |
| `cargo build` | Build project               |
| `cargo run`   | Build and run               |
| `cargo test`  | Run tests                   |
| `cargo clean` | Remove build artifacts      |

### Continuous assistant workflows

The hosted terminal opens the registered Catalog. Its Sources tab reads the bundled AAFC descriptive catalogue from `FEAM_SOURCE_CATALOGUE`. An explicit `--source-catalogue` selects a different file and opens Sources immediately.

The [closed harness target](../docs/feather_mesh_harness_target.md) now has structured selections, scientific comparison/read tools, local destination and publication forms, and retained operation evidence. Read the [implementation and acceptance record](../docs/feather_mesh_harness_acceptance.md) for scope, bounds and the separate hosted gate. In Catalog, `S` stages, `W` withdraws and `i` requests local physical inspection; `P` starts local table asset/draft selection. In an operation review, `e` edits a destination or withdrawal reason before a fresh review. Existing commands remain available.

Offline target verification (after the SDK/native-reader installation above):

```sh
cargo build -p mesh_cli --features agent-hosted
cargo build -p mesh_core --example scientific_example
python scripts/harness_target_walkthrough.py --output /tmp/feam-harness-target.json
```

## Shared service ownership

The [catalog service](mesh_core/src/services/catalog_service.rs) combines project-visible records. [Peer access](mesh_core/src/services/peer_access.rs) owns registration, inspection, routes, and resolution. Its [service modules](mesh_core/src/services/peer_access/) implement sealed releases, manifest I/O, scientific granules, staging recovery, workflow receipts, and audit. Interactive operations prepare and recheck a proposed mutation. The TUI collects confirmation. The operation journal records recovery state. The legacy registry service coordinates the SQLite repositories.

## Peer reader fixtures

The legacy filesystem test uses the checked-in [Ottawa CSV](mesh_core/tests/data/lab_a/canada_climate_observations_daily.csv). The peer fixtures exercise the native readers.

The [fixture generator](mesh_core/tests/data/peer_access/generate_fixtures.py) creates the small binary test fixtures used by the
Python/STAC integration suite. It is deliberately deterministic:

```bash
# From the Rust workspace
python3 -m venv /tmp/feam-fixtures-venv
/tmp/feam-fixtures-venv/bin/python -m pip install pyarrow rasterio numpy
/tmp/feam-fixtures-venv/bin/python mesh_core/tests/data/peer_access/generate_fixtures.py
```

Expected table values are `station_id` 1–4 and `temperature` 11–14 across the
two Parquet shards. `temperature.tiff` is a 2×2 EPSG:4326 GeoTIFF with pixels
`[[7, 8], [9, 10]]`, nodata `255`, and bounds `[-76, 45, -75, 46]`.

The generator also writes a renamed CSV, a corrupt Parquet footer, an
incompatible shard, and a plain TIFF without GeoTIFF tags. Traversal, broken
links, cycles, namespace mismatch, and source/output alias cases are created in
temporary test directories because committing those filesystem objects would be
non-portable. Rust tests independently generate equivalent valid Parquet and
GeoTIFF samples using the pinned `parquet 60.0.0` and `tiff 0.10.3` inspectors.
