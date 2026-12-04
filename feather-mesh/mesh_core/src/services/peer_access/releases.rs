//! The provider manifest remains the only publication authority. Immutable
//! objects may be present before their records become visible.
use super::*;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

const STORE: &str = ".feam-releases";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealedRelease {
    pub promotion_uid: u32,
    pub digest: String,
    pub request_id: String,
    pub request_digest: String,
    pub published_revision: u64,
    pub upstream: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub struct ReleaseCandidate {
    pub protocol: String,
    pub reference: String,
    pub version: String,
    pub digest: String,
    pub parent_revision: u64,
    pub upstream: BTreeMap<String, String>,
    pub candidate: PublishedVersion,
}

fn descriptor_digest(
    namespace: &str,
    record: &PublishedVersion,
    upstream: &BTreeMap<String, String>,
) -> PeerResult<String> {
    let mut immutable = serde_json::to_value(record)?;
    let fields = immutable.as_object_mut().expect("version object");
    for key in [
        "sealed",
        "lifecycle",
        "published_at",
        "withdrawn_at",
        "withdrawal_reason",
        "withdrawn_revision",
        "withdrawn_by_uid",
    ] {
        fields.remove(key);
    }
    for asset in fields["assets"].as_array_mut().expect("asset array") {
        asset.as_object_mut().expect("asset object").remove("path");
    }
    Ok(hex_digest(&serde_json::to_vec(&(
        "feam.release.v1",
        namespace,
        immutable,
        upstream,
    ))?))
}

pub(super) fn check_descriptor(namespace: &str, version: &PublishedVersion) -> PeerResult<()> {
    let Some(seal) = &version.sealed else {
        return Ok(());
    };
    if descriptor_digest(namespace, version, &seal.upstream)? != seal.digest
        || version.assets.iter().any(|a| {
            a.sha256.is_none() || a.path != Path::new(STORE).join(&seal.digest).join(&a.id)
        })
    {
        return Err(PeerError::Integrity(
            "sealed release descriptor does not match its inventory".into(),
        ));
    }
    Ok(())
}

pub(super) fn check_owner(path: &Path, uid: u32, immutable: bool) -> PeerResult<()> {
    let meta = fs::symlink_metadata(path)?;
    let mask = if immutable { 0o222 } else { 0o022 };
    if !meta.is_dir() || meta.uid() != uid || meta.mode() & mask != 0 {
        return Err(PeerError::Policy(
            "provider storage ownership or write permissions changed".into(),
        ));
    }
    Ok(())
}

pub(super) fn check_authority(root: &Path, uid: u32) -> PeerResult<()> {
    check_owner(root, uid, false)?;
    match fs::symlink_metadata(root.join("manifest.json")) {
        Ok(m) if m.is_file() && m.uid() == uid && m.mode() & 0o022 == 0 && m.nlink() == 1 => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err(PeerError::Policy(
            "provider manifest must be controlled by the promotion account".into(),
        )),
    }
}

pub(super) fn check_storage(root: &Path, record: &PublishedVersion) -> PeerResult<()> {
    let Some(seal) = &record.sealed else {
        return Ok(());
    };
    check_authority(root, seal.promotion_uid)?;
    let store = root.join(STORE);
    check_owner(&store, seal.promotion_uid, false)?;
    check_owner(&store.join(&seal.digest), seal.promotion_uid, true)?;
    for a in &record.assets {
        let meta = fs::symlink_metadata(root.join(&a.path))?;
        if !meta.is_file()
            || meta.uid() != seal.promotion_uid
            || meta.mode() & 0o222 != 0
            || meta.nlink() != 1
        {
            return Err(PeerError::Policy(
                "sealed file is no longer protected".into(),
            ));
        }
    }
    Ok(())
}
fn protected_owner(path: &Path) -> PeerResult<()> {
    let meta = fs::symlink_metadata(path)?;
    // geteuid has no arguments or memory preconditions.
    let uid = unsafe { libc::geteuid() };
    if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o022 != 0 {
        return Err(PeerError::Policy(format!(
            "{} must be a real directory owned by the promotion account with exclusive write access",
            path.display()
        )));
    }
    Ok(())
}

pub fn init_release_store(project: &Project) -> PeerResult<PathBuf> {
    let root = project.serving_root()?;
    protected_owner(&root)?;
    let store = root.join(STORE);
    match fs::DirBuilder::new().mode(0o710).create(&store) {
        Ok(()) => File::open(&root)?.sync_all()?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e.into()),
    }
    protected_owner(&store)?;
    Ok(store)
}

