//! Durable two-name delivery. A synced intent commits the transaction to roll
//! forward. Before that point only the private workspace may be discarded.
use super::*;
use std::fs::DirBuilder;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryDigest {
    pub id: String,
    pub size: u64,
    pub observed_sha256: String,
    pub verification: Verification,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageReceipt {
    pub protocol: String,
    pub reference: String,
    pub version: String,
    pub manifest_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_digest: Option<String>,
    pub assets: Vec<ResolvedAsset>,
    #[serde(default)]
    pub delivered: Vec<DeliveryDigest>,
    pub output_path: PathBuf,
    pub retrieved_at: String,
}

/// Hash exactly the stream written to a new, exclusively created file.
pub(super) fn copy_checked(
    source: &Path,
    destination: &Path,
    size: u64,
    expected: Option<&str>,
) -> PeerResult<String> {
    let mut input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(destination)?;
    let mut hash = Sha256::new();
    let mut count = 0u64;
    let mut buffer = [0; 64 * 1024];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > size {
            return Err(PeerError::Integrity("source grew during copy".into()));
        }
        hash.update(&buffer[..n]);
        output.write_all(&buffer[..n])?;
    }
    let observed = format!("{:x}", hash.finalize());
    if count != size || expected.is_some_and(|digest| digest != observed) {
        return Err(PeerError::Integrity(
            "copied data differs from the registered inventory".into(),
        ));
    }
    output.sync_all()?;
    Ok(observed)
}

#[derive(Serialize, Deserialize)]
struct StageIntent {
    #[serde(flatten)]
    receipt: StageReceipt,
    #[serde(default)]
    replace_existing: bool,
}

fn install_exclusive(from: &Path, to: &Path) -> PeerResult<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let name = |path: &Path| {
        CString::new(path.as_os_str().as_bytes())
            .map_err(|_| validation("out", "invalid output name"))
    };
    let (from, to) = (name(from)?, name(to)?);
    #[cfg(target_os = "macos")]
    let rc = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(target_os = "linux")]
    let rc = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    return Err(PeerError::Policy(
        "exclusive stage installation requires a supported filesystem".into(),
    ));
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if rc != 0 {
        let err = std::io::Error::last_os_error();
        if err.kind() == std::io::ErrorKind::AlreadyExists {
            return Err(PeerError::Conflict(
                "destination changed during stage installation".into(),
            ));
        }
        return Err(err.into());
    }
    Ok(())
}

struct Transaction {
    out: PathBuf,
    root: PathBuf,
    _lock: File,
}

