use crate::{imp, named, sync_dir, user_home, CHILDREN};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Itself,
    AppFolder,
}

pub const LAYOUT: Layout = imp::LAYOUT;

pub const ZIKARON_FOLDER: &str = "ZIKARON";

pub fn app_data_dir_under(root: &Path, layout: Layout) -> std::path::PathBuf {
    match layout {
        Layout::Itself => root.to_path_buf(),
        Layout::AppFolder => root.join(ZIKARON_FOLDER),
    }
}

fn letting_go() -> std::sync::RwLockWriteGuard<'static, ()> {
    CHILDREN.write().unwrap_or_else(|e| e.into_inner())
}

pub fn release(f: std::fs::File) {
    let _turn = letting_go();
    let _ = f.unlock();
    drop(f);
}

pub fn sync_handle(f: &std::fs::File) -> std::io::Result<()> {
    f.sync_all().map_err(|e| named("file sync", "(open handle)", e))
}

pub fn sync_placed(placed: &Path) -> std::io::Result<()> {
    let dir = placed.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    sync_dir(dir, placed)
}

pub const TEST_DIR_HEAD: &str = "galeed-os-";

#[cfg(test)]
pub(crate) fn scratch_dir(tag: &str) -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("{TEST_DIR_HEAD}{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("scratch");
    d
}

pub struct DirLock {
    held: Option<imp::Held>,
}

impl Drop for DirLock {
    fn drop(&mut self) {
        if let Some(f) = self.held.take() {
            release(f);
        }
    }
}

pub fn keep_owner_only(dir: &Path) -> std::io::Result<()> {
    imp::keep_owner_only(dir).map_err(|e| named("owner-only", dir.display(), e))
}

pub fn lock_dir(dir: &Path) -> std::io::Result<Option<DirLock>> {
    imp::lock_dir(dir).map(|h| h.map(|h| DirLock { held: Some(h) })).map_err(|e| named("lock-dir", dir.display(), e))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileId(imp::Id);

pub fn file_id(f: &std::fs::File) -> std::io::Result<FileId> {
    imp::file_id(f).map(FileId)
}

pub fn id_of(path: &Path) -> std::io::Result<FileId> {
    imp::id_at(path).map(FileId)
}

pub fn same_file(id: &FileId, path: &Path) -> bool {
    imp::id_at(path).is_ok_and(|now| now == id.0)
}

pub fn home() -> std::io::Result<std::path::PathBuf> {
    user_home().filter(|h| h.is_absolute()).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "home: the system names no home directory for this user"))
}

pub fn app_data_root() -> std::io::Result<std::path::PathBuf> {
    imp::app_data_root().filter(|h| h.is_absolute()).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "app-data: the system names no place for this user's application data"))
}

pub fn documents_dir() -> Option<std::path::PathBuf> {
    imp::documents_dir().filter(|d| d.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    fn scratch(tag: &str) -> std::path::PathBuf {
        crate::scratch_dir(tag)
    }

    #[test]
    fn creating_under_a_missing_directory_is_said() {
        let d = scratch("parent");
        let at = d.join("absent").join("secret");
        let mut o = Options::new();
        o.write(true).create_new(true);
        let e = owner_only(&mut o).open(&at).err().expect("no parent");
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound);
        assert!(e.to_string().starts_with(&format!("open {}: ", at.display())), "{e}");
        assert!(!d.join("absent").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_contact_machine_data_is_where_each_system_lays_it_out() {
        let root = Path::new("/stand-in/root");
        assert_eq!(app_data_dir_under(root, Layout::Itself), root);
        assert_eq!(app_data_dir_under(root, Layout::AppFolder), root.join(ZIKARON_FOLDER));
    }

    #[test]
    fn a_child_starts_through_the_one_door() {
        let d = scratch("spawn");
        let missing = spawn(&mut std::process::Command::new(d.join("no-such-program"))).err().expect("no such program");
        assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
        let not_runnable = d.join("not-runnable");
        std::fs::write(&not_runnable, b"").expect("a plain file");
        assert!(spawn(&mut std::process::Command::new(&not_runnable)).is_err(), "a file that may not be run is refused");
        drop(letting_go());
        let mut ok = std::process::Command::new(std::env::current_exe().expect("this test binary"));
        ok.arg("--list").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        assert!(spawn(&mut ok).expect("started").wait().expect("ended").success());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_directory_lock_has_one_holder_and_a_placed_name_syncs() {
        let d = scratch("lock");
        let held = lock_dir(&d).unwrap();
        assert!(held.is_some());
        assert!(lock_dir(&d).unwrap().is_none(), "同一刻只一个持有者");
        drop(held);
        assert!(lock_dir(&d).unwrap().is_some(), "放开即可再取");
        std::fs::write(d.join("placed"), b"x").unwrap();
        sync_placed(&d.join("placed")).unwrap();
        assert!(sync_placed(&d.join("absent").join("f")).unwrap_err().to_string().starts_with("directory sync "), "同步失败具名");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_home_is_absolute_or_a_named_failure() {
        match home() {
            Ok(h) => assert!(h.is_absolute()),
            Err(e) => assert!(e.to_string().starts_with("home: ")),
        }
    }

    #[test]
    fn a_path_names_the_same_file_until_it_is_replaced() {
        let d = scratch("same");
        let p = d.join("f");
        let f = std::fs::File::create(&p).unwrap();
        let id = file_id(&f).unwrap();
        assert!(same_file(&id, &p));
        std::fs::write(d.join("g"), b"").unwrap();
        drop(f);
        replace(&d.join("g"), &p).unwrap();
        assert!(!same_file(&id, &p), "换过即不是同一档");
        assert!(!same_file(&id, &d.join("absent")));
        let dir = id_of(&d).unwrap();
        assert!(same_file(&dir, &d) && !same_file(&dir, &p), "目录也有身份");
        assert!(id_of(&d.join("absent")).is_err());
    }

    #[test]
    fn the_documents_are_said_or_absent() {
        assert!(documents_dir().is_none_or(|d| d.is_absolute()));
        match app_data_root() {
            Ok(r) => assert!(r.is_absolute()),
            Err(e) => assert!(e.to_string().starts_with("app-data: ")),
        }
    }
}
