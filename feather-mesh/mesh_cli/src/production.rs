use clap::Subcommand;
use mesh_core::peer::{self, PeerResult, Project};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Debug, Subcommand)]
pub(super) enum Release {
    /// Report the release formats and assurance modes this executable supports.
    Capabilities,
    /// Initialize the provider's store under the site's promotion account.
    InitStore,
    /// Inspect an exact candidate before approving its digest.
    Prepare {
        #[arg(long)]
        metadata: PathBuf,
    },
    /// Compare a private candidate with an existing release before approval.
    Review {
        #[arg(long)]
        metadata: PathBuf,
        #[arg(long)]
        from: String,
    },
    /// Seal and commit the reviewed candidate. Retry with the same request ID.
    Promote {
        #[arg(long)]
        metadata: PathBuf,
        #[arg(long)]
        digest: String,
        #[arg(long)]
        request_id: String,
        #[arg(long)]
        expected_revision: u64,
    },
    /// Recover a committed promotion after a lost acknowledgement.
    Reconcile {
        #[arg(long)]
        request_id: String,
    },
    /// Show the scientific and asset changes between two registered versions.
    Diff {
        reference: String,
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: String,
    },
}
impl Release {
    pub(super) fn run(self, p: &Project) -> PeerResult<Value> {
        Ok(match self {
            Self::Capabilities => json!({"protocol":peer::PEER_PROTOCOL_VERSION,
                "manifest_versions":[1,2],"project_versions":[1,2],"lock_versions":[1],
                "assurance":["registered_reference","sealed_release"],"release_digest":"feam.release.v1",
                "footprint_crs":["EPSG:4326","EPSG:3857"]}),
            Self::InitStore => {
                json!({"protocol":peer::PEER_PROTOCOL_VERSION,"store":peer::init_release_store(p)?})
            }
            Self::Prepare { metadata } => serde_json::to_value(peer::prepare_release(
                p,
                &peer::read_publication_request(metadata)?,
            )?)?,
            Self::Review { metadata, from } => {
                peer::candidate_diff(p, &peer::read_publication_request(metadata)?, &from)?
            }
            Self::Promote {
                metadata,
                digest,
                request_id,
                expected_revision,
            } => json!({"protocol":peer::PEER_PROTOCOL_VERSION,
                "release":peer::promote_release(p,&peer::read_publication_request(metadata)?,&digest,&request_id,expected_revision)?}),
            Self::Reconcile { request_id } => {
                json!({"protocol":peer::PEER_PROTOCOL_VERSION,"release":peer::reconcile_release(p,&request_id)?})
            }
            Self::Diff {
                reference,
                from,
                to,
            } => peer::scientific_diff(p, &reference, &from, &to)?,
        })
    }
}
#[derive(Debug, Subcommand)]
pub(super) enum Workflow {
    /// Write a portable lockfile for an explicit JSON array of input selections.
    Lock {
        #[arg(long)]
        inputs: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Reopen locked inputs under this job's current filesystem grants.
    Resolve {
        /// Check the current seal, inventory, protection and sizes without hashing entire assets.
        #[arg(long)]
        metadata_only: bool,
        #[arg(long)]
        lock: PathBuf,
        #[arg(long, requires = "version")]
        reference: Option<String>,
        #[arg(long, requires = "reference")]
        version: Option<String>,
        #[arg(long = "asset", requires = "reference")]
        assets: Vec<String>,
    },
    /// Record a completed workflow and its observed inputs.
    Record {
        #[arg(long)]
        lock: PathBuf,
        #[arg(long)]
        evidence: PathBuf,
        #[arg(long)]
        output_file: Option<PathBuf>,
        #[arg(long)]
        store: Option<PathBuf>,
    },
    /// List visible runs which reported consuming this release.
    Impact {
        reference: String,
        #[arg(long)]
        version: String,
        #[arg(long)]
        store: Option<PathBuf>,
    },
}
impl Workflow {
    pub(super) fn run(self, p: &Project) -> PeerResult<Value> {
        Ok(match self {
            Self::Lock { inputs, out } => {
                let specs: Vec<peer::InputSpec> = peer::read_document(&inputs)?;
                let lock = peer::lock_inputs(p, &specs)?;
                peer::write_document_new(&out, &lock)?;
                json!({"protocol":peer::PEER_PROTOCOL_VERSION,"lock":lock,"path":out})
            }
            Self::Resolve {
                metadata_only,
                lock,
                reference,
                version,
                assets,
            } => {
                let lock = peer::read_document(&lock)?;
                match (reference, version) {
                    (Some(reference), Some(version)) => peer::resolve_locked_selection(
                        p,
                        &lock,
                        &peer::InputSpec {
                            reference,
                            version,
                            assets,
                        },
                        !metadata_only,
                    )?,
                    _ => peer::resolve_lock(p, &lock, !metadata_only)?,
                }
            }
            Self::Record {
                lock,
                evidence,
                output_file,
                store,
            } => {
                let receipt = peer::record_run(
                    p,
                    &peer::read_document(&lock)?,
                    peer::read_document(&evidence)?,
                    output_file.as_deref(),
                    store.as_deref(),
                )?;
                json!({"protocol":peer::PEER_PROTOCOL_VERSION,"receipt":receipt})
            }
            Self::Impact {
                reference,
                version,
                store,
            } => {
                json!({"protocol":peer::PEER_PROTOCOL_VERSION,"runs":peer::affected_runs(p,&reference,&version,store.as_deref())?})
            }
        })
    }
}
