use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

const DOCUMENTS_DIR_NAME: &str = "Documents";

pub const LAYOUT: crate::Layout = crate::Layout::Itself;

pub fn app_data_root() -> Option<std::path::PathBuf> {
    crate::user_home()
}

pub fn documents_dir() -> Option<std::path::PathBuf> {
    crate::user_home().map(|h| h.join(DOCUMENTS_DIR_NAME))
}

pub type Held = File;

pub fn lock_dir(dir: &Path) -> std::io::Result<Option<Held>> {
    let f = File::open(dir)?;
    match f.try_lock() {
        Ok(()) => Ok(Some(f)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

pub fn keep_owner_only(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(dir)?.mode();
    if mode & 0o077 == 0 {
        return Ok(());
    }
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode & 0o7700))
}

#[cfg(target_os = "macos")]
const QUARANTINE: &std::ffi::CStr = c"com.apple.quarantine";

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn setxattr(path: *const std::ffi::c_char, name: *const std::ffi::c_char, value: *const std::ffi::c_void, size: usize, position: u32, options: std::ffi::c_int) -> std::ffi::c_int;
    fn getxattr(path: *const std::ffi::c_char, name: *const std::ffi::c_char, value: *mut std::ffi::c_void, size: usize, position: u32, options: std::ffi::c_int) -> isize;
}

#[cfg(target_os = "macos")]
fn c_path(file: &Path) -> std::io::Result<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(file.as_os_str().as_bytes()).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))
}

#[cfg(target_os = "macos")]
pub fn from_outside(file: &Path, now: u64) -> std::io::Result<()> {
    const ENOTSUP: i32 = 45;
    let (path, value) = (c_path(file)?, format!("0081;{now:08x};Galeed;"));
    // SAFETY: both names are NUL-terminated and the value is read for exactly its length.
    if unsafe { setxattr(path.as_ptr(), QUARANTINE.as_ptr(), value.as_ptr().cast(), value.len(), 0, 0) } == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    if e.raw_os_error() == Some(ENOTSUP) { Ok(()) } else { Err(e) }
}

#[cfg(target_os = "macos")]
pub fn is_from_outside(file: &Path) -> std::io::Result<bool> {
    const ENOATTR: i32 = 93;
    let path = c_path(file)?;
    // SAFETY: both names are NUL-terminated; with no buffer only the length is asked for.
    if unsafe { getxattr(path.as_ptr(), QUARANTINE.as_ptr(), std::ptr::null_mut(), 0, 0, 0) } >= 0 {
        return Ok(true);
    }
    let e = std::io::Error::last_os_error();
    if e.raw_os_error() == Some(ENOATTR) { Ok(false) } else { Err(e) }
}

#[cfg(not(target_os = "macos"))]
pub fn from_outside(file: &Path, _: u64) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(file)?.mode();
    if mode & 0o111 == 0 {
        return Ok(());
    }
    match std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode & 0o7666)) {
        Err(e) if matches!(e.kind(), std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::Unsupported) => Ok(()),
        done => done,
    }
}

#[cfg(not(target_os = "macos"))]
pub fn is_from_outside(file: &Path) -> std::io::Result<bool> {
    std::fs::metadata(file).map(|m| m.mode() & 0o111 == 0)
}

pub type Id = (u64, u64);

pub fn file_id(f: &File) -> std::io::Result<Id> {
    f.metadata().map(|m| (m.dev(), m.ino()))
}

pub fn id_at(path: &Path) -> std::io::Result<Id> {
    std::fs::metadata(path).map(|m| (m.dev(), m.ino()))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_file_is_marked_from_outside_and_one_not_there_is_refused() {
        let d = crate::scratch_dir("from-outside");
        let at = d.join("run me.command");
        std::fs::write(&at, b"#!/bin/sh").expect("a file");
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700)).expect("one that runs");
        assert!(!crate::is_from_outside(&at).expect("reads"));
        crate::from_outside(&at, 0x6a5b_4c3d).expect("marked");
        assert!(crate::is_from_outside(&at).expect("reads"));
        assert!(crate::from_outside(&d.join("gone"), 1).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn creating_where_the_user_may_not_write_is_refused() {
        let d = crate::scratch_dir("no-write");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o500)).expect("read-only");
        let at = d.join("secret");
        let mut o = crate::Options::new();
        o.write(true).create_new(true);
        let made = crate::owner_only(&mut o).open(&at);
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).expect("writable again");
        let e = made.err().expect("refused");
        assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(e.to_string().starts_with("open "), "{e}");
        assert!(!at.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_data_directory_is_kept_its_owners_alone() {
        use std::os::unix::fs::MetadataExt;
        let d = crate::scratch_dir("owner-only");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).expect("open to others");
        crate::keep_owner_only(&d).expect("narrowed");
        assert_eq!(std::fs::metadata(&d).unwrap().mode() & 0o777, 0o700);
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o2775)).expect("group-shared, set-group-id");
        let group_kept = std::fs::metadata(&d).unwrap().mode() & 0o7000;
        crate::keep_owner_only(&d).expect("narrowed");
        assert_eq!(std::fs::metadata(&d).unwrap().mode() & 0o7777, group_kept | 0o700, "only the others' and group's bits go");
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o500)).expect("owner read-only");
        crate::keep_owner_only(&d).expect("left as it is");
        assert_eq!(std::fs::metadata(&d).unwrap().mode() & 0o777, 0o500);
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).expect("writable again");
        let _ = std::fs::remove_dir_all(&d);
    }
}
