use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

type Slot = Arc<Mutex<Option<(u64, Arc<dyn Any + Send + Sync>)>>>;

#[derive(Default)]
pub struct Round {
    by: Mutex<HashMap<(&'static str, PathBuf), Slot>>,
}

impl Round {
    pub fn begin() -> Arc<Round> {
        Arc::new(Round::default())
    }

    fn slot(&self, what: &'static str, at: &Path) -> Slot {
        self.by.lock().unwrap_or_else(|e| e.into_inner()).entry((what, at.to_path_buf())).or_default().clone()
    }

    fn clear(&self) {
        self.by.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

thread_local! {
    static HERE: RefCell<Option<Arc<Round>>> = const { RefCell::new(None) };
}

static WROTE: AtomicU64 = AtomicU64::new(0);
static OPENED: AtomicU64 = AtomicU64::new(0);
static LISTED: AtomicU64 = AtomicU64::new(0);

pub(crate) fn opened() {
    OPENED.fetch_add(1, Ordering::SeqCst);
}

pub(crate) fn listed() {
    LISTED.fetch_add(1, Ordering::SeqCst);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reads {
    pub records: u64,
    pub boxes: u64,
}

pub fn reads() -> Reads {
    Reads { records: OPENED.load(Ordering::SeqCst), boxes: LISTED.load(Ordering::SeqCst) }
}

const PLACES_MOST: usize = 1024;

#[derive(Default)]
struct Writes {
    all: u64,
    at: std::collections::BTreeMap<PathBuf, u64>,
}

static WRITES: Mutex<Writes> = Mutex::new(Writes { all: 0, at: std::collections::BTreeMap::new() });

fn writes() -> std::sync::MutexGuard<'static, Writes> {
    WRITES.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn wrote() {
    let mut w = writes();
    w.all = WROTE.fetch_add(1, Ordering::SeqCst) + 1;
    w.at.clear();
}

pub(crate) fn wrote_at(path: &Path) {
    let mut w = writes();
    let n = WROTE.fetch_add(1, Ordering::SeqCst) + 1;
    if w.at.len() >= PLACES_MOST {
        w.all = n;
        w.at.clear();
        return;
    }
    w.at.insert(path.to_path_buf(), n);
}

fn stands_since(n: u64, at: &Path) -> bool {
    let w = writes();
    w.all <= n && !w.at.iter().any(|(p, m)| *m > n && (p.starts_with(at) || at.starts_with(p)))
}

struct Back(Option<Arc<Round>>);

impl Drop for Back {
    fn drop(&mut self) {
        let was = self.0.take();
        HERE.with(|h| *h.borrow_mut() = was);
    }
}

pub fn within<R>(round: &Arc<Round>, f: impl FnOnce() -> R) -> R {
    let _back = Back(HERE.with(|h| h.borrow_mut().replace(round.clone())));
    f()
}

pub fn once<T: Clone + Send + Sync + 'static, E>(what: &'static str, at: &Path, make: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    once_while(what, at, |n| WROTE.load(Ordering::SeqCst) == n, make)
}

pub fn once_in<T: Clone + Send + Sync + 'static, E>(what: &'static str, at: &Path, make: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    once_while(what, at, |n| stands_since(n, at), make)
}

fn once_while<T: Clone + Send + Sync + 'static, E>(what: &'static str, at: &Path, stands: impl Fn(u64) -> bool, make: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    let Some(round) = HERE.with(|h| h.borrow().clone()) else { return make() };
    if !crate::kept::open() {
        round.clear();
        return make();
    }
    let slot = round.slot(what, at);
    let mut held = slot.lock().unwrap_or_else(|e| e.into_inner());
    let now = WROTE.load(Ordering::SeqCst);
    if let Some(got) = held.as_ref().filter(|(w, _)| stands(*w)).and_then(|(_, x)| x.downcast_ref::<T>()) {
        return Ok(got.clone());
    }
    let got = make()?;
    *held = Some((now, Arc::new(got.clone())));
    Ok(got)
}
