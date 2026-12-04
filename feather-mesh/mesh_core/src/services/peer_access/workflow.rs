//! Portable workflow inputs and receipts of application-reported completed reads.
use super::*;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct InputSpec {
    pub reference: String,
    pub version: String,
    #[serde(default)]
    pub assets: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LockedInput {
    pub reference: String,
    pub version: String,
    pub release_digest: String,
    pub assets: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkflowLock {
    pub schema_version: u32,
    pub inputs: Vec<LockedInput>,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InputCheck {
    #[default]
    ApplicationReported,
    SealedDescriptor,
    FullHash,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RunEvidence {
    pub run_id: String,
    pub workflow_revision: String,
    #[serde(default)]
    pub input_check: InputCheck,
    pub environment: String,
    /// Only inputs for which the workflow reports a completed reader operation.
    pub observed: Vec<LockedInput>,
    #[serde(default)]
    pub output_release: Option<InputSpec>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunReceipt {
    pub schema_version: u32,
    pub lock_digest: String,
    pub run: RunEvidence,
    pub output_release: Option<LockedInput>,
    pub output_file_sha256: Option<String>,
    pub recorded_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_by_uid: Option<u32>,
}

fn select(
    project: &Project,
    spec: &InputSpec,
    verify: bool,
) -> PeerResult<(LockedInput, Vec<ResolvedAsset>)> {
    let ids: Vec<_> = spec.assets.iter().map(String::as_str).collect();
    let selected = resolve_inventory(
        project,
        &spec.reference,
        &spec.version,
        (!ids.is_empty()).then_some(ids.as_slice()),
        verify,
    )?;
    let seal = selected
        .sealed
        .ok_or_else(|| validation("input", "reproducible workflows require a sealed release"))?;
    let assets = selected.assets;
    let mut hashes = BTreeMap::new();
    for asset in &assets {
        let hash = asset
            .sha256
            .clone()
            .ok_or_else(|| PeerError::Integrity("sealed asset has no digest".into()))?;
        if hashes.insert(asset.id.clone(), hash).is_some() {
            return Err(validation("assets", "duplicate asset selection"));
        }
    }
    Ok((
        LockedInput {
            reference: spec.reference.clone(),
            version: spec.version.clone(),
            release_digest: seal.digest,
            assets: hashes,
        },
        assets,
    ))
}

pub fn lock_inputs(project: &Project, inputs: &[InputSpec]) -> PeerResult<WorkflowLock> {
    if inputs.is_empty() {
        return Err(validation("inputs", "at least one input is required"));
    }
    let mut seen = BTreeSet::new();
    let mut locked = Vec::new();
    for spec in inputs {
        if !seen.insert((&spec.reference, &spec.version)) {
            return Err(validation("inputs", "duplicate input version"));
        }
        locked.push(select(project, spec, false)?.0);
    }
    Ok(WorkflowLock {
        schema_version: 1,
        inputs: locked,
    })
}

fn check_lock(lock: &WorkflowLock) -> PeerResult<()> {
    let mut seen = BTreeSet::new();
    if lock.schema_version != 1
        || lock.inputs.is_empty()
        || lock
            .inputs
            .iter()
            .any(|i| i.assets.is_empty() || !seen.insert((&i.reference, &i.version)))
    {
        return Err(validation(
            "lockfile",
            "unsupported, empty or duplicate inputs",
        ));
    }
    Ok(())
}

fn reopen(
    project: &Project,
    pin: &LockedInput,
    verify_integrity: bool,
) -> PeerResult<Vec<ResolvedAsset>> {
    let spec = InputSpec {
        reference: pin.reference.clone(),
        version: pin.version.clone(),
        assets: pin.assets.keys().cloned().collect(),
    };
    let (actual, assets) = select(project, &spec, verify_integrity)?;
    if actual != *pin {
        return Err(PeerError::Integrity(
            "workflow input differs from its lockfile".into(),
        ));
    }
    Ok(assets)
}

pub fn resolve_locked_selection(
    project: &Project,
    lock: &WorkflowLock,
    spec: &InputSpec,
    verify_integrity: bool,
) -> PeerResult<serde_json::Value> {
    check_lock(lock)?;
    let mut pin = lock
        .inputs
        .iter()
        .find(|p| p.reference == spec.reference && p.version == spec.version)
        .cloned()
        .ok_or_else(|| validation("input", "release is absent from lockfile"))?;
    if !spec.assets.is_empty() {
        let ids: BTreeSet<_> = spec.assets.iter().collect();
        if ids.len() != spec.assets.len() || ids.iter().any(|id| !pin.assets.contains_key(*id)) {
            return Err(validation("assets", "duplicate or unlocked asset"));
        }
        pin.assets.retain(|id, _| ids.contains(id));
    }
    let assets = reopen(project, &pin, verify_integrity)?;
    Ok(serde_json::json!({"protocol":PEER_PROTOCOL_VERSION,"input":pin,"assets":assets}))
}

pub fn resolve_lock(
    project: &Project,
    lock: &WorkflowLock,
    verify_integrity: bool,
) -> PeerResult<serde_json::Value> {
    check_lock(lock)?;
    let mut inputs = Vec::new();
    for pin in &lock.inputs {
        inputs
            .push(serde_json::json!({"input":pin,"assets":reopen(project,pin,verify_integrity)?}));
    }
    Ok(serde_json::json!({"protocol":PEER_PROTOCOL_VERSION,"inputs":inputs}))
}

pub fn read_document<T: serde::de::DeserializeOwned>(path: &Path) -> PeerResult<T> {
    Ok(serde_json::from_slice(&read_bounded(
        path,
        MAX_MANIFEST_BYTES,
    )?)?)
}

pub fn write_document_new<T: Serialize>(path: &Path, value: &T) -> PeerResult<()> {
    write_document_mode(path, value, 0o600)
}

fn write_document_mode<T: Serialize>(path: &Path, value: &T, mode: u32) -> PeerResult<()> {
    let path = absolute_path(path)?;
    let parent = path
        .parent()
        .ok_or_else(|| validation("file", "missing parent"))?;
    let bytes = serde_json::to_vec_pretty(value)?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(validation("file", "document exceeds size limit"));
    }
    let tmp = parent.join(format!(
        ".feam-doc-{}-{}",
        std::process::id(),
        unique_nonce()
    ));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&tmp)?;
    let result = (|| -> PeerResult<()> {
        f.write_all(&bytes)?;
        f.sync_all()?;
        fs::hard_link(&tmp, &path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                PeerError::Conflict("document already exists".into())
            } else {
                e.into()
            }
        })?;
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    result
}

fn run_dir(project: &Project, store: Option<&Path>) -> PeerResult<PathBuf> {
    let dir = store
        .map(Path::to_path_buf)
        .unwrap_or_else(|| project.root().join(".feam/runs"));
    if store.is_none() {
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.into()),
        }
    }
    let meta = fs::symlink_metadata(&dir)?;
    if !meta.is_dir()
        || (store.is_none()
            && (meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0))
    {
        return Err(PeerError::Policy(
            "run receipt store must be a directory and the default store must be private".into(),
        ));
    }
    Ok(dir)
}

fn verify_observation(project: &Project, observed: &LockedInput) -> PeerResult<()> {
    // Recording a completed read is allowed after withdrawal. Check the
    // current metadata grant and immutable inventory without reopening bytes.
    let (namespace, _) = parse_reference(&observed.reference)?;
    let record = releases::registered_version(project, &observed.reference, &observed.version)?;
    releases::check_descriptor(&namespace, &record)?;
    let registered: BTreeMap<_, _> = record
        .assets
        .iter()
        .filter_map(|a| a.sha256.as_ref().map(|h| (&a.id, h)))
        .collect();
    if record.sealed.as_ref().map(|s| &s.digest) != Some(&observed.release_digest)
        || observed
            .assets
            .iter()
            .any(|(id, h)| registered.get(id).copied() != Some(h))
    {
        return Err(PeerError::Integrity(
            "recorded input differs from the provider's sealed inventory".into(),
        ));
    }
    Ok(())
}

pub fn record_run(
    project: &Project,
    lock: &WorkflowLock,
    run: RunEvidence,
    output_file: Option<&Path>,
    store: Option<&Path>,
) -> PeerResult<RunReceipt> {
    check_lock(lock)?;
    validate_token("run_id", &run.run_id)?;
    non_blank("workflow_revision", &run.workflow_revision)?;
    non_blank("environment", &run.environment)?;
    if run.observed.is_empty() || (output_file.is_none() && run.output_release.is_none()) {
        return Err(validation(
            "run",
            "completed reads and an output are required",
        ));
    }
    let mut seen = BTreeSet::new();
    for observed in &run.observed {
        if observed.assets.is_empty() || !seen.insert((&observed.reference, &observed.version)) {
            return Err(validation("observed", "empty or repeated input"));
        }
        let pin = lock
            .inputs
            .iter()
            .find(|p| p.reference == observed.reference && p.version == observed.version)
            .ok_or_else(|| validation("observed", "input missing from lockfile"))?;
        if pin.release_digest != observed.release_digest
            || observed
                .assets
                .iter()
                .any(|(id, h)| pin.assets.get(id) != Some(h))
        {
            return Err(PeerError::Integrity(
                "observed assets differ from the lockfile".into(),
            ));
        }
        verify_observation(project, observed)?;
    }
    let output_release = run
        .output_release
        .as_ref()
        .map(|s| select(project, s, true).map(|v| v.0))
        .transpose()?;
    let output_file_sha256 = output_file.map(sha256_file).transpose()?;
    let dir = run_dir(project, store)?;
    if store.is_none() {
        File::open(project.root().join(".feam"))?.sync_all()?;
    }
    let dest = dir.join(format!("{}.json", run.run_id));
    let receipt = RunReceipt {
        schema_version: 1,
        lock_digest: hex_digest(&serde_json::to_vec(lock)?),
        run,
        output_release,
        output_file_sha256,
        recorded_at: Utc::now().to_rfc3339(),
        recorded_by_uid: Some(unsafe { libc::geteuid() }),
    };
    // A site-selected store may grant its group read access, subject to umask
    // and the directory ACL. Private per-project receipts remain owner-only.
    match write_document_mode(&dest, &receipt, if store.is_some() { 0o640 } else { 0o600 }) {
        Ok(()) => Ok(receipt),
        Err(PeerError::Conflict(_)) => {
            if !fs::symlink_metadata(&dest)?.is_file() {
                return Err(PeerError::Policy("invalid receipt destination".into()));
            }
            let previous: RunReceipt = read_document(&dest)?;
            if previous.schema_version == 1
                && previous.recorded_by_uid == receipt.recorded_by_uid
                && previous.lock_digest == receipt.lock_digest
                && previous.run == receipt.run
                && previous.output_release == receipt.output_release
                && previous.output_file_sha256 == receipt.output_file_sha256
            {
                Ok(previous)
            } else {
                Err(PeerError::Conflict(
                    "run ID has different recorded evidence".into(),
                ))
            }
        }
        Err(e) => Err(e),
    }
}

pub fn affected_runs(
    project: &Project,
    reference: &str,
    version: &str,
    store: Option<&Path>,
) -> PeerResult<Vec<String>> {
    // Check the current route even for a tombstoned release. The report only
    // exposes matching run IDs from receipts readable by this principal.
    let record = releases::registered_version(project, reference, version)?;
    let (namespace, _) = parse_reference(reference)?;
    releases::check_descriptor(&namespace, &record)?;
    let Some(seal) = record.sealed else {
        return Ok(Vec::new());
    };
    let mut ids = Vec::new();
    for entry in fs::read_dir(run_dir(project, store)?)? {
        let entry = entry?;
        if entry.file_type()?.is_file() && entry.path().extension().is_some_and(|v| v == "json") {
            let receipt: RunReceipt = match read_document(&entry.path()) {
                Err(PeerError::Io(e)) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    continue;
                }
                other => other?,
            };
            if receipt.schema_version != 1 {
                return Err(validation("receipt", "unsupported run receipt version"));
            }
            if receipt.run.observed.iter().any(|p| {
                p.reference == reference && p.version == version && p.release_digest == seal.digest
            }) {
                ids.push(receipt.run.run_id);
            }
        }
    }
    ids.sort();
    Ok(ids)
}
