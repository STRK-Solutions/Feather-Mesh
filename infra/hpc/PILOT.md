# Qualify a scientific release at one facility

The local pilot creates both projects and all input files. Facility paths, accounts and an allocation can be supplied later. Use a new run directory for every independent run. A lockfile contains release identities, asset IDs and digests, so it can travel with workflow code.

The signed Linux image includes the CLI, SDK, native readers and qualification script. To run it directly on a Linux x86-64 host, follow the [v0.2.0 image quickstart](../../docs/releases/v0.2.0.md).

## Run the example locally

Run these commands from the repository root with Python 3.11 or later. The example uses native Polars and Rasterio readers, a partitioned Parquet fixture, and an Ottawa-area synthetic GeoTIFF.

```bash
(cd feather-mesh && cargo build --locked -p mesh_cli)
export FEAM_EXECUTABLE="$PWD/feather-mesh/target/debug/mesh_cli"
python -m pip install './feather-mesh/python_sdk[test]' 'snakemake==9.27.2'
python infra/hpc/pilot/qualify.py
run_dir=$(mktemp -d)
python infra/hpc/pilot/fixture.py --root "$run_dir"
snakemake --cores 1 --snakefile "$PWD/infra/hpc/pilot/Snakefile" \
  --directory "$run_dir" --config analysis="$run_dir/analysis.json"
```

The analysis defaults to full hashing. For a protected sealed store, the site can set `"verify_integrity": false` in the analysis config to use descriptor checks before native reads. The receipt records which check the workflow used.

The original filtered result is three rows with sum 39 and the window contains pixels `[[7, 8]]`. After an unrelated publication, replaying the original lock reproduces its output digest. A correction changes the sum to 139. Qualification identifies the original and replay runs, verifies withdrawal, and checks an isolated restore against the latest grant and withdrawal checkpoint. Synthetic runs use one OS identity.

## Promote and consume site inputs

1. Record the approved filesystem, metadata audience, group, steward, publisher accounts, promotion UID, retention policy and project roots. Keep each provider manifest within a single disclosure audience. Put private source drafts in a restricted directory under the serving root. The promotion identity owns the real serving root, manifest and protected generation store. Readers need traverse/read grants. Configure a setgid serving directory or the site's equivalent to select the reader group. Apply facility ACLs to every route to these bytes.
2. Install the CLI and SDK pair for producers and consumers, then run `feam --project "$project" release capabilities`. For a facility-managed consumer project, set `schema_version = 2` in `.feam/project.toml` and configure `promotion_uid` in each relevant `[[peers]]` entry. Protect this config and its route parents from changes by unapproved accounts. A 0.1 reader encountering a v2 provider can report an unknown manifest field such as `sealed`. Upgrade the reader before exposing that provider. Assign separate namespaces to data whose names, counts or footprints have different audiences.
3. The steward supplies the raster window, band and expected pixels, table query and expected result, and the scientific period, nodata, units and quality evidence. The producer supplies the registered input inventory. The operator runs `release init-store` under the promotion account. Keep prepared metadata, candidate digests and output files in an approved project area.

```bash
feam --project "$provider" release init-store
feam --project "$provider" --format json release prepare --metadata "$draft"
feam --project "$provider" --format json release review --metadata "$draft" --from "$previous_version"
feam --project "$provider" --format json release promote --metadata "$draft" \
  --digest "$reviewed_sha256" --request-id "$opaque_request_id" --expected-revision "$reviewed_parent"
feam --project "$provider" --format json release reconcile --request-id "$opaque_request_id"
feam --project "$consumer" workflow lock --inputs "$inputs_json" --out "$lock"
feam --project "$consumer" workflow resolve --lock "$lock"
```

Use `review` when a previous version exists. A parent conflict requires another review. Retry a lost acknowledgement using the original request ID and metadata, or use `reconcile` to finish and return a committed request without the source draft. A changed request under an existing ID is a conflict. Private, uncommitted generations carry no published status.

The inputs file is a JSON array of objects with `reference`, `version`, and an optional `assets` array of exact IDs. The generated `analysis.json` in the local example is the configuration template. Replace its project, lock, run ID, workflow revision, environment/image digest, query and expected values. Each team supplies its own granted project root. Jobs can use a pre-provisioned receipt directory via `receipt_store`. Its membership must be authorized for all inputs described by its receipts. Default receipts are private to the job project.

4. Use the facility's scheduler to allocate two distinct nodes and its supported job launcher. Set `FEAM_CACHE_DIR` to a private directory on each node's local scratch. Pin the SIF digest before submission. For an external Snakemake engine, use a JSON or YAML Snakemake config with `analysis`, optional `result` and `receipt`, and a `runtime` argument array. For Apptainer this array begins with `apptainer exec --contain --cleanenv`, followed by explicit site-approved binds, the pinned SIF and `python`. Set `script` to `/opt/feam/pilot/analysis.py`. Make config, lock and input paths visible read-only. Mount writable result/receipt locations separately.
5. Run the pinned workflow as the independent consumer on both nodes before and after an unrelated publication. Compare both `lock_digest` and output SHA-256. Publish the correction as a new version. Run it under a distinct ID, compare science and use `workflow impact REFERENCE --version VERSION [--store DIR]`. Withdraw the old version and confirm the next resolve refuses it. Previously staged files, open handles and direct POSIX reads have their own facility retention and access policy.
6. Run the denied identity against the configured route, CLI, receipt store, shared-node metadata socket and native paths. Record outcomes in an approved evidence store. Unauthorized discovery must reveal no restricted names, counts, footprint, lineage or receipts. On a shared node use `feam --project "$consumer" stac serve --socket "$private_dir/catalog.sock"` inside a caller-owned 0700 directory. For example, `curl --unix-socket "$private_dir/catalog.sock" http://localhost/search` uses that endpoint. On termination discard the job-private socket directory.
7. Exercise simultaneous publishers, readers, termination at copy/commit, site quota exhaustion and recovery on scratch allocations. Recover a staged destination with `feam --project "$consumer" recover-stage --out "$destination"`. Record the mount's directory locking, hard link, exclusive rename and file/directory fsync behavior. The sibling staging intent is the authoritative recovery record while installation is in progress. Consumers of a staged generation must wait for command success or recovery.
8. With the steward's approved native input paths in a local JSON file of the form `{"table":["/path/to/shard"],"raster":"/path/to/tile"}`, run the benchmark below on each node. It checks the scientific result before accepting each reader measurement.

