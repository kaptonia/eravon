#![allow(unsafe_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub fn make_executable(path: &Path) -> std::io::Result<()> {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(target_os = "macos")]
pub fn mark_received(path: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    const ENOTSUP: i32 = 45;
    unsafe extern "C" {
        fn setxattr(path: *const std::ffi::c_char, name: *const std::ffi::c_char, value: *const std::ffi::c_void, size: usize, position: u32, options: std::ffi::c_int) -> std::ffi::c_int;
    }
    let c = |b: &[u8]| std::ffi::CString::new(b).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput));
    let (at, name) = (c(path.as_os_str().as_bytes())?, c(super::QUARANTINE.as_bytes())?);
    let value = super::quarantine_of(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    // SAFETY: the path and the name are NUL-terminated, the value is given with its own length, and all three live for the call.
    if unsafe { setxattr(at.as_ptr(), name.as_ptr(), value.as_ptr().cast(), value.len(), 0, 0) } == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    if e.raw_os_error() == Some(ENOTSUP) { Ok(()) } else { Err(e) }
}

#[cfg(not(target_os = "macos"))]
pub fn mark_received(path: &Path) -> std::io::Result<()> {
    let mode = std::fs::metadata(path)?.permissions().mode();
    if super::never_run(mode) == mode {
        return Ok(());
    }
    match std::fs::set_permissions(path, std::fs::Permissions::from_mode(super::never_run(mode))) {
        Err(e) if e.kind() != std::io::ErrorKind::PermissionDenied => Err(e),
        _ => Ok(()),
    }
}

#[cfg(target_os = "macos")]
pub fn mark_of(path: &Path) -> Option<String> {
    let mut c = std::process::Command::new("/usr/bin/xattr");
    c.args(["-p", super::QUARANTINE]).arg(path).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let o = crate::spawn(&mut c).ok()?.wait_with_output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

#[cfg(not(target_os = "macos"))]
pub fn mark_of(path: &Path) -> Option<String> {
    let mode = std::fs::metadata(path).ok()?.permissions().mode();
    (super::never_run(mode) == mode).then(|| format!("{:o}", mode & 0o777))
}

pub fn at_exit(cb: extern "C" fn()) {
    unsafe extern "C" {
        fn atexit(cb: extern "C" fn()) -> std::os::raw::c_int;
    }
    // SAFETY: `atexit` takes a no-argument C callback and keeps it until exit; the caller's callback does not unwind.
    unsafe {
        atexit(cb);
    }
}

pub fn zone_rules() -> Option<super::Zone> {
    let tzif = |b: Vec<u8>| if b.starts_with(b"TZif") { Some(super::Zone::File(b)) } else { None };
    match std::env::var("TZ") {
        Ok(tz) if !tz.trim().is_empty() => {
            let name = tz.trim().trim_start_matches(':');
            let path = if name.starts_with('/') { std::path::PathBuf::from(name) } else { std::path::Path::new("/usr/share/zoneinfo").join(name) };
            match std::fs::read(&path) {
                Ok(b) => tzif(b),
                Err(_) => Some(super::Zone::Rule(name.to_string())),
            }
        }
        _ => std::fs::read("/etc/localtime").ok().and_then(tzif),
    }
}
