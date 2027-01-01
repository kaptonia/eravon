use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use zikaron_webread::{Outcome, Question, Served, Table};

use crate::fault::{Fault, R};

pub const WAITS: &str = "the page has not brought this answer yet";

#[derive(Clone, Debug)]
pub struct Want {
    pub key: String,
    pub table: Table,
    pub question: Question,
    pub after_ms: u64,
    pub anew: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch {
    pub key: String,
    pub url: String,
    pub body: Option<Vec<u8>>,
    pub lane: String,
    pub gap_ms: u64,
    pub within_ms: u64,
}

pub type Fetched = Result<(u16, Vec<u8>), &'static str>;

#[derive(Debug, Default)]
pub struct Wants {
    pub chain: Vec<Want>,
    pub fetch: Vec<Fetch>,
}

#[derive(Default)]
struct Open {
    kept: BTreeMap<String, Rc<Outcome>>,
    serves: BTreeMap<String, Vec<Served>>,
    missing: Vec<Want>,
    misses: u64,
    turns: u32,
    fetched: BTreeMap<String, Fetched>,
    fetch: Vec<Fetch>,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

#[derive(Default)]
pub struct Book {
    kept: BTreeMap<String, Rc<Outcome>>,
    serves: BTreeMap<String, Vec<Served>>,
    out: BTreeSet<String>,
    fetched: BTreeMap<String, Fetched>,
}

struct Shut;

impl Drop for Shut {
    fn drop(&mut self) {
        OPEN.with(|o| *o.borrow_mut() = None);
    }
}

fn place_of(table: &Table) -> String {
    format!("{} {} | {}", table.chain, table.nodes.join(" "), table.indexes.join(" "))
}

impl Book {
    pub fn pass<T>(&mut self, work: impl FnOnce() -> T) -> Result<T, Wants> {
        let open = Open { kept: std::mem::take(&mut self.kept), serves: std::mem::take(&mut self.serves), fetched: std::mem::take(&mut self.fetched), ..Open::default() };
        OPEN.with(|o| *o.borrow_mut() = Some(open));
        let shut = Shut;
        let said = work();
        let open = OPEN.with(|o| o.borrow_mut().take()).unwrap_or_default();
        drop(shut);
        (self.kept, self.serves, self.fetched) = (open.kept, open.serves, open.fetched);
        if open.missing.is_empty() && open.fetch.is_empty() {
            return Ok(said);
        }
        Err(Wants { chain: open.missing.into_iter().filter(|w| self.out.insert(w.key.clone())).collect(), fetch: open.fetch.into_iter().filter(|w| self.out.insert(w.key.clone())).collect() })
    }

    pub fn brought(&mut self, want: &Fetch, said: Fetched) {
        self.out.remove(&want.key);
        self.fetched.insert(want.key.clone(), said);
    }

    pub fn waits(&self) -> bool {
        !self.out.is_empty()
    }

    pub fn land(&mut self, want: &Want, said: Outcome) {
        self.out.remove(&want.key);
        self.serves.insert(place_of(&want.table), said.chains.clone());
        self.kept.insert(want.key.clone(), Rc::new(said));
    }
}

fn misses() -> u64 {
    OPEN.with(|o| o.borrow().as_ref().map_or(0, |o| o.misses))
}

pub fn part<T>(work: impl FnOnce() -> T) -> Option<T> {
    let before = misses();
    let said = work();
    (misses() == before).then_some(said)
}

pub(crate) fn is_open() -> bool {
    OPEN.with(|o| o.borrow().is_some())
}

pub(crate) struct Look {
    pub nth: u32,
    pub after_ms: u64,
    pub anew: bool,
}

pub(crate) const FIRST: Look = Look { nth: 0, after_ms: 0, anew: false };

pub(crate) fn asked(table: &Table, question: Question, how: Look) -> R<Rc<Outcome>> {
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let Some(o) = o.as_mut() else { return Err(Fault::Unread("no page is reading".into())) };
        let key = format!("{} {} {} {question:?}", o.turns, how.nth, place_of(table));
        if let Some(said) = o.kept.get(&key) {
            return Ok(said.clone());
        }
        o.misses += 1;
        if !o.missing.iter().any(|w| w.key == key) {
            o.missing.push(Want { key, table: table.clone(), question, after_ms: how.after_ms, anew: how.anew });
        }
        Err(Fault::Unread(WAITS.into()))
    })
}

pub(crate) fn serves(table: &Table) -> Vec<Served> {
    OPEN.with(|o| o.borrow().as_ref().and_then(|o| o.serves.get(&place_of(table)).cloned())).unwrap_or_default()
}

pub fn turns() {
    OPEN.with(|o| {
        if let Some(o) = o.borrow_mut().as_mut() {
            o.turns += 1;
        }
    });
}

pub fn fetched(lane: &str, gap_ms: u64, within_ms: u64, url: &str, body: Option<Vec<u8>>) -> Option<Fetched> {
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let o = o.as_mut()?;
        let key = format!("{} {url} {}", o.turns, String::from_utf8_lossy(body.as_deref().unwrap_or_default()));
        if let Some(said) = o.fetched.get(&key) {
            return Some(said.clone());
        }
        o.misses += 1;
        if !o.fetch.iter().any(|w| w.key == key) {
            o.fetch.push(Fetch { key, url: url.to_string(), body, lane: lane.to_string(), gap_ms, within_ms });
        }
        None
    })
}
