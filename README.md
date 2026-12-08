<p align="center">
    <img src="./imgs/logo.png" width="400">
</p>

# Feather Mesh

This STRK-Solutions repository contains the capstone work for Feather Mesh, an HPC-oriented data catalog / data mesh project. The repo includes the Rust workspace for the Feather Mesh implementation, supporting diagrams, and project documentation.

**Deploying on HPC?** The v0.2.0 quickstart gives the signed Linux amd64 image, its checksum and public key, a runnable scientific smoke test, and the upgrade and rollback procedure. [Signed image quickstart](docs/releases/v0.2.0.md)

New to the project? Start with [`map.md`](map.md). It explains the architecture,
important terminology, document authority, and useful code entry points. The map
is a personal orientation guide, not an implementation contract.

For agent-specific repository guidance, use [`AGENTS.md`](/AGENTS.md). Keep that file concise and focused on durable project context, crate boundaries, and validation rules.

For peer data access, start with the [requirements](docs/data_access.md), the settled
[contract](docs/data_access_contract.md), and the
[HPC acceptance checklist](docs/data_access_hpc_checklist.md). Source and tests
establish implemented behavior; target-HPC acceptance remains separate.

The [FEAM documentation site](demo_site/README.md) contains a concise product
overview and agent guidance. CI builds it as a downloadable artifact.

## Repository Overview

### `feather-mesh/`

Contains the Rust workspace for Feather Mesh, the HPC-native middleware layer for publishing, discovering, and consuming reusable data products. This area holds the main systems-oriented implementation work.

Key parts of this directory include:

- `mesh_core/` for the shared Rust library and core domain logic
- `mesh_cli/` for the command-line interface built on top of the core library
- `mesh_tui/` for the optional interactive terminal application
- `mesh_agent/` for the optional bounded, provider-neutral assistant harness
- `python_sdk/` for the supported Python adapter used by notebook and batch jobs

See [`feather-mesh/README.md`](/feather-mesh/README.md) for workspace layout, crate boundary notes, build guidance, and the `cargo test` command.

### `imgs/`

Holds image assets used by the documentation and project branding, including the Feather Mesh logo files referenced by README content.

### `.github/`

Contains CI for Rust, optional feature combinations, Python/Polars/Rasterio/STAC
integration, terminal workflows, and structural agent-context checks.

For sealed releases, workflow locks, the Snakemake example and provider recovery, see the [scientific HPC pilot](infra/hpc/PILOT.md).

For HPC installation, follow the [Apptainer release and cluster update runbook](infra/hpc/README.md).
It covers signed SIF publication to GHCR, compute-node validation, shared images, and rollback.

### `.codex/skills/`

Contains the repository's task-specific AI-SDLC guidance. These skills route
Rust, CLI, peer-access, and context-maintenance work to the correct contracts,
owners, tests, and validation commands.

### `Feather_Mesh_PDD_Revised.pdf`

The product definition document, outlining an in-depth overview of the Feather Mesh product.

## Where To Go Next

- If you want the Rust implementation, start in [`feather-mesh/README.md`](/feather-mesh/README.md).
- If this is your first time in the project, follow [`map.md`](map.md).
- If you are investigating peer manifests, direct reads, staging, Python, or
  STAC, read the [peer data-access contract](docs/data_access_contract.md).
- If you are investigating the TUI or hosted assistant, read the
  [TUI and agent-harness design](docs/tui_agent_harness_design.md) and use the
  validation scripts in [`feather-mesh/scripts/`](feather-mesh/scripts/).
- For the design of the Ubuntu browser demo, see [Ubuntu web demo environment](docs/ubuntu_web_dev_demo_design.md).
- To implement that demo, follow the [agent-ready development workplan](docs/ubuntu_web_dev_demo_workplan.md), with checkable tasks, Mac versus Ubuntu responsibilities, and separate deployment/acceptance gates.
- For demo operations, see the [web contracts and validation](web_demo/README.md), [operator preflight tools](infra/demo/README.md), and [Ubuntu deployment and acceptance record](docs/ubuntu_web_dev_demo_acceptance.md).
- To preview or build the static documentation site locally, follow the [site README](demo_site/README.md).
- If you want architecture context, browse `Feather_Mesh_PDD_Revised.pdf`,
  [`map.md`](map.md), and [`feather-mesh/README.md`](/feather-mesh/README.md).
