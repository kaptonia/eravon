use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use eravon_store::record::Record;

pub const PART_MOST: usize = 256 << 10;
pub const BYTES_MOST: usize = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    len: u64,
    at: std::time::SystemTime,
    node: u64,
}

impl Stands {
    pub fn bytes(&self) -> Vec<u8> {
        let at = self.at.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        [&self.len.to_be_bytes()[..], &at.to_be_bytes()[..], &self.node.to_be_bytes()[..]].concat()
    }
}

#[derive(Clone, Debug)]
pub enum What {
    Record(Record),
    Part(Vec<u8>),
}

impl What {
    fn size(&self) -> usize {
        match self {
            What::Record(r) => 128 + r.fields.iter().map(|(k, v)| 48 + k.len() + v.len()).sum::<usize>() + r.parts.iter().map(|(n, _)| 32 + n.len()).sum::<usize>(),
            What::Part(b) => 64 + b.len(),
        }
    }
}

struct One {
    folder: Stands,
    path: PathBuf,
    file: Stands,
    what: What,
}

#[derive(Default)]
struct Held {
    by: BTreeMap<PathBuf, BTreeMap<String, One>>,
    bytes: usize,
}

static HELD: Mutex<Held> = Mutex::new(Held { by: BTreeMap::new(), bytes: 0 });

fn held() -> std::sync::MutexGuard<'static, Held> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn open() -> bool {
    eravon_seal::keybox::with_master(|_| ()).is_ok()
}

type Named = Option<([u8; 32], std::sync::Arc<crate::names::NameKey>)>;

fn named_held() -> std::sync::MutexGuard<'static, Named> {
    static HELD: Mutex<Named> = Mutex::new(None);
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn name_key() -> Result<std::sync::Arc<crate::names::NameKey>, crate::fault::Fault> {
    let Ok(of) = eravon_seal::keybox::with_master(|mk| eravon::cryptox::sha256(mk)) else { return Ok(std::sync::Arc::new(crate::names::key()?)) };
    if let Some((_, k)) = named_held().as_ref().filter(|(was, _)| *was == of) {
        return Ok(k.clone());
    }
    let k = std::sync::Arc::new(crate::names::key()?);
    *named_held() = Some((of, k.clone()));
    if !open() {
        *named_held() = None;
    }
    Ok(k)
}

pub fn of(p: &Path) -> Option<Stands> {
    let m = std::fs::metadata(p).ok()?;
    #[cfg(unix)]
    let node = std::os::unix::fs::MetadataExt::ino(&m);
    #[cfg(not(unix))]
    let node = 0;
    Some(Stands { len: if m.is_dir() { 0 } else { m.len() }, at: m.modified().ok()?, node })
}

pub fn take(dir: &Path, name: &str) -> Option<(PathBuf, What)> {
    if !open() {
        let_go();
        return None;
    }
    let (folder, path, file) = held().by.get(dir).and_then(|m| m.get(name)).map(|o| (o.folder, o.path.clone(), o.file))?;
    crate::reads::touch();
    if of(dir) != Some(folder) || of(&path) != Some(file) {
        return None;
    }
    held().by.get(dir).and_then(|m| m.get(name)).filter(|o| o.file == file).map(|o| (path, o.what.clone()))
}

pub fn keep(dir: &Path, name: &str, folder: Option<Stands>, path: &Path, file: Option<Stands>, what: What) {
    let (Some(folder), Some(file)) = (folder, file) else { return };
    if of(dir) != Some(folder) || of(path) != Some(file) {
        return;
    }
    let size = what.size();
    let mut h = held();
    if !open() {
        return;
    }
    if let Some(was) = h.by.get_mut(dir).and_then(|m| m.remove(name)) {
        h.bytes = h.bytes.saturating_sub(was.what.size());
    }
    if h.bytes + size > BYTES_MOST {
        return;
    }
    h.bytes += size;
    h.by.entry(dir.to_path_buf()).or_default().insert(name.to_string(), One { folder, path: path.to_path_buf(), file, what });
}

fn drop_held(dir: &Path) {
    let mut h = held();
    if let Some(m) = h.by.remove(dir) {
        h.bytes = h.bytes.saturating_sub(m.values().map(|o| o.what.size()).sum());
    }
}

pub fn forget(dir: &Path) {
    crate::round::wrote_at(dir);
    drop_held(dir);
}

pub fn forget_file(path: &Path) {
    crate::round::wrote_at(path);
    path.parent().into_iter().chain([path]).for_each(drop_held);
}

pub fn let_go() {
    crate::round::wrote();
    crate::settling::let_go();
    eravon_chain::recall::let_go();
    *named_held() = None;
    let mut h = held();
    h.by.clear();
    h.bytes = 0;
    drop(h);
    *register_held() = None;
    *worked_held() = Worked::default();
    standing_held().clear();
    derived_held().clear();
    *face_held() = None;
}

type Face = Option<(PathBuf, [Option<Stands>; 2], std::sync::Arc<crate::machine::Machine>)>;

fn face_held() -> std::sync::MutexGuard<'static, Face> {
    static HELD: Mutex<Face> = Mutex::new(None);
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn face() -> Result<std::sync::Arc<crate::machine::Machine>, crate::fault::Fault> {
    let at = crate::machine::sealed_path()?;
    let now = || [of(&at), crate::machine::path().ok().as_deref().and_then(of)];
    let stands = now();
    if let (true, Some((path, was, m))) = (open(), face_held().as_ref()) {
        if *path == at && *was == stands {
            return Ok(m.clone());
        }
    }
    let m = std::sync::Arc::new(crate::machine::read_face()?);
    let mut held = face_held();
    *held = (m.held() && now() == stands && open()).then(|| (at.clone(), stands, m.clone()));
    Ok(m)
}

