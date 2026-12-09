# Agent Context

Feather Mesh is an HPC-oriented data catalog and data mesh project. The current implementation lives in `feather-mesh/` as a Rust workspace.

## Primary Implementation

- [mesh_core](feather-mesh/mesh_core/Cargo.toml): shared Rust library for domain types, SQLite setup, repositories, and service workflows.
- [mesh_cli](feather-mesh/mesh_cli/Cargo.toml): `feam` command-line interface built on `mesh_core`.
- [mesh_tui](feather-mesh/mesh_tui/Cargo.toml): optional Ratatui/Crossterm interactive project UI; it calls shared services directly and owns terminal lifecycle/reviews.
- [mesh_agent](feather-mesh/mesh_agent/Cargo.toml): optional provider-neutral router/harness and typed tool schemas; it has no terminal or peer-mutation authority.
- Run Rust commands from `feather-mesh/`.

## Peer Data Access Routing

For peer data access, read the [peer contract](docs/data_access_contract.md). Its confirmed requirements, storage formats and adapter contracts govern. `mesh_core::services::peer_access` owns project config, manifests, inspection, refresh, resolution and staging. Providers explicitly register in `serving/manifest.json`. Python and STAC derive their results from that same authority. SQLite implements a separate legacy workflow.

Use [feam-peer-data-access](.codex/skills/feam-peer-data-access/SKILL.md) for publication/manifests, project/peer resolution, cache refresh, SDK, STAC, and peer staging changes, including adapter-only work. Also use [feam-rust-workflow](.codex/skills/feam-rust-workflow/SKILL.md) for Rust, [feam-cli-contract](.codex/skills/feam-cli-contract/SKILL.md) for CLI/protocol changes, and [feam-agent-context-maintainer](.codex/skills/feam-agent-context-maintainer/SKILL.md) when context or component commands change.

For sealed releases, verified staging, workflow receipts, scientific granules and site recovery, see the [facility pilot](infra/hpc/PILOT.md). Production CLI routing lives in `mesh_cli/src/production.rs` and its services in `mesh_core/src/services/peer_access/`. Run the installed SDK and native reader checks, `python infra/hpc/pilot/qualify.py` with `FEAM_EXECUTABLE` set, and the operator tests below. The site checklist requires separate facility evidence.

## TUI and Agent Harness Routing

Read the [TUI and assistant guide](feather-mesh/README.md#optional-project-tui-and-hosted-assistant) and use the [terminal validation scripts](feather-mesh/scripts/). The TUI owns local confirmation, the agent proposes bounded actions, and core services execute validated workflows. Live router traffic requires explicit opt-in.

The current closed assistant scope is the [harness target](docs/feather_mesh_harness_target.md); [implementation and acceptance](docs/feather_mesh_harness_acceptance.md) separates local checks from hosted browser evidence. Core scientific reads live in `mesh_core::services::scientific`; structured task state in `mesh_agent::session`; local choices in `mesh_tui::workflow`. Run `python scripts/harness_target_walkthrough.py --output /tmp/feam-harness-target.json` from `feather-mesh/` after building its documented drivers and installing native readers.

## Web Demo Routing

The [web contract](docs/ubuntu_web_dev_demo_contract.md) defines service ownership and private IPC. The [acceptance index](docs/ubuntu_web_dev_demo_acceptance.md) records dated Ubuntu, browser and model evidence and outstanding gates. The [participant walkthrough](web_demo/README.md#ottawa-climate-walkthrough) shows the actual discovery/read/stage sequence. [Operator preflight](infra/demo/README.md), [service provisioning](infra/demo/PROVISIONING.md), [browser routing](infra/demo/BROWSER_ACCESS.md) and [site lifecycle](infra/demo/SITE_LIFECYCLE.md) cover their respective operations. Preserve research data and verify a private Mac copy before destructive teardown. Cloud/R2 are shelved.

Run `python infra/demo/scripts/check.py` from the root after installing the locked environment. From `web_demo/`, use the pinned Go version for `go test -race ./...`, `go vet ./...`, and `go build -trimpath ./cmd/...`.

Build the [portal documentation](demo_site/README.md) with `python demo_site/build.py` after installing `demo_site/requirements.txt`. CI validates documentation changes. Developers deploy a successful main build explicitly over SSH.

## Validation

For HPC image releases and cluster updates, follow the [Apptainer runbook](infra/hpc/README.md) and [release workflow](.github/workflows/hpc.yml). Run `python3 -m unittest discover -s infra/hpc/tests -v` from the repository root. Linux registry integration and target-cluster acceptance have separate evidence.

Before finishing Rust changes, run the narrowest useful checks, then broaden as risk increases:

- `cargo fmt -- --check`
- `cargo clippy -- -D warnings`
- `cargo test`

Use `cargo test -p mesh_core` or `cargo test -p mesh_cli` for focused iteration.

Validate every affected surface using the shared peer-access skill. Add concrete commands to guidance and CI when each component is introduced, before declaring its integration complete.

| Surface | Required evidence |
| --- | --- |
| SDK | Documented tests and fresh package installation; native Polars lazy query and subprocess success/error compatibility. |
| STAC | Pinned-schema validation plus real-client tokenless, loopback-only paginated HTTP integration, rejected non-loopback binding, and a known Rasterio window. |
| Inspectors | Tested supported feature configurations, native dependencies, and explicit failure when a required validator is unavailable. |
| HPC | Actual target-filesystem, separate-identity and multi-node cache evidence, recorded separately from local automation. |

Report missing tools/dependencies and unexecuted checks explicitly. Skipped required tests and static STAC JSON cannot prove missing runtime behavior. If the cluster is unavailable, leave HPC acceptance pending and continue independent implementation.

## CLI Contract

The user-facing command is `feam`. The package and binary crate are still named `mesh_cli`.

Implemented commands:

- `init`
- `serve`
- `search`
- `show`
- `consume`
- `lineage`
- `validate-metadata`
- `teams`
- `products`
- `refresh`
- `cache`
- `resolve`
- `withdraw`
- `release`
- `recover-stage`
- `workflow`
- `stac`
- `tui`

`tui` is an optional feature, always requires `--project ROOT`, and never uses legacy `registry.db`.

Stable exit codes are documented in the [workspace README](feather-mesh/README.md#exit-codes) and tested in [CLI workflow tests](feather-mesh/mesh_cli/tests/cli_workflow_tests.rs).

## Engineering Rules

| Owner | Responsibility |
| --- | --- |
| mesh_cli | CLI parsing, terminal output, process exit behavior, and user-facing formatting. |
| mesh_tui | Interactive rendering, local input, review confirmation, and terminal restoration; never peer business rules. |
| mesh_agent | Router/config translation, bounded agent loop, and provider-facing tool validation; never confirmation or direct mutation. |
| mesh_core::services | Shared business workflows, publication, validation, and resolution; SDK/HTTP adapters call these rules. |
| mesh_core::repositories | SQL and row mapping. |
| mesh_core shared types | Reusable DTOs and domain errors; adapters translate them without duplicating visibility rules. |

- Add or update tests for CLI behavior, service behavior, validation, persistence, or exit-code changes.