```bash
python infra/hpc/pilot/benchmark.py "$analysis_json" --native-paths "$approved_native_paths" \
  --jobs 1 8 32 --repeat 5 > "$measurement_json"
```

The report gives metadata and full-hash resolve latency separately for empty and prefilled FEAM caches, plus reader wall time, resolver time and peak process RSS. Linux reports reader syscall and byte counters. Record OS/filesystem cache state independently, using facility-supported instrumentation. Collect manifest I/O, lock waiting, publish throughput, representative data sizes, staging cost and node types with site tools. Agree thresholds from this baseline before changing the manifest layout. The roadmap proposes p95 under one second for metadata resolution at 32 jobs and under 10% added wall time for workloads longer than ten seconds.

## Recover a provider and its access policy

Use a quiescent, reconciled provider or a site snapshot. The site grant export must have a monotonic integer `generation` and a `grants` field containing the site's canonical namespace, role and group assignments. Increment the generation for every change. Take a checkpoint after every grant or release lifecycle change before marking the recovery point current. Protect the latest checkpoint **and its SHA-256** in an independently controlled location outside the provider backup. Keep snapshot backups and grant exports under the approved retention policy.

```bash
python3 infra/hpc/recovery.py checkpoint --serving "$serving" --grants "$current_grants" \
  --access-model linux-posix-acl --out "$new_witness" --previous "$prior_witness" "$prior_trusted_sha"
python3 infra/hpc/recovery.py restore --serving "$snapshot_serving" --grants "$snapshot_grants" \
  --witness "$latest_witness" --expected-sha256 "$independently_recorded_sha" --out "$quarantine/new"
python3 infra/hpc/recovery.py verify --serving "$quarantine/new/serving" --grants "$fresh_site_grant_export" \
  --witness "$latest_witness" --expected-sha256 "$independently_recorded_sha"
```

For the first checkpoint omit `--previous`. Use an operator-owned 0700 quarantine parent and a fresh destination. The tool copies registered files, the manifest, grants and access metadata. It validates the revision, withdrawals, grant generation and digest, asset hashes, numerical owners/groups, modes and Linux POSIX ACLs. Mode-only checks are available for a mode-only filesystem. It requires real directories and ordinary files in the captured inventory. Sites using other ACL models or internal symlinks need their native snapshot/restore qualification. A failed restore stays isolated for diagnosis.

Restore the IAM/group policy and project route configuration through the facility's own administration system, export its effective grants again, and run `verify`. Restore private workflow receipt stores separately with their own ACLs. Rebuild the advisory cache with `feam --project "$consumer" refresh`. Check the allowed and denied identities again before pointing consumer routes to restored storage. Record recovery time, recovery point, rollback result and operator sign-off.

Set `FEAM_AUDIT=syslog` for optional local authpriv events for managed resolves, sealed promotions, staging and committed withdrawals. The site controls forwarding, access and retention. Events include operation, outcome, effective UID and the digest/request ID when available. Raw filesystem reads and external grant changes require facility instrumentation. The acceptance record tracks the six target-site checks. [HPC acceptance checklist](#facility-acceptance-checklist)

## Facility acceptance checklist

| Check | Required evidence | Status |
| --- | --- | --- |
| Separate identities | Producer publishes; allowed consumer resolves/reads and denied consumer fails for the configured peer route. Record uid/group and ACL/mount policy. | Pending: target identities unavailable locally |
| Manifest atomicity | Concurrent provider publishes and readers repeatedly refresh/resolve on the target mount. Preserve complete old/new JSON records only; record filesystem/lock behavior. | Pending: target filesystem unavailable locally |
| Multi-node cache | Two allocated nodes refresh/read the same project; show cache paths are host/process-local and no SQLite WAL cache is shared. | Pending: multi-node allocation unavailable locally |
| Lifecycle | Remove/retarget a peer link and withdraw a version while discovery and STAC pagination run. New access must fail; already-open library handles are documented as non-revocable. | Pending: target filesystem unavailable locally |
| Read performance | Record Rasterio window size/block layout/CRS/nodata and Polars fixed-shard query timing/memory allocation for representative data. | Pending: representative HPC data unavailable locally |
| Staging recovery | Exercise source/output aliases, overlap, failed overwrite, and receipt-write failure on disposable target-mount fixtures; verify prior destinations/provider bytes. | Pending: target filesystem unavailable locally |


Record the pinned image digest, node and job IDs, mount type, ACL model, operator and date for each result. Local macOS, Linux CI, signed publication and the image canary each have their own evidence. A site steward supplies the observations above. [Signed release and qualification results](../../docs/releases/v0.2.0.md)
