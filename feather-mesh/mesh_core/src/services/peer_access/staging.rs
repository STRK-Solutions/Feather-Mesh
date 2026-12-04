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
    previous_output: Option<Entry>,
    previous_receipt: Option<Entry>,
}

/// Metadata that remains stable when a reviewed entry is renamed into the workspace.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    device: u64,
    inode: u64,
    mode: u32,
    size: u64,
    mtime: i64,
    mtime_nsec: i64,
}

impl Entry {
    fn read(path: &Path) -> PeerResult<Option<Self>> {
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        Ok(Some(Self {
            device: meta.dev(),
            inode: meta.ino(),
            mode: meta.mode(),
            size: meta.len(),
            mtime: meta.mtime(),
            mtime_nsec: meta.mtime_nsec(),
        }))
    }
}

fn changed(path: &Path) -> PeerError {
    PeerError::Conflict(format!(
        "{} changed during staging; its contents have been preserved",
        path.display()
    ))
}

fn workspace(out: &Path) -> PeerResult<PathBuf> {
    let name = out
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| validation("out", "requires a UTF-8 filename"))?;
    // Let the destination filesystem perform its own case and Unicode matching.
    Ok(out.with_file_name(format!(".feam-stage-{name}")))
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
    lock: File,
}

impl Drop for Transaction {
    fn drop(&mut self) {
        // A concurrently forked process may still hold a copy of this file description.
        // Release ownership when the transaction ends, independently of that descriptor's lifetime.
        let _ = self.lock.unlock();
    }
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
        if parent.components().any(|p| {
            p.as_os_str()
                .to_string_lossy()
                .to_ascii_lowercase()
                .starts_with(".feam-stage-")
        }) || name.to_ascii_lowercase().starts_with(".feam-stage-")
            || name.to_ascii_lowercase().ends_with(".feam-receipt.json")
        {
            return Err(validation("out", "reserved staging filename"));
        }
        let out = parent.join(filename);
        let root = workspace(&out)?;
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
        Ok(Some(Self { out, root, lock }))
    }

    fn sync(&self) -> PeerResult<()> {
        File::open(&self.root)?.sync_all()?;
        File::open(self.out.parent().expect("canonical destination"))?.sync_all()?;
        Ok(())
    }

    fn install(
        &self,
        source: &Path,
        target: &Path,
        backup: &Path,
        expected: &Option<Entry>,
    ) -> PeerResult<()> {
        if !source.try_exists()? {
            return Ok(()); // Already installed. The caller verifies the delivered bytes.
        }
        let saved = Entry::read(backup)?;
        if saved.is_some() {
            if &saved != expected {
                if Entry::read(target)?.is_none() {
                    install_exclusive(backup, target)?;
                    self.sync()?;
                }
                return Err(changed(target));
            }
            if Entry::read(target)?.is_some() {
                return Err(changed(target));
            }
        } else {
            let current = Entry::read(target)?;
            if &current != expected {
                return Err(changed(target));
            }
            if current.is_some() {
                // This also tests exclusive rename on this mount before displacing any bytes.
                install_exclusive(target, backup)?;
                self.sync()?;
                if &Entry::read(backup)? != expected {
                    // An independent rename won the race. Never destroy that replacement.
                    install_exclusive(backup, target)?;
                    self.sync()?;
                    return Err(changed(target));
                }
                #[cfg(test)]
                if source.file_name().is_some_and(|name| name == "payload") {
                    tests::crash_at("backup");
                }
            }
        }
        install_exclusive(source, target)?;
        self.sync()
    }

    fn finish(&self) -> PeerResult<Option<StageReceipt>> {
        let intent = self.root.join("intent.json");
        if !intent.try_exists()? {
            remove_any(&self.root.join("payload"))?;
            remove_any(&self.root.join("pending.feam-receipt.json"))?;
            return Ok(None);
        }
        let StageIntent {
            receipt,
            previous_output,
            previous_receipt,
        } = serde_json::from_slice(&read_bounded(&intent, MAX_MANIFEST_BYTES * 4)?)?;
        let recorded = fs::symlink_metadata(workspace(&receipt.output_path)?)?;
        let locked = self.lock.metadata()?;
        if (recorded.dev(), recorded.ino()) != (locked.dev(), locked.ino())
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
        let out = self.out.with_file_name(
            receipt
                .output_path
                .file_name()
                .expect("validated output name"),
        );
        let payload = self.root.join("payload");
        let old = self.root.join("previous");
        let receipt_file = receipt_path(&out);
        let old_receipt = self.root.join("previous-receipt");
        self.install(&payload, &out, &old, &previous_output)?;
        #[cfg(test)]
        tests::crash_at("installed");
        // Recheck the installed data on replay, including assets originally
        // published without a digest. No source route is needed for recovery.
        if receipt.delivered.len() > 1 {
            if !fs::symlink_metadata(&out)?.is_dir() {
                return Err(PeerError::Integrity(
                    "staged inventory requires a directory".into(),
                ));
            }
            let names: BTreeSet<_> = fs::read_dir(&out)?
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
                out.clone()
            } else {
                out.join(&item.id)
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
        self.install(
            &self.root.join("pending.feam-receipt.json"),
            &receipt_file,
            &old_receipt,
            &previous_receipt,
        )?;
        let expected_receipt = serde_json::to_vec_pretty(&receipt)?;
        if !fs::symlink_metadata(&receipt_file)?.is_file()
            || read_bounded(&receipt_file, MAX_MANIFEST_BYTES * 4)? != expected_receipt
        {
            return Err(changed(&receipt_file));
        }
        #[cfg(test)]
        tests::crash_at("receipt");
        self.sync()?; // Persist both installed names before retiring their backups.
        remove_any(&old)?;
        remove_any(&old_receipt)?;
        File::open(&self.root)?.sync_all()?;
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
    stage_with_review(resolved, out.as_ref(), overwrite, || Ok(()))
}

pub(crate) fn stage_with_review(
    resolved: &ResolvedProduct,
    out: &Path,
    overwrite: bool,
    check_review: impl Fn() -> PeerResult<()>,
) -> PeerResult<StageReceipt> {
    let result = stage_delivery(resolved, out, overwrite, check_review);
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
    check_review: impl Fn() -> PeerResult<()>,
) -> PeerResult<StageReceipt> {
    let out = absolute_path(out)?;
    if resolved.assets.is_empty() {
        return Err(validation("assets", "empty staging inventory"));
    }
    preflight_stage(resolved, &out, overwrite)?;
    let tx = Transaction::open(&out, true)?.expect("created staging workspace");
    if tx.root.join("intent.json").try_exists()? {
        return Err(PeerError::Conflict(
            "a delivery is pending; run recover-stage on this output".into(),
        ));
    }
    tx.finish()?; // Discard only uncommitted scratch from an earlier copy.
    let receipt_file = receipt_path(&tx.out);
    let previous_output = Entry::read(&tx.out)?;
    let previous_receipt = Entry::read(&receipt_file)?;
    // Capture the two names before checking availability under the destination lock.
    preflight_stage(resolved, &tx.out, overwrite)?;
    if !overwrite && (previous_output.is_some() || previous_receipt.is_some()) {
        return Err(changed(&tx.out));
    }
    check_review()?;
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
    check_review()?;
    if Entry::read(&tx.out)? != previous_output || Entry::read(&receipt_file)? != previous_receipt {
        return Err(changed(&tx.out));
    }
    write_atomic_text(
        &tx.root.join("pending.feam-receipt.json"),
        &serde_json::to_vec_pretty(&receipt)?,
    )?;
    let bytes = serde_json::to_vec_pretty(&StageIntent {
        receipt,
        previous_output,
        previous_receipt,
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

    fn interrupt_stage(root: &Path, phase: &str) {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "services::peer_access::staging::tests::process_loss_and_write_limit",
            ])
            .env(PHASE, phase)
            .env(ROOT, root)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(if phase == "limit" { 85 } else { 84 }));
    }

    #[test]
    fn finished_transaction_releases_lock_while_a_duplicate_descriptor_is_open() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("data");
        let transaction = Transaction::open(&out, true).unwrap().unwrap();
        let inherited = transaction.lock.try_clone().unwrap();
        assert!(matches!(
            Transaction::open(&out, false),
            Err(PeerError::Conflict(_))
        ));
        drop(transaction);
        assert!(Transaction::open(&out, false).unwrap().is_some());
        drop(inherited);
    }

    #[test]
    fn explicit_recovery_preserves_replacements_and_matches_filesystem_aliases() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let new = vec![42u8; 32 * 1024];
        fs::write(root.join("src"), &new).unwrap();
        let out = root.join("data");
        let alias = root.join("DATA");
        fs::write(&out, b"reviewed").unwrap();
        let insensitive = alias.exists();
        interrupt_stage(root, "intent");
        fs::rename(&out, root.join("reviewed")).unwrap();
        fs::write(&out, b"replacement").unwrap();
        assert!(matches!(recover_stage(&out), Err(PeerError::Conflict(_))));
        assert_eq!(fs::read(&out).unwrap(), b"replacement");
        fs::rename(&out, root.join("replacement")).unwrap();
        fs::rename(root.join("reviewed"), &out).unwrap();
        let name = if insensitive { &alias } else { &out };
        assert!(recover_stage(name).unwrap().is_some());
        assert_eq!(fs::read(&out).unwrap(), new);
        assert_eq!(fs::read(root.join("replacement")).unwrap(), b"replacement");
    }

    #[test]
    fn pending_requests_and_independent_receipts_require_explicit_recovery() {
        for phase in ["intent", "installed"] {
            let tmp = tempfile::tempdir().unwrap();
            let root = tmp.path();
            let new = vec![42u8; 32 * 1024];
            fs::write(root.join("src"), &new).unwrap();
            let out = root.join("data");
            interrupt_stage(root, phase);
            if phase == "intent" {
                let mut other = resolved(&root.join("src"), &new);
                other.version = "another-version".into();
                assert!(matches!(
                    stage(&other, &out, false),
                    Err(PeerError::Conflict(_))
                ));
                assert!(!out.exists());
            }
            let receipt = receipt_path(&out);
            fs::write(&receipt, b"independent receipt").unwrap();
            assert!(matches!(recover_stage(&out), Err(PeerError::Conflict(_))));
            assert_eq!(fs::read(&receipt).unwrap(), b"independent receipt");
            fs::rename(receipt, root.join("independent")).unwrap();
            assert!(recover_stage(&out).unwrap().is_some());
        }
    }

    #[test]
    fn recovery_preserves_a_destination_created_after_review() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let new = vec![42u8; 32 * 1024];
        fs::write(root.join("src"), &new).unwrap();
        // The child persists an intent for a previously absent output.
        interrupt_stage(root, "intent");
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
            interrupt_stage(root, point);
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
