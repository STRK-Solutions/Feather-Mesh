<p align="center"><img src="./imgs/logo.png" width="400" alt="Feather Mesh"></p>

# Feather Mesh

Feather Mesh helps research teams on a shared filesystem publish, discover and reuse versioned datasets. A climate team can publish a table in its own storage. A researcher in another project can query its registered version with Polars and give a colleague the reference, version and digest needed to check the result.

## How a dataset reaches a researcher

1. The provider registers a product, version, scientific metadata and exact asset inventory. Feather Mesh validates it and commits the provider's `serving/manifest.json`.
2. The consumer configures a peer route to that serving directory. The catalog shows published versions visible through that route. Storage permissions and current peer availability govern each new read.
3. The CLI, TUI, Python SDK and STAC interface use the same Rust rules. A notebook can scan registered Parquet files or read a GeoTIFF window directly. Staging copies an explicit version into the researcher's workspace and records a receipt. A workflow lock and run receipt can bind scientific outputs to verified inputs.
4. The legacy SQLite registry supports older standalone commands. It has its own records. Peer discovery takes its authoritative inventory from each provider's manifest.

## Choose a starting point

| Task | Guide |
| --- | --- |
| Read the guides on the participant portal | [Feam documentation](https://feam.613202690.xyz/docs/) opens after sign-in, including when your workspace is stopped. |
| Preview or build the static documentation site | [Documentation site guide](demo_site/README.md) |
| Present Feather Mesh in a browser | [Ottawa climate walkthrough](web_demo/README.md#ottawa-climate-walkthrough) and [dated demo results](docs/ubuntu_web_dev_demo_acceptance.md) |
| Build the CLI or try the TUI | [Rust workspace and commands](feather-mesh/README.md) |
| Use a dataset in a notebook or batch job | [Python SDK and reader examples](feather-mesh/python_sdk/README.md) |
| Understand publication, permissions, versions, and staging | [Peer data-access contract](docs/data_access_contract.md) |
| Download the signed HPC image | [v0.2.0 quickstart and qualification](docs/releases/v0.2.0.md) |
| Install on a cluster or qualify a site | [Apptainer installation and updates](infra/hpc/README.md) and [facility pilot](infra/hpc/PILOT.md) |
| Operate the Ubuntu browser demo | [Operator guide](infra/demo/README.md) and [web service contract](docs/ubuntu_web_dev_demo_contract.md) |
| Contribute to Feather Mesh | [Component ownership and validation](AGENTS.md) |

The [capstone product definition](Feather_Mesh_PDD_Revised.pdf) records the original product framing.
