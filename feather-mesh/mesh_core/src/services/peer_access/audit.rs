//! Optional local syslog events for site collection. No product names or paths.

pub(super) fn event(operation: &str, success: bool, digest: Option<&str>, request: Option<&str>) {
    if std::env::var_os("FEAM_AUDIT").as_deref() != Some(std::ffi::OsStr::new("syslog")) {
        return;
    }
    let record = serde_json::json!({
        "schema":1,"operation":operation,"outcome":if success {"success"} else {"failure"},
        "uid":unsafe {libc::geteuid()},"release_digest":digest,"request_id":request,
    });
    if let Ok(message) = std::ffi::CString::new(record.to_string()) {
        // The format is constant; user-supplied text is solely a data argument.
        unsafe {
            libc::syslog(
                libc::LOG_AUTHPRIV | libc::LOG_INFO,
                c"feam %s".as_ptr(),
                message.as_ptr(),
            );
        }
    }
}
