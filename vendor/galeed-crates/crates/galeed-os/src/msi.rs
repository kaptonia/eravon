use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

type Handle = u32;

const OPEN_TRANSACT: usize = 1;

const TEMPLATE: u32 = 7;

const TEXT: u32 = 30;

const INSERT_STORAGE: &str = "INSERT INTO `_Storages` (`Name`, `Data`) VALUES (?, ?)";

#[link(name = "msi")]
unsafe extern "system" {
    fn MsiOpenDatabaseW(path: *const u16, persist: *const u16, database: *mut Handle) -> u32;
    fn MsiDatabaseOpenViewW(database: Handle, query: *const u16, view: *mut Handle) -> u32;
    fn MsiViewExecute(view: Handle, record: Handle) -> u32;
    fn MsiViewClose(view: Handle) -> u32;
    fn MsiCreateRecord(fields: u32) -> Handle;
    fn MsiRecordSetStringW(record: Handle, field: u32, value: *const u16) -> u32;
    fn MsiRecordSetStreamW(record: Handle, field: u32, path: *const u16) -> u32;
    fn MsiDatabaseCommit(database: Handle) -> u32;
    fn MsiGetSummaryInformationW(database: Handle, path: *const u16, updates: u32, info: *mut Handle) -> u32;
    fn MsiSummaryInfoSetPropertyW(info: Handle, property: u32, kind: u32, number: i32, time: *mut c_void, text: *const u16) -> u32;
    fn MsiSummaryInfoPersist(info: Handle) -> u32;
    fn MsiCloseHandle(handle: Handle) -> u32;
}

struct Held(Handle);

impl Drop for Held {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { MsiCloseHandle(self.0) };
        }
    }
}

fn text(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn place(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(std::iter::once(0)).collect()
}

fn done(what: &str, code: u32) -> Result<(), String> {
    if code == 0 { Ok(()) } else { Err(format!("{what}: Windows Installer error {code}")) }
}

pub fn add_language(package: &Path, storage: &str, transform: &Path, template: &str) -> Result<(), String> {
    let (package_w, storage_w, transform_w, template_w, insert_w) = (place(package), text(storage), place(transform), text(template), text(INSERT_STORAGE));
    let mut database: Handle = 0;
    done("open the package", unsafe { MsiOpenDatabaseW(package_w.as_ptr(), OPEN_TRANSACT as *const u16, &mut database) })?;
    let database = Held(database);
    {
        let mut view: Handle = 0;
        done("prepare the storage insert", unsafe { MsiDatabaseOpenViewW(database.0, insert_w.as_ptr(), &mut view) })?;
        let view = Held(view);
        let record = Held(unsafe { MsiCreateRecord(2) });
        if record.0 == 0 {
            return Err("make a record: Windows Installer gave no handle".into());
        }
        done("name the storage", unsafe { MsiRecordSetStringW(record.0, 1, storage_w.as_ptr()) })?;
        done("read the transform", unsafe { MsiRecordSetStreamW(record.0, 2, transform_w.as_ptr()) })?;
        done("insert the transform", unsafe { MsiViewExecute(view.0, record.0) })?;
        done("close the insert", unsafe { MsiViewClose(view.0) })?;
    }
    {
        let mut info: Handle = 0;
        done("open the summary", unsafe { MsiGetSummaryInformationW(database.0, std::ptr::null(), 1, &mut info) })?;
        let info = Held(info);
        done("write the languages", unsafe { MsiSummaryInfoSetPropertyW(info.0, TEMPLATE, TEXT, 0, std::ptr::null_mut(), template_w.as_ptr()) })?;
        done("keep the summary", unsafe { MsiSummaryInfoPersist(info.0) })?;
    }
    done("commit the package", unsafe { MsiDatabaseCommit(database.0) })
}