// Only a committed release opens its generation to site readers. If the
// writer lost power after the manifest rename, replay completes this step.
fn activate(root: &Path, record: &PublishedVersion, recheck: bool) -> PeerResult<()> {
    if recheck {
        // A previous writer may have exited between renaming and syncing the manifest.
        File::open(root)?.sync_all()?;
    }
    check_storage(root, record)?;
    let seal = record.sealed.as_ref().expect("committed sealed record");
    let path = root.join(STORE).join(&seal.digest);
    let state = root.join(STORE).join(format!(".build-{}", seal.digest));
    let pending = state.join("activate");
    if pending.try_exists()? {
        if record.lifecycle == Lifecycle::Active {
            if recheck {
                recheck_candidate(root, record)?;
            }
            fs::set_permissions(&path, fs::Permissions::from_mode(0o550))?;
            File::open(&path)?.sync_all()?;
        }
        fs::remove_file(&pending)?;
        File::open(state)?.sync_all()?;
    }
    Ok(())
}

pub fn reconcile_release(project: &Project, request_id: &str) -> PeerResult<SealedRelease> {
    validate_token("request_id", request_id)?;
    let root = project.serving_root()?;
    protected_owner(&root)?;
    let path = root.join("manifest.json");
    let _lock = ManifestLock::acquire(&path, Duration::from_secs(30))?;
    let manifest = read_or_empty_manifest(&path, project.namespace())?;
    for record in manifest.products.iter().flat_map(|p| &p.versions) {
        if let Some(seal) = &record.sealed
            && seal.request_id == request_id
        {
            check_descriptor(project.namespace(), record)?;
            activate(&root, record, true)?;
            return Ok(seal.clone());
        }
    }
    Err(PeerError::NotFound(
        "request has no committed release; retry the reviewed promotion".into(),
    ))
}

fn sealed_request(request: &PublicationRequest) -> PeerResult<PublicationRequest> {
    if !matches!(request.schema_version, 1 | 2) || request.assets.iter().any(|a| a.digest_opt_out) {
        return Err(validation(
            "release",
            "sealed releases require a supported schema and a SHA-256 for every asset",
        ));
    }
    let mut detailed = request.clone();
    detailed.schema_version = 2;
    Ok(detailed)
}

fn pin_lineage(
    project: &Project,
    request: &PublicationRequest,
) -> PeerResult<BTreeMap<String, String>> {
    let mut pins = BTreeMap::new();
    for input in &request.lineage {
        let version = input
            .version
            .as_deref()
            .ok_or_else(|| validation("lineage.version", "sealed inputs require exact versions"))?;
        let selected = resolve(project, &input.product, version, None, false)?;
        let seal = selected
            .sealed
            .ok_or_else(|| validation("lineage", "upstream release must be sealed"))?;
        pins.insert(format!("{}@{}", input.product, version), seal.digest);
    }
    Ok(pins)
}

