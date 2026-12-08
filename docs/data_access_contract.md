# Peer data-access contract

Contract version **1**. Peer access serves researchers using local notebooks and HPC jobs on shared filesystems.

## Confirmed requirements

- A provider explicitly registers each product and version with reuse metadata and a fixed inventory below its serving directory. Validation and atomic publication expose one authoritative manifest record. A newly copied file alone is invisible to discovery.
- A client anchors every peer operation to its project, follows its configured serving-directory route, and validates the expected namespace. Filesystem permissions and currently available routes govern new reads. A missing route cannot fall back to an earlier physical path.
- Researchers can read a pinned Parquet inventory through Polars or find a registered raster through STAC and read a window with Rasterio. Direct reads preserve provider ownership. Staging creates an explicit private copy and provenance receipt.
- CLI, TUI, Python and HTTP share the Rust resolver and publication rules. The SDK returns native readers and structured errors. The facility pilot supplies the independent identity, filesystem and multi-node checks. [Facility acceptance checklist](../infra/hpc/PILOT.md#facility-acceptance-checklist)

## Scope and compatibility

The public executable is `feam` and the Cargo binary is `mesh_cli`. Legacy SQLite commands use the path passed to `--registry`, or `registry.db` in the current directory when that option is omitted. All peer commands require `--project ROOT`. This selects the provider-manifest workflow and conflicts with `--registry`. The TUI always requires a project.

The peer JSON protocol is `feam.peer.v1`. In `--format json` peer mode stdout
contains exactly one JSON value. Failures write one JSON object to stderr:

```json
{"protocol":"feam.peer.v1","error":{"kind":"dataset_not_registered","message":"..."}}
```

Unknown JSON fields are rejected in manifests and publication metadata so a
new writer cannot silently alter an older reader's interpretation. Readers
reject unsupported schema/protocol versions without modifying the project or a
cache. Existing legacy JSON output is unchanged.

## Project and route configuration

Project configuration lives in `.feam/project.toml`. This schema 1 example is readable by both client generations.

```toml
schema_version = 1
namespace = "client"
serving_dir = "serving" # optional; relative to project root
owner_teams = ["Climate"] # provider teams authorized to publish

[[peers]]
alias = "local-climate"       # a local name only
namespace = "climate"         # expected provider namespace
path = "peers/climate"        # relative to the project root or absolute
```

`feam init --project ROOT --namespace NAME [--serving-dir PATH]` creates this
file and refuses to replace an existing file. A project can publish and consume.
Peer links and grants are administrative operations; their configuration must
name the expected provider namespace. Configuration paths are anchored to the
project root, not the process working directory. A configured peer root may be
outside the project. Two configured peers may not advertise the same namespace.

Schema 2 adds optional numeric `promotion_uid` to a peer route. The reader checks the ownership and write protection of the resolved provider directory and manifest before trusting that route. Use a site-controlled configuration for each consumer and a dedicated metadata audience per namespace.

The derived cache is advisory only. It is stored below the user-selected
`FEAM_CACHE_DIR`, or a per-process directory under the OS temporary directory;
each UID and project gets its own 0700 directory and 0600 snapshot. The base must be caller-controlled or a trusted sticky directory. New reads ignore older cache layouts. The cache is independent of the shared project database. `refresh` writes whole JSON
snapshots atomically and records refresh time/revision/error. New direct access
always reopens the configured peer route and its manifest; a cache can only
describe a last-known, explicitly stale discovery result. Removing or retargeting
a peer route makes new access fail even if an old physical path remains readable.

## Identity, lifecycle, and manifest

A product identity is `product://<namespace>/<dataset-id>`. Direct reads and
staging require a version. A provider writes one authoritative,
`serving_dir/manifest.json` with schema 1 or 2, a provider `namespace`, a
monotonically increasing `revision`, and products/immutable version records.
Asset paths are serving-root-relative. A manifest is the publication authority;
SQLite, cache, and STAC are derived views and must never be edited as a way to
publish a dataset.

Each version has lifecycle `active` or `withdrawn`. Withdrawal appends a
tombstone with reason and time; it never deletes provider bytes or provenance.
Published version metadata and membership are immutable. A registered reference may point to provider-writable bytes. Ordinary `serve` rejects a duplicate version. A sealed publication binds a durable request ID to the candidate and the submitted metadata. Repeating that request returns the committed release.

The provider uses a kernel directory lock and a marker understood by previous writers. New writers can reclaim a new-format marker after its process exits. An older writer's PID marker needs operator assessment. The final writer compares the reviewed parent revision, syncs a same-directory temporary manifest, renames it, and syncs the directory. Manifest replacement preserves the previous access mode, group and supported ACLs.

## Sealed release and workflow formats

CLI and SDK 0.2 read v1 and v2 project/manifest records. The JSON subprocess envelope remains `feam.peer.v1`. Deploy capable readers before the first v2 write. One v2 publication upgrades the whole provider manifest. A site keeping v1-only consumers must keep a separate v1 provider view or defer the v2 write. Roll back client and manifest compatibility together.

`release prepare` hashes every candidate asset and returns its digest, scientific descriptor and observed parent. `release review` compares a private candidate to an existing version. `release promote` copies and re-inspects the approved inventory under the promotion identity. The descriptor digest uses the domain `feam.release.v1`, namespace, ordered assets with their byte digests, immutable metadata and pinned upstream release digests. It excludes mutable lifecycle, timestamps, filesystem paths and provider revision. Expensive validation and copy use a per-digest lock outside the final provider-wide commit. A private generation interrupted before commit can be rebuilt on retry. A committed activation interrupted before acknowledgement can be finished with `release reconcile`. The manifest records the promotion UID, request ID and revision. A v2 withdrawal records its revision, actor, reason and time.

`workflow lock` writes a portable schema 1 file with exact release and asset digests. Resolution reopens the current route, checks lifecycle and hashes the selected files by default. An explicit `--metadata-only` or SDK `verify_integrity=False` checks the current immutable seal and inventory without claiming a new byte verification. `workflow record` binds its run ID to the lock digest, workflow/environment revisions, successfully consumed input selection, and a hashed output or output release. Reusing the ID with different evidence is a conflict. `workflow impact` returns matching run IDs from readable receipts after checking current metadata grants, including for a withdrawn release. The SDK records the selected logical inputs and the kind of check after a successful native operation. Polars may skip physical shards or row groups during optimization. A subsequent withdrawal blocks a new read while an already completed read can still be recorded under current metadata grants. File access outside those readers requires separate site instrumentation.

## Publication metadata and inspectors

The common service used by `serve` and `validate-metadata` requires:

- namespace, stable `product_id`, display `name`, and `version`;
- description, intended use, limitations (or the literal `none`), owner team,
  producer, contact, usage policy, classification, and quality tier;
- an explicit typed asset inventory with IDs, roles, relative paths, and media
  types; every path must be a regular file below the serving root;
- publication timestamp, and `lineage`, which may be an explicit empty list;
- table column meanings/units (or an explicit `unknown`/`not_applicable`) and
  declared partition columns; or raster scientific instant/interval, spatial extent, and
  per-asset scientific semantics.

`data_kind` (`table` or `raster`) and `data_format` (`parquet` or `geotiff`)
are distinct from the legacy `asset_type`. Publication records a byte size and
SHA-256 digest for each asset unless the producer explicitly records
`digest_opt_out`; membership pinning does not assert immutable bytes. Resolve
can request digest verification; normal resolves do not read whole files.

Tables are Parquet only. The service opens every declared footer with the Apache
Parquet Rust reader, records its physical schema and row count, and rejects
incompatible shard schemas or undeclared partition/physical column conflicts.
Footer validation does not validate every data page. Rasters are GeoTIFF only.
The Rust TIFF decoder must open every asset and the service requires GeoTIFF
georeferencing tags plus producer-supplied scientific time/extent; an extension
alone is never accepted. If an inspector is not available or rejects a file,
publication fails with `unsupported_format` and no manifest change.

Raster time accepts exactly one RFC 3339 `datetime` string, or `datetime: null`
with both `start_datetime` and `end_datetime` strings in chronological order.
Retrieval, modification and publication times never substitute for scientific
time. Climatologies retain their interval and aggregation semantics. Existing
instant JSON is unchanged; absent interval fields are omitted on serialization.
This additive v1 metadata extension requires an interval-capable FEAM binary
where interval releases are mounted; older strict readers fail closed on these
new fields instead of guessing an observation time.

Schema 2 retains the inspected grid, WGS84 footprint, native affine transform, bands, nodata and scientific time on each raster asset. Supply `assets[].raster` for overrides or supply all asset profiles individually. The pixel-is-area profile currently supports EPSG:4326 and EPSG:3857. Unsupported or inconsistent transforms fail validation. Mixed grids are represented by separate STAC items. Keep the native grid for reading and record observation period or climatology, units, mask interpretation and layer meanings in each profile's `semantics`. The table descriptor includes physical nullability, partition columns and optional declared `key_columns`. Key uniqueness remains a steward check. Optional `quality_evidence` maps check names to steward evidence references and `retain_until` is a declared RFC 3339 retention commitment.

## Filesystem and resolution rules

The resolver returns only assets named in the pinned active manifest record:
namespace/product/version, manifest revision, kind/format, inventory IDs,
project-route paths, role/media type/size/digest, descriptors, metadata,
lineage, refresh information, and integrity result. It never scans a directory,
expands a glob, or returns a provider-absolute fallback path.

Every configured route and registered asset is checked at access time. Absolute
and traversal paths, broken links, link cycles, non-files, and nested links
escaping the canonical serving root are rejected. Canonical paths prove route
safety but returned paths preserve the configured client route. A readable but
unregistered requested path is `dataset_not_registered`, distinct from an
`asset_unavailable`, stale cache, or `peer_unavailable` error.

Staging (`consume --project`) copies the resolved inventory only. Before writing,
it rejects source/output equality, hard-link or symlink aliases,
ancestor/descendant overlap, dangling output links, and receipt collisions. It
hashes the same stream it writes into a private sibling workspace and compares size and every available source digest before committing. The receipt includes an observed SHA-256 and byte count even for a reference without a declared hash. The verification status distinguishes that case.

A synced intent commits staging to roll forward. Data and receipt have separate names. Treat an interrupted operation as incomplete until `recover-stage --out PATH` returns. Recovery before the intent discards partial output. Recovery after the intent validates the installed inventory, installs the matching receipt and retires the previous payload. A caller can replay recovery without the original peer route. A new stage request refuses a pending intent until explicit recovery. Staging binds both the output and receipt to their reviewed entries and preserves independent replacements. The private sibling lock directory persists for later writers and follows the destination filesystem’s filename equivalence rules.

Strict resolution (`--verify-integrity`) returns exit 5 when any selected asset lacks a digest or differs. Successful results report `unchecked`, `digest_unavailable` or `verified` per asset, plus aggregate verification and an observation time. The `assurance` field identifies a registered reference or a sealed release.

## Errors and exits

The peer error type supplies stable machine kinds and exit codes. The CLI formats the error and returns that code: validation/metadata/format errors → 3; missing product,
version, or registered inventory → 4; peer route, lifecycle, permission, and
destination-policy errors → 5; I/O, lock timeout, malformed remote manifest,
and projection failures → 1. Clap argument errors remain 2. New kinds include
`bad_metadata`, `unsupported_format`, `dataset_not_registered`,
`peer_unavailable`, `stale_catalog`, `withdrawn_version`, `integrity_failed`,
and `publication_conflict`.

## Python and STAC adapters

The supported SDK invokes an installed `feam` executable using an argument array
with `--project` and `--format json`; `FEAM_EXECUTABLE` or `Project.open(...,
executable=...)` selects it. It checks `feam.peer.v1`, maps error kinds to typed
exceptions, and never rescans peers. `scan_table` calls
`polars.scan_parquet(paths, glob=False)` and returns the native `LazyFrame`.
Its paths can fail later when `.collect()` runs because peer links, bytes, or
permissions can change after construction.

STAC projects active raster release metadata using STAC 1.1.0 and STAC API 1.0.0. Each product has one collection. Single-asset versions keep their original item IDs. Multi-asset schema 2 versions emit an item for each registered granule or mask, with its native grid, validated WGS84 footprint, bands and scientific period. Legacy v1 records retain their aggregate descriptor. Local file URIs preserve the client's route. Dated observations use `datetime` and periods use `start_datetime` and `end_datetime`.
Collection extents span all active versions, and temporal queries use inclusive
interval overlap with parsed offsets, including open-ended query intervals.

STAC serves metadata without an application login. On a shared node use
`feam --project ROOT stac serve --socket PATH` in a caller-owned private
directory. The socket has mode `0600`. For TCP the core accepts only
`127.0.0.1`, with a configurable port (default 8080). Use TCP only when every
connecting process on the node may receive the metadata. Filesystem permissions
govern opening the returned raster assets. The service exposes
landing, conformance, collections, collection/items, Item Search and deterministic,
revision-bound pagination. A changed peer/revision causes an old cursor to fail
with restart-required rather than leak a withdrawn record. Responses contain
encoded local `file:` URIs preserving client routes plus resolvable identity;
raster bytes are never proxied. The client and service must share the filesystem
view.

This is an intentional CLI break from the earlier authenticated prototype.
`--token-file` is removed and rejected as an unknown argument; clients must stop
sending bearer credentials. Deployments needing access from another node require
a site-controlled transport design. Each request reloads current project routes. [Shared-node notebook example](../feather-mesh/python_sdk/README.md#notebook-raster-discovery-and-windowed-read)

## Validation environment

Rust builds use the pure-Rust `parquet 60.0.0` and `tiff 0.10.3` inspectors.
Fixture generation/integration requires Python 3.11+, `pyarrow`, `rasterio`,
`polars`, and `pystac-client`. See the [fixture generation commands](../feather-mesh/README.md#peer-reader-fixtures) and [SDK verification](../feather-mesh/python_sdk/README.md#install-and-verify-the-sdk). Target-HPC validation additionally requires the
actual shared filesystem, separate producer/consumer identities, and two nodes;
local tests cannot prove that deployment evidence.
