use eravon_literals::literals as k7;

pub fn pointer_path(base: &str) -> String {
    std::path::Path::new(base).join(k7::ZIKARON_POINTER_FILE).to_string_lossy().into_owned()
}

pub fn default_dir(base: &str) -> String {
    std::path::Path::new(base).join(k7::ZIKARON_DEFAULT_DIR).to_string_lossy().into_owned()
}

pub fn data_folder(home: &str) -> Result<String, String> {
    folder_from(home, std::env::var_os(k7::ZIKARON_DATA_ENV))
}

pub(crate) fn folder_from(home: &str, named: Option<std::ffi::OsString>) -> Result<String, String> {
    match named.filter(|v| !v.is_empty()).map(std::path::PathBuf::from) {
        None => Ok(folder_in(home)),
        Some(p) if p.is_absolute() => Ok(p.to_string_lossy().into_owned()),
        Some(p) => Err(p.to_string_lossy().into_owned()),
    }
}

#[cfg(windows)]
fn folder_in(home: &str) -> String {
    eravon_os::app_data_dir(std::path::Path::new(home)).with_file_name(k7::ZIKARON_WINDOWS_FOLDER).to_string_lossy().into_owned()
}

#[cfg(not(windows))]
fn folder_in(home: &str) -> String {
    home.to_string()
}

pub fn index_path(machine: &str) -> String {
    format!("{machine}/{}", k7::ZIKARON_INDEX_PATH)
}

pub fn kit_prefix() -> &'static str {
    k7::ZIKARON_KIT_PREFIX
}

pub const F_FORM: &str = "form";

pub fn form() -> &'static str {
    k7::ZIKARON_INDEX_FORM
}

pub const F_KITS: &str = "kits";

pub const F_ID: &str = "id";
pub const F_CREATED: &str = "created";
pub const F_ROOT: &str = "root";
pub const F_CONTENTS: &str = "contents";
pub const F_NOTE: &str = "note_md";
pub const F_LINK: &str = "link";
pub const F_PATH: &str = "path";

pub const F_ONE_TIME: &str = "oneTimeKey";

pub const MEDIA_DEFAULT: &str = "application/octet-stream";

pub const L_MANUAL: &str = "manual";
pub const L_POINTER: &str = "pointer";
pub const L_DEFAULT: &str = "default";