impl Transaction {
    fn open(out: &Path, create: bool) -> PeerResult<Option<Self>> {
        let filename = out
            .file_name()
            .ok_or_else(|| validation("out", "requires a filename"))?;
        let parent = fs::canonicalize(
            out.parent()
                .ok_or_else(|| validation("out", "missing parent"))?,
        )?;
        let name = filename
            .to_str()
            .ok_or_else(|| validation("out", "requires a UTF-8 filename"))?;
        if parent
            .components()
            .any(|p| p.as_os_str().to_string_lossy().starts_with(".feam-stage-"))
            || name.starts_with(".feam-stage-")
            || name.ends_with(".feam-receipt.json")
        {
            return Err(validation("out", "reserved staging filename"));
        }
        let root = parent.join(format!(
            ".feam-stage-{}",
            hex_digest(filename.as_encoded_bytes())
        ));
        if create {
            match DirBuilder::new().mode(0o700).create(&root) {
                Ok(()) => File::open(&parent)?.sync_all()?,
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(err) => return Err(err.into()),
            }
        }
        let meta = match fs::symlink_metadata(&root) {
            Err(e) if !create && e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        if !meta.is_dir() || meta.mode() & 0o077 != 0 || meta.uid() != unsafe { libc::geteuid() } {
            return Err(PeerError::Policy(
                "stage workspace must be private and owned by this user".into(),
            ));
        }
        let lock = File::open(&root)?;
        lock.try_lock().map_err(|e| {
            PeerError::Conflict(format!(
                "destination is busy or its filesystem cannot lock directories: {e}"
            ))
        })?;
        Ok(Some(Self {
            out: parent.join(filename),
            root,
            _lock: lock,
        }))
    }

    fn sync(&self) -> PeerResult<()> {
        File::open(&self.root)?.sync_all()?;
        File::open(self.out.parent().expect("canonical destination"))?.sync_all()?;
        Ok(())
    }

    fn finish(&self) -> PeerResult<Option<StageReceipt>> {
        let intent = self.root.join("intent.json");
        if !intent.try_exists()? {
            remove_any(&self.root.join("payload"))?;
            return Ok(None);
        }
        let StageIntent {
            receipt,
            replace_existing,
        } = serde_json::from_slice(&read_bounded(&intent, MAX_MANIFEST_BYTES * 4)?)?;
        let parent = receipt
            .output_path
            .parent()
            .map(fs::canonicalize)
            .transpose()?;
        if receipt.output_path.file_name() != self.out.file_name()
            || parent.as_deref() != self.out.parent()
            || receipt.delivered.len() != receipt.assets.len()
            || receipt.delivered.is_empty()
            || receipt.delivered.iter().zip(&receipt.assets).any(|(d, a)| {
                d.id != a.id
                    || d.size != a.size
                    || a.sha256.as_ref().is_some_and(|h| h != &d.observed_sha256)
            })
        {
            return Err(PeerError::Integrity("invalid staging intent".into()));
        }
        let payload = self.root.join("payload");
        let old = self.root.join("previous");
        if payload.try_exists()? {
            if self.out.try_exists()? {
                if !replace_existing || old.try_exists()? {
                    return Err(PeerError::Conflict(
                        "destination changed during stage recovery".into(),
                    ));
                }
                fs::rename(&self.out, &old)?;
                self.sync()?;
                #[cfg(test)]
                tests::crash_at("backup");
            }
            install_exclusive(&payload, &self.out)?;
            self.sync()?;
            #[cfg(test)]
            tests::crash_at("installed");
        }
        // Recheck the installed data on replay, including assets originally
        // published without a digest. No source route is needed for recovery.
        if receipt.delivered.len() > 1 {
            if !fs::symlink_metadata(&self.out)?.is_dir() {
                return Err(PeerError::Integrity(
                    "staged inventory requires a directory".into(),
                ));
            }
            let names: BTreeSet<_> = fs::read_dir(&self.out)?
                .map(|entry| entry.map(|e| e.file_name()))
                .collect::<std::io::Result<_>>()?;
            if names
                != receipt
                    .delivered
                    .iter()
                    .map(|d| std::ffi::OsString::from(&d.id))
                    .collect()
            {
                return Err(PeerError::Integrity(
                    "installed inventory differs from the staging intent".into(),
                ));
            }
        }
        for item in &receipt.delivered {
            validate_asset_id(&item.id)?;
            let path = if receipt.delivered.len() == 1 {
                self.out.clone()
            } else {
                self.out.join(&item.id)
            };
            let meta = fs::symlink_metadata(&path)?;
            if !meta.is_file()
                || meta.len() != item.size
                || sha256_file(&path)? != item.observed_sha256
            {
                return Err(PeerError::Integrity(
                    "installed output does not match the pending receipt".into(),
                ));
            }
        }
        write_atomic_text(
            &receipt_path(&self.out),
            &serde_json::to_vec_pretty(&receipt)?,
        )?;
        #[cfg(test)]
        tests::crash_at("receipt");
        remove_any(&old)?;
        fs::remove_file(&intent)?;
        self.sync()?;
        Ok(Some(receipt))
    }
}

pub fn recover_stage(out: impl AsRef<Path>) -> PeerResult<Option<StageReceipt>> {
    match Transaction::open(&absolute_path(out.as_ref())?, false)? {
        Some(transaction) => transaction.finish(),
        None => Ok(None),
    }
}

pub fn stage(
    resolved: &ResolvedProduct,
    out: impl AsRef<Path>,
    overwrite: bool,
) -> PeerResult<StageReceipt> {
    let result = stage_delivery(resolved, out.as_ref(), overwrite);
    audit::event(
        "stage",
        result.is_ok(),
        resolved.sealed.as_ref().map(|s| s.digest.as_str()),
        None,
    );
    result
}

fn stage_delivery(
    resolved: &ResolvedProduct,
    out: &Path,
    overwrite: bool,
) -> PeerResult<StageReceipt> {
    let out = absolute_path(out)?;
    if resolved.assets.is_empty() {
        return Err(validation("assets", "empty staging inventory"));
    }
    // Validate path collisions before allocating state. A pending overwrite
    // may already have installed the output, so check availability after replay.
    preflight_stage(resolved, &out, true)?;
    let tx = Transaction::open(&out, true)?.expect("created staging workspace");
    if let Some(done) = tx.finish()?
        && done.reference == reference(&resolved.namespace, &resolved.product_id)
        && done.version == resolved.version
        && done.manifest_revision == resolved.manifest_revision
        && done
            .assets
            .iter()
            .map(|a| (&a.id, &a.sha256, a.size))
            .eq(resolved.assets.iter().map(|a| (&a.id, &a.sha256, a.size)))
    {
        return Ok(done);
    }
    preflight_stage(resolved, &out, overwrite)?;
    let replace_existing = overwrite && tx.out.try_exists()?;
    let payload = tx.root.join("payload");
    let multiple = resolved.assets.len() > 1;
    if multiple {
        DirBuilder::new().mode(0o700).create(&payload)?;
    }
    let mut delivered = Vec::new();
    for asset in &resolved.assets {
        validate_asset_id(&asset.id)?;
        let destination = if multiple {
            payload.join(&asset.id)
        } else {
            payload.clone()
        };
        let copied = copy_checked(
            &asset.project_access_path,
            &destination,
            asset.size,
            asset.sha256.as_deref(),
        );
        let hash = match copied {
            Ok(hash) => hash,
            Err(error) => {
                remove_any(&payload)?;
                return Err(error);
            }
        };
        delivered.push(DeliveryDigest {
            id: asset.id.clone(),
            size: asset.size,
            observed_sha256: hash,
            verification: if asset.sha256.is_some() {
                Verification::Verified
            } else {
                Verification::DigestUnavailable
            },
        });
    }
    if multiple {
        File::open(&payload)?.sync_all()?;
    }
    let receipt = StageReceipt {
        protocol: PEER_PROTOCOL_VERSION.into(),
        reference: reference(&resolved.namespace, &resolved.product_id),
        version: resolved.version.clone(),
        manifest_revision: resolved.manifest_revision,
        release_digest: resolved.sealed.as_ref().map(|s| s.digest.clone()),
        assets: resolved.assets.clone(),
        delivered,
        output_path: out,
        retrieved_at: Utc::now().to_rfc3339(),
    };
    #[cfg(test)]
    tests::crash_at("copied");
    let bytes = serde_json::to_vec_pretty(&StageIntent {
        receipt,
        replace_existing,
    })?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES * 4 {
        return Err(validation("receipt", "receipt exceeds recovery limit"));
    }
    write_atomic_text(&tx.root.join("intent.json"), &bytes)?;
    #[cfg(test)]
    tests::crash_at("intent");
    tx.finish()?
        .ok_or_else(|| PeerError::Integrity("missing committed staging intent".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const PHASE: &str = "FEAM_TEST_STAGE_EXIT";
    const ROOT: &str = "FEAM_TEST_STAGE_DIRECTORY";
    pub(super) fn crash_at(point: &str) {
        if std::env::var(PHASE).as_deref() == Ok(point) {
            std::process::exit(84);
        }
    }

    fn resolved(path: &Path, bytes: &[u8]) -> ResolvedProduct {
        serde_json::from_value(serde_json::json!({
            "protocol":PEER_PROTOCOL_VERSION,"namespace":"test","product_id":"part","version":"v1",
            "manifest_revision":1,"data_kind":"table","data_format":"parquet","assets":[{
                "id":"data","project_access_path":path,"role":"data","media_type":"application/octet-stream",
                "size": bytes.len(),"sha256": hex_digest(bytes)
            }],"description":"fixture","intended_use":"test","limitations":"none","owner_team":"test",
            "producer":"test","contact":"test","usage_policy":"private","classification":"private",
            "quality":"fixture","lineage":[],"freshness":"current","integrity_verified":false
        })).unwrap()
    }

    #[test]
    fn recovery_preserves_a_destination_created_after_review() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let new = vec![42u8; 32 * 1024];
        fs::write(root.join("src"), &new).unwrap();
        // The child persists an intent for a previously absent output.
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "services::peer_access::staging::tests::process_loss_and_write_limit",
            ])
            .env(PHASE, "intent")
            .env(ROOT, root)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(84));
        let out = root.join("data");
        fs::write(&out, b"independent write").unwrap();
        assert!(matches!(recover_stage(&out), Err(PeerError::Conflict(_))));
        assert_eq!(fs::read(&out).unwrap(), b"independent write");
        fs::rename(&out, root.join("saved")).unwrap();
        recover_stage(&out).unwrap().unwrap();
        assert_eq!(fs::read(out).unwrap(), new);
    }

    #[test]
    fn process_loss_and_write_limit() {
        let new = vec![42u8; 32 * 1024];
        if let Ok(dir) = std::env::var(ROOT) {
            let root = Path::new(&dir);
            if std::env::var(PHASE).as_deref() == Ok("limit") {
                // Confine a real kernel-enforced file-size limit to this disposable child.
                let limit = libc::rlimit {
                    rlim_cur: 4096,
                    rlim_max: 4096,
                };
                unsafe {
                    libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
                    assert_eq!(libc::setrlimit(libc::RLIMIT_FSIZE, &limit), 0);
                }
                assert!(
                    stage(&resolved(&root.join("src"), &new), root.join("data"), true).is_err()
                );
                std::process::exit(85);
            }
            stage(&resolved(&root.join("src"), &new), root.join("data"), true).unwrap();
            panic!("stage did not stop at the selected boundary");
        }
        for point in [
            "copied",
            "intent",
            "backup",
            "installed",
            "receipt",
            "limit",
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            let out = root.join("data");
            let src = root.join("src");
            fs::write(&src, b"old").unwrap();
            stage(&resolved(&src, b"old"), &out, false).unwrap();
            fs::write(&src, &new).unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "services::peer_access::staging::tests::process_loss_and_write_limit",
                ])
                .env(PHASE, point)
                .env(ROOT, root)
                .status()
                .unwrap();
            assert_eq!(
                status.code(),
                Some(if point == "limit" { 85 } else { 84 }),
                "{point}"
            );
            recover_stage(&out).unwrap();
            let expected: &[u8] = if matches!(point, "copied" | "limit") {
                b"old"
            } else {
                &new
            };
            assert_eq!(fs::read(&out).unwrap(), expected, "{point}");
            let receipt: StageReceipt =
                serde_json::from_slice(&fs::read(receipt_path(&out)).unwrap()).unwrap();
            assert_eq!(receipt.delivered[0].observed_sha256, hex_digest(expected));
            assert!(recover_stage(&out).unwrap().is_none());
        }
    }
}
