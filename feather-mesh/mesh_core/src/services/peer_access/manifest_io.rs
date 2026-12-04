//! Preserve the manifest's access policy across atomic replacement.
use super::*;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

pub(super) fn temporary(path: &Path, target: &Path) -> PeerResult<File> {
    let is_manifest = target.file_name().is_some_and(|s| s == "manifest.json");
    let sealed_provider = is_manifest && target.with_file_name(".feam-releases").is_dir();
    let previous = if is_manifest {
        match File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(target)
        {
            Ok(file) => Some(file),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        }
    } else {
        None
    };
    let mode = if target.file_name().is_some_and(|s| s == "catalog.json")
        || previous.is_some()
        || target
            .file_name()
            .is_some_and(|s| s.to_string_lossy().ends_with(".feam-receipt.json"))
    {
        0o600
    } else if sealed_provider {
        0o640
    } else {
        0o666
    };
    let file = File::options()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)?;
    if let Some(original) = previous
        && let Err(error) = preserve_access(&original, &file)
    {
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(file)
}

fn preserve_access(original: &File, file: &File) -> PeerResult<()> {
    let metadata = original.metadata()?;
    if metadata.gid() != file.metadata()?.gid() {
        // POSIX -1 leaves the file owner unchanged.
        let rc = unsafe { libc::fchown(file.as_raw_fd(), u32::MAX, metadata.gid()) };
        if rc != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    file.set_permissions(metadata.permissions())?;
    copy_acl(original, file)?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn copy_acl(source: &File, dest: &File) -> std::io::Result<()> {
    let rc = unsafe {
        libc::fcopyfile(
            source.as_raw_fd(),
            dest.as_raw_fd(),
            std::ptr::null_mut(),
            libc::COPYFILE_ACL,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(target_os = "linux")]
fn copy_acl(source: &File, dest: &File) -> std::io::Result<()> {
    let key = c"system.posix_acl_access".as_ptr();
    // A Linux extended attribute is capped at 64 KiB. Read it in one syscall.
    let mut bytes = vec![0u8; 65536];
    let len = unsafe {
        libc::fgetxattr(
            source.as_raw_fd(),
            key,
            bytes.as_mut_ptr().cast(),
            bytes.len(),
        )
    };
    if len >= 0 {
        let rc = unsafe {
            libc::fsetxattr(
                dest.as_raw_fd(),
                key,
                bytes.as_ptr().cast(),
                len as usize,
                0,
            )
        };
        if rc != 0 {
            return Err(std::io::Error::last_os_error());
        }
    } else {
        let error = std::io::Error::last_os_error();
        if !matches!(error.raw_os_error(), Some(libc::ENODATA | libc::ENOTSUP)) {
            return Err(error);
        }
        let rc = unsafe { libc::fremovexattr(dest.as_raw_fd(), key) };
        if rc != 0 {
            let error = std::io::Error::last_os_error();
            if !matches!(error.raw_os_error(), Some(libc::ENODATA | libc::ENOTSUP)) {
                return Err(error);
            }
        }
    }
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn copy_acl(_: &File, _: &File) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "manifest ACL preservation requires Linux or macOS",
    ))
}