type Any = std::sync::Arc<dyn std::any::Any + Send + Sync>;

#[derive(Default)]
struct Worked {
    by: BTreeMap<(&'static str, usize, [u64; 2]), Any>,
    bytes: usize,
}

fn worked_held() -> std::sync::MutexGuard<'static, Worked> {
    static HELD: Mutex<Worked> = Mutex::new(Worked { by: BTreeMap::new(), bytes: 0 });
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

fn seen_as(bytes: &[u8]) -> [u64; 2] {
    use std::hash::{BuildHasher as _, RandomState};
    static BY: std::sync::OnceLock<[RandomState; 2]> = std::sync::OnceLock::new();
    let by = BY.get_or_init(|| [RandomState::new(), RandomState::new()]);
    [by[0].hash_one(bytes), by[1].hash_one(bytes)]
}

static WORKED_ANEW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn worked_anew() -> u64 {
    WORKED_ANEW.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn worked<T: Send + Sync + 'static>(what: &'static str, bytes: &[u8], make: impl FnOnce() -> T) -> std::sync::Arc<T> {
    let key = (what, bytes.len(), seen_as(bytes));
    if let Some(Ok(got)) = worked_held().by.get(&key).cloned().map(|x| x.downcast::<T>()) {
        return got;
    }
    WORKED_ANEW.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let made = std::sync::Arc::new(make());
    let mut h = worked_held();
    if !open() || bytes.len() > PART_MOST {
        return made;
    }
    if h.bytes + bytes.len() > BYTES_MOST / 4 {
        *h = Worked::default();
    }
    h.bytes += bytes.len();
    h.by.insert(key, made.clone());
    made
}

type Standing = BTreeMap<(&'static str, PathBuf), (Stands, Any)>;

fn standing_held() -> std::sync::MutexGuard<'static, Standing> {
    static HELD: Mutex<Standing> = Mutex::new(BTreeMap::new());
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn standing<T: Send + Sync + 'static, E>(what: &'static str, path: &Path, make: impl FnOnce() -> Result<T, E>) -> Result<std::sync::Arc<T>, E> {
    let stands = of(path);
    let key = (what, path.to_path_buf());
    if let (true, Some(now)) = (open(), stands) {
        if let Some(Ok(got)) = standing_held().get(&key).filter(|(was, _)| *was == now).map(|(_, x)| x.clone().downcast::<T>()) {
            crate::reads::touch();
            return Ok(got);
        }
    }
    let made = std::sync::Arc::new(make()?);
    let mut held = standing_held();
    match stands.filter(|s| of(path) == Some(*s) && open()) {
        Some(s) => held.insert(key, (s, made.clone())),
        None => held.remove(&key),
    };
    Ok(made)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    open: bool,
    at: [Option<Stands>; 2],
}

pub fn keys_stand(machine: &Path) -> Keys {
    Keys { open: open(), at: [of(&machine.join(crate::places::keybox_file())), crate::register::path().ok().as_deref().and_then(of)] }
}

struct Made([u8; 32]);

impl Drop for Made {
    fn drop(&mut self) {
        self.0.iter_mut().for_each(|b| *b = 0);
        std::hint::black_box(&self.0);
    }
}

type Derived = BTreeMap<(PathBuf, String, String), (Keys, Made)>;

fn derived_held() -> std::sync::MutexGuard<'static, Derived> {
    static HELD: Mutex<Derived> = Mutex::new(BTreeMap::new());
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

static DERIVED_ANEW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn derived_anew() -> u64 {
    DERIVED_ANEW.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn derived<E>(machine: &Path, address: &str, info: &str, make: impl FnOnce() -> Result<[u8; 32], E>) -> Result<[u8; 32], E> {
    let stands = keys_stand(machine);
    let key = (machine.to_path_buf(), address.to_ascii_lowercase(), info.to_string());
    if let Some((_, k)) = derived_held().get(&key).filter(|(was, _)| stands.open && *was == stands) {
        return Ok(k.0);
    }
    DERIVED_ANEW.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let made = make()?;
    let mut held = derived_held();
    if stands.open && stands.at.iter().all(Option::is_some) && keys_stand(machine) == stands {
        held.insert(key, (stands, Made(made)));
    }
    Ok(made)
}

const ALONE: &str = "";

pub fn take_file(path: &Path) -> Option<Vec<u8>> {
    match take(path, ALONE) {
        Some((_, What::Part(b))) => Some(b),
        _ => None,
    }
}

pub fn keep_file(path: &Path, stands: Option<Stands>, bytes: &[u8]) {
    if bytes.len() <= PART_MOST {
        keep(path, ALONE, stands, path, stands, What::Part(bytes.to_vec()));
    }
}

type Register = Option<(PathBuf, Stands, std::sync::Arc<crate::identity::Registry>)>;

fn register_held() -> std::sync::MutexGuard<'static, Register> {
    static HELD: Mutex<Register> = Mutex::new(None);
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn register() -> Result<std::sync::Arc<crate::identity::Registry>, crate::fault::Fault> {
    let path = crate::register::path()?;
    let stands = of(&path);
    let unlocked = open();
    if let (true, Some(now), Some((at, was, reg))) = (unlocked, stands, register_held().as_ref()) {
        if *at == path && *was == now {
            crate::reads::touch();
            crate::trace::mark(crate::feature::Feature::H3);
            return Ok(reg.clone());
        }
    }
    let reg = std::sync::Arc::new(crate::register::read()?.unwrap_or_default());
    let mut held = register_held();
    *held = stands.filter(|s| of(&path) == Some(*s) && open()).map(|s| (path, s, reg.clone()));
    Ok(reg)
}