pub fn prepare_release(
    project: &Project,
    request: &PublicationRequest,
) -> PeerResult<ReleaseCandidate> {
    let request = sealed_request(request)?;
    let candidate = validate_publication(project, &request)?;
    let upstream = pin_lineage(project, &request)?;
    Ok(ReleaseCandidate {
        protocol: PEER_PROTOCOL_VERSION.into(),
        reference: reference(project.namespace(), &request.product_id),
        version: request.version,
        digest: descriptor_digest(project.namespace(), &candidate, &upstream)?,
        parent_revision: local_manifest_revision(project)?,
        upstream,
        candidate,
    })
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub fn promote_release(
    project: &Project,
    request: &PublicationRequest,
    digest: &str,
    request_id: &str,
    parent: u64,
) -> PeerResult<SealedRelease> {
    if !valid_digest(digest) {
        return Err(validation("digest", "expected lower-case SHA-256"));
    }
    validate_token("request_id", request_id)?;
    let result = promote_reviewed(project, request, digest, request_id, parent);
    audit::event("promote", result.is_ok(), Some(digest), Some(request_id));
    result
}

fn promote_reviewed(
    project: &Project,
    request: &PublicationRequest,
    digest: &str,
    request_id: &str,
    parent: u64,
) -> PeerResult<SealedRelease> {
    let root = project.serving_root()?;
    protected_owner(&root)?;
    let store = root.join(STORE);
    protected_owner(&store)?;
    let request_digest = hex_digest(&serde_json::to_vec(&serde_json::to_value(request)?)?);
    check_authority(&root, unsafe { libc::geteuid() })?;
    let manifest_path = root.join("manifest.json");
    let check_head = |manifest: &ServingManifest| -> PeerResult<Option<PublishedVersion>> {
        if manifest.namespace != project.namespace() || request.namespace != manifest.namespace {
            return Err(PeerError::Policy("namespace mismatch".into()));
        }
        for existing in manifest.products.iter().flat_map(|p| &p.versions) {
            if let Some(seal) = &existing.sealed
                && seal.request_id == request_id
            {
                if seal.digest == digest && seal.request_digest == request_digest {
                    check_descriptor(project.namespace(), existing)?;
                    return Ok(Some(existing.clone()));
                }
                return Err(PeerError::Conflict(
                    "request ID already binds a different candidate".into(),
                ));
            }
            if existing.product_id == request.product_id && existing.version == request.version {
                return Err(PeerError::Conflict("product version already exists".into()));
            }
        }
        if manifest.revision != parent {
            return Err(PeerError::Conflict(
                "provider revision changed; review the candidate again".into(),
            ));
        }
        Ok(None)
    };
    let builder = store.join(format!(".build-{digest}"));
    match fs::DirBuilder::new().mode(0o700).create(&builder) {
        Ok(()) => File::open(&store)?.sync_all()?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(e) => return Err(e.into()),
    }
    protected_owner(&builder)?;
    // Independent candidates build concurrently. Only the final comparison and
    // manifest update hold the provider-wide writer lock.
    let _build_lock = ManifestLock::acquire(&builder.join("candidate"), Duration::from_secs(30))?;
    let initial = read_or_empty_manifest(&manifest_path, project.namespace())?;
    if let Some(existing) = check_head(&initial)? {
        let _head = ManifestLock::acquire(&manifest_path, Duration::from_secs(30))?;
        let current = read_or_empty_manifest(&manifest_path, project.namespace())?;
        let record = check_head(&current)?
            .ok_or_else(|| PeerError::Conflict("provider history changed".into()))?;
        activate(&root, &record, true)?;
        return Ok(existing.sealed.expect("existing request"));
    }
    let mut copy = sealed_request(request)?;
    let upstream = pin_lineage(project, &copy)?;
    let generation = store.join(digest);
    let private = store.join(format!(".prepare-{digest}"));
    if !generation.try_exists()? && private.try_exists()? {
        protected_owner(&private)?;
        if fs::metadata(&private)?.mode() & 0o222 == 0 {
            // All copied files were synced before setting this completion marker.
            // The final inspection still checks the descriptor against the review.
            fs::rename(&private, &generation)?;
        } else {
            fs::remove_dir_all(&private)?;
        }
    }
    if !generation.try_exists()? {
        let candidate = validate_publication(project, &copy)?;
        if descriptor_digest(project.namespace(), &candidate, &upstream)? != digest {
            return Err(PeerError::Conflict("candidate changed since review".into()));
        }
        fs::DirBuilder::new().mode(0o700).create(&private)?;
        let result = (|| -> PeerResult<()> {
            for asset in &candidate.assets {
                let (_, source) = checked_asset_path(&root, &root, &asset.path)?;
                let dest = private.join(&asset.id);
                staging::copy_checked(&source, &dest, asset.size, asset.sha256.as_deref())?;
                fs::set_permissions(&dest, fs::Permissions::from_mode(0o440))?;
                File::open(&dest)?.sync_all()?;
                #[cfg(test)]
                tests::stop_at("partial");
            }
            fs::set_permissions(&private, fs::Permissions::from_mode(0o500))?;
            File::open(&private)?.sync_all()?;
            #[cfg(test)]
            tests::stop_at("copy");
            fs::rename(&private, &generation)?;
            #[cfg(test)]
            tests::stop_at("generation");
            Ok(())
        })();
        if result.is_err() && private.try_exists()? {
            fs::set_permissions(&private, fs::Permissions::from_mode(0o700))?;
            fs::remove_dir_all(&private)?;
        }
        result?;
    }
    // A restarted promotion can reuse a rename that was never synced.
    File::open(&store)?.sync_all()?;
    for asset in &mut copy.assets {
        validate_asset_id(&asset.id)?;
        asset.path = Path::new(STORE).join(digest).join(&asset.id);
    }
    let mut version = validate_publication(project, &copy)?;
    if descriptor_digest(project.namespace(), &version, &upstream)? != digest {
        return Err(PeerError::Integrity(
            "sealed generation differs from the reviewed descriptor".into(),
        ));
    }
    let _head = ManifestLock::acquire(&manifest_path, Duration::from_secs(30))?;
    let mut manifest = read_or_empty_manifest(&manifest_path, project.namespace())?;
    if let Some(existing) = check_head(&manifest)? {
        activate(&root, &existing, true)?;
        return Ok(existing.sealed.expect("existing request"));
    }
    if pin_lineage(project, &copy)? != upstream {
        return Err(PeerError::Conflict(
            "upstream release changed during promotion".into(),
        ));
    }
    write_atomic_text(&builder.join("activate"), b"pending")?;
    let seal = SealedRelease {
        promotion_uid: fs::metadata(&root)?.uid(),
        digest: digest.into(),
        request_id: request_id.into(),
        request_digest,
        published_revision: manifest.revision + 1,
        upstream,
    };
    version.sealed = Some(seal.clone());
    check_storage(&root, &version)?;
    let committed = version.clone();
    match manifest
        .products
        .iter_mut()
        .find(|p| p.id == request.product_id)
    {
        Some(product) => product.versions.push(version),
        None => manifest.products.push(ManifestProduct {
            id: request.product_id.clone(),
            name: request.name.clone(),
            versions: vec![version],
        }),
    }
    manifest.schema_version = 2;
    manifest.revision = seal.published_revision;
    manifest.updated_at = Utc::now().to_rfc3339();
    write_manifest_atomic(&manifest_path, &manifest)?;
    #[cfg(test)]
    tests::stop_at("manifest");
    activate(&root, &committed, false)?;
    #[cfg(test)]
    tests::stop_at("ack");
    Ok(seal)
}

pub(super) fn registered_version(
    project: &Project,
    source: &str,
    version: &str,
) -> PeerResult<PublishedVersion> {
    let (namespace, product) = parse_reference(source)?;
    let route = project.route_for_namespace(&namespace)?;
    let manifest = read_manifest_at(&route.canonical_root.join("manifest.json"), &namespace)?;
    manifest
        .products
        .into_iter()
        .find(|p| p.id == product)
        .and_then(|p| p.versions.into_iter().find(|v| v.version == version))
        .ok_or_else(|| PeerError::NotFound(format!("{source}@{version}")))
}

fn scientific_fields(
    p: &PublishedVersion,
    candidate_pins: Option<&BTreeMap<String, String>>,
) -> PeerResult<BTreeMap<String, serde_json::Value>> {
    use serde_json::json;
    let mut fields = BTreeMap::new();
    fields.insert(
        "quality".into(),
        json!({"rating":p.quality,"evidence":p.quality_evidence}),
    );
    fields.insert("lineage".into(), json!(p.lineage));
    if let Some(pins) = candidate_pins.or_else(|| p.sealed.as_ref().map(|seal| &seal.upstream))
        && !pins.is_empty()
    {
        fields.insert("upstream_release_digests".into(), json!(pins));
    }
    fields.insert("kind".into(), json!([p.data_kind, p.data_format]));
    for a in &p.assets {
        fields.insert(
            format!("asset/{}", a.id),
            json!({
                "role":a.role,"sha256":a.sha256,"raster":a.raster.as_ref().or(p.raster.as_ref())
            }),
        );
    }
    if let Some(t) = &p.table {
        fields.insert("partitions".into(), json!(t.partition_columns));
        fields.insert("keys".into(), json!(t.key_columns));
        for (name, physical) in &t.columns {
            fields.insert(
                format!("column/{name}"),
                json!({
                    "physical":physical,"nullable":t.nullable.get(name),
                    "units":t.column_units.get(name),"meaning":t.column_meanings.get(name)
                }),
            );
        }
    }
    Ok(fields)
}

fn compare(
    source: &str,
    before: &PublishedVersion,
    after: &PublishedVersion,
    candidate_pins: Option<&BTreeMap<String, String>>,
) -> PeerResult<serde_json::Value> {
    let old = scientific_fields(before, None)?;
    let new = scientific_fields(after, candidate_pins)?;
    let keys: BTreeSet<_> = old.keys().chain(new.keys()).collect();
    let differences: Vec<_> = keys
        .into_iter()
        .filter(|k| old.get(*k) != new.get(*k))
        .map(|k| {
            let impact = if k.starts_with("column/") {
                if !old.contains_key(k) && new[k]["nullable"] == true {
                    "compatible_addition"
                } else {
                    "breaking_or_review_required"
                }
            } else if matches!(k.as_str(), "partitions" | "keys" | "kind") {
                "breaking_or_review_required"
            } else {
                "scientific_review"
            };
            serde_json::json!({"field":k,"before":old.get(k),"after":new.get(k),"impact":impact})
        })
        .collect();
    Ok(
        serde_json::json!({"protocol":PEER_PROTOCOL_VERSION,"reference":source,
        "from":before.version,"to":after.version,"changes":differences}),
    )
}

pub fn scientific_diff(
    project: &Project,
    source: &str,
    older: &str,
    newer: &str,
) -> PeerResult<serde_json::Value> {
    compare(
        source,
        &registered_version(project, source, older)?,
        &registered_version(project, source, newer)?,
        None,
    )
}

pub fn candidate_diff(
    project: &Project,
    request: &PublicationRequest,
    older: &str,
) -> PeerResult<serde_json::Value> {
    let candidate = prepare_release(project, request)?;
    let mut diff = compare(
        &candidate.reference,
        &registered_version(project, &candidate.reference, older)?,
        &candidate.candidate,
        Some(&candidate.upstream),
    )?;
    diff["candidate_digest"] = serde_json::json!(candidate.digest);
    diff["parent_revision"] = serde_json::json!(candidate.parent_revision);
    Ok(diff)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PHASE: &str = "FEAM_TEST_PROMOTION_STOP";
    const PROJECT: &str = "FEAM_TEST_PROMOTION_PROJECT";
    pub(super) fn stop_at(phase: &str) {
        if std::env::var(PHASE).as_deref() == Ok(phase) {
            std::process::exit(86);
        }
    }

    #[test]
    fn crashed_writer_replays_exact_request() {
        let request: PublicationRequest = serde_json::from_value(serde_json::json!({
            "namespace":"climate","product_id":"table","name":"Fixture","version":"v1","data_kind":"table",
            "data_format":"parquet","description":"fixture","intended_use":"test","limitations":"none",
            "owner_team":"climate","producer":"pilot","contact":"fixture","usage_policy":"test",
            "classification":"private","quality":"fixture","assets":[{"id":"a","path":"a.parquet",
            "role":"data","media_type":"application/vnd.apache.parquet"}],
            "table":{"column_meanings":{"station_id":"identifier","temperature":"reading"},
            "column_units":{"station_id":"not_applicable","temperature":"celsius"}}
        })).unwrap();
        if let Ok(dir) = std::env::var(PROJECT) {
            let p = Project::open(dir).unwrap();
            let c = prepare_release(&p, &request).unwrap();
            promote_release(&p, &request, &c.digest, "approved", 0).unwrap();
            panic!("writer passed the injected process boundary");
        }
        for phase in ["partial", "copy", "generation", "manifest", "ack"] {
            let temp = tempfile::tempdir().unwrap();
            let p = Project::init(temp.path(), "climate".into(), Some("serving".into())).unwrap();
            let root = p.serving_root().unwrap();
            let source = root.join("a.parquet");
            fs::write(
                &source,
                include_bytes!("../../../tests/data/peer_access/table/part-000.parquet"),
            )
            .unwrap();
            let store = init_release_store(&p).unwrap();
            let candidate = prepare_release(&p, &request).unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "services::peer_access::releases::tests::crashed_writer_replays_exact_request",
                ])
                .env(PROJECT, p.root())
                .env(PHASE, phase)
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(86), "{phase}");
            let generation = store.join(&candidate.digest);
            if matches!(phase, "partial" | "copy" | "generation") {
                assert!(!root.join("manifest.json").exists());
                assert!(matches!(
                    reconcile_release(&p, "approved"),
                    Err(PeerError::NotFound(_))
                ));
            }
            if generation.exists() && phase != "ack" {
                assert_eq!(fs::metadata(&generation).unwrap().mode() & 0o077, 0);
            }
            if phase != "partial" {
                fs::remove_file(&source).unwrap();
            }
            let release = promote_release(&p, &request, &candidate.digest, "approved", 0).unwrap();
            assert_eq!(release.published_revision, 1);
            assert_eq!(
                reconcile_release(&p, "approved").unwrap().digest,
                candidate.digest
            );
            assert!(
                resolve(&p, &candidate.reference, "v1", None, true)
                    .unwrap()
                    .integrity_verified
            );
        }
    }
}
