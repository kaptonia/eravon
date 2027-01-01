use crate::web::Web;
use eravon_buyer::page::check::On;
use eravon_chain_page::book::Book;
use eravon_chain_page::drive::{Errand, Reader, Reading};
use eravon_chain_page::endpoints::Table;
use eravon_chain_page::table::{Indexes, Kin};
use eravon_web_post::{Ask, What};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use zikaron_webread::{Came, Request};

const FIRST_TICKET: u64 = 1 << 40;
const ANSWER_MOST: u64 = 8 << 20;
const JSON: (&str, &str) = ("Content-Type", "application/json");

pub enum Heard {
    Said(u16, Vec<u8>),
    Late,
    Broke,
}

type Then<T> = Box<dyn FnOnce(&mut Web, T)>;

struct Beat {
    ask: Vec<(u64, What)>,
    drop: Vec<u64>,
    wake_ms: Option<u64>,
    over: bool,
}

trait Job {
    fn beat(&mut self, now_ms: u64, answer: Option<(u64, Heard)>) -> Beat;
    fn end(self: Box<Self>, web: &mut Web);
    fn leave(self: Box<Self>) -> Vec<u64>;
}

struct Chain<T> {
    reading: Reading<T>,
    said: Option<Option<T>>,
    then: Box<dyn FnOnce(&mut Web, Option<T>, Book)>,
}

fn posted(r: Request) -> (u64, What) {
    (r.ticket, What::Post { url: r.url, headers: vec![(JSON.0, JSON.1.to_string())], body: r.body, most: ANSWER_MOST, within_ms: r.within_ms })
}

fn fetched(e: Errand) -> (u64, What) {
    let most = eravon_literals::constants::COW_MAX_BYTES as u64 + 1;
    let what = match e.body {
        Some(body) => What::Post { url: e.url, headers: vec![(JSON.0, JSON.1.to_string())], body, most, within_ms: e.within_ms },
        None => What::Get { url: e.url, headers: Vec::new(), most, idle_ms: e.within_ms },
    };
    (e.ticket, what)
}

impl<T> Job for Chain<T> {
    fn beat(&mut self, now_ms: u64, answer: Option<(u64, Heard)>) -> Beat {
        let came = |h| match h {
            Heard::Said(status, body) => Came::Answer { status, body },
            Heard::Late => Came::Late,
            Heard::Broke => Came::Cut("cut".into()),
        };
        let b = self.reading.beat(now_ms, answer.map(|(t, h)| (t, came(h))));
        let over = b.done.is_some();
        self.said = b.done.map(Result::ok);
        Beat { ask: b.ask.into_iter().map(posted).chain(b.fetch.into_iter().map(fetched)).collect(), drop: b.drop, wake_ms: b.wake_ms, over }
    }

    fn end(self: Box<Self>, web: &mut Web) {
        let said = self.said.flatten();
        (self.then)(web, said, self.reading.into_book());
    }

    fn leave(self: Box<Self>) -> Vec<u64> {
        self.reading.leave()
    }
}

struct Sent {
    what: Option<What>,
    out: bool,
    said: Option<Heard>,
    then: Then<Heard>,
}

impl Job for Sent {
    fn beat(&mut self, _now_ms: u64, answer: Option<(u64, Heard)>) -> Beat {
        self.out |= self.what.is_some();
        self.said = answer.map(|(_, h)| h);
        Beat { ask: self.what.take().map(|w| (0, w)).into_iter().collect(), drop: Vec::new(), wake_ms: None, over: self.said.is_some() }
    }

    fn end(self: Box<Self>, web: &mut Web) {
        (self.then)(web, self.said.unwrap_or(Heard::Broke));
    }

    fn leave(self: Box<Self>) -> Vec<u64> {
        if self.out { vec![0] } else { Vec::new() }
    }
}

type At = (Box<dyn Job>, Option<u64>, Option<(u64, Heard)>);

#[derive(Default)]
pub(crate) struct Reads {
    reader: Reader,
    jobs: BTreeMap<u64, At>,
    out: BTreeMap<u64, (u64, u64)>,
    ids: u64,
    tickets: u64,
}

impl Reads {
    pub fn wake_ms(&self) -> Option<u64> {
        self.jobs.values().filter_map(|(_, w, _)| *w).min()
    }

    fn ticket_of(&self, job: u64, theirs: u64) -> Option<u64> {
        self.out.iter().find(|(_, x)| **x == (job, theirs)).map(|(t, _)| *t)
    }
}

pub struct Slot<T>(Rc<RefCell<Option<T>>>);

impl<T> Slot<T> {
    pub fn pair() -> (Slot<T>, Slot<T>) {
        let at = Rc::new(RefCell::new(None));
        (Slot(at.clone()), Slot(at))
    }

    pub fn put(&self, x: T) {
        *self.0.borrow_mut() = Some(x);
    }

    pub fn take(&self) -> Option<T> {
        self.0.borrow_mut().take()
    }
}

impl Web {
    fn job(&mut self, job: Box<dyn Job>) -> u64 {
        self.reads.ids += 1;
        self.reads.jobs.insert(self.reads.ids, (job, Some(0), None));
        self.reads.ids
    }

    pub(crate) fn read<T: 'static>(&mut self, work: impl FnMut() -> T + 'static, then: impl FnOnce(&mut Web, Option<T>) + 'static) -> u64 {
        self.read_on(Book::default(), work, move |w, said, _| then(w, said))
    }

    pub(crate) fn read_on<T: 'static>(&mut self, book: Book, work: impl FnMut() -> T + 'static, then: impl FnOnce(&mut Web, Option<T>, Book) + 'static) -> u64 {
        let reading = Reading::resumed(&self.reads.reader, book, work);
        self.job(Box::new(Chain { reading, said: None, then: Box::new(then) }))
    }

    pub(crate) fn read_into<T: 'static>(&mut self, work: impl FnMut() -> T + 'static) -> Slot<Option<T>> {
        let (at, put) = Slot::pair();
        self.read(work, move |_, said| put.put(said));
        at
    }

    pub(crate) fn post(&mut self, url: &str, body: Vec<u8>, within_ms: u64, then: impl FnOnce(&mut Web, Heard) + 'static) -> u64 {
        let what = What::Post { url: url.to_string(), headers: vec![(JSON.0, JSON.1.to_string())], body, most: 1 << 20, within_ms };
        self.asks(what, then)
    }

    pub(crate) fn asks(&mut self, what: What, then: impl FnOnce(&mut Web, Heard) + 'static) -> u64 {
        self.job(Box::new(Sent { what: Some(what), out: false, said: None, then: Box::new(then) }))
    }

    pub(crate) fn drop_job(&mut self, id: u64) {
        if let Some((job, ..)) = self.reads.jobs.remove(&id) {
            for theirs in job.leave() {
                if let Some(t) = self.reads.ticket_of(id, theirs) {
                    self.reads.out.remove(&t);
                    self.drops.push(t);
                }
            }
            self.reads.out.retain(|_, (j, _)| *j != id);
        }
    }

    pub(crate) fn runs(&self, id: Option<u64>) -> bool {
        id.is_some_and(|id| self.reads.jobs.contains_key(&id))
    }

    pub(crate) fn drop_reads(&mut self) {
        for id in self.reads.jobs.keys().copied().collect::<Vec<_>>() {
            self.drop_job(id);
        }
    }

    pub(crate) fn node_said(&mut self, ticket: u64, came: u32, status: u32, body: Vec<u8>) -> bool {
        if ticket < FIRST_TICKET {
            return false;
        }
        if let Some((job, theirs)) = self.reads.out.remove(&ticket)
            && let Some(at) = self.reads.jobs.get_mut(&job)
        {
            let said = match came {
                0 => Heard::Said(u16::try_from(status).unwrap_or(0), body),
                1 => Heard::Late,
                _ => Heard::Broke,
            };
            (at.1, at.2) = (Some(0), Some((theirs, said)));
        }
        true
    }

    pub(crate) fn reads_go_on(&mut self) -> bool {
        let mut any = false;
        while let Some(id) = self.reads.jobs.iter().find(|(_, (_, w, _))| w.is_some_and(|w| w <= self.now_ms)).map(|(id, _)| *id) {
            let Some((mut job, _, answer)) = self.reads.jobs.remove(&id) else { break };
            let b = job.beat(self.now_ms, answer);
            for theirs in b.drop {
                if let Some(t) = self.reads.ticket_of(id, theirs) {
                    self.reads.out.remove(&t);
                    self.drops.push(t);
                }
            }
            for (theirs, what) in b.ask {
                let ticket = FIRST_TICKET + self.reads.tickets;
                self.reads.tickets += 1;
                self.reads.out.insert(ticket, (id, theirs));
                self.asks.push(Ask { ticket, what });
            }
            self.stir = true;
            if b.over {
                self.reads.out.retain(|_, (j, _)| *j != id);
                job.end(self);
                any = true;
            } else {
                self.reads.jobs.insert(id, (job, b.wake_ms.map(|w| w.max(self.now_ms + 1)), None));
            }
        }
        any
    }

    pub(crate) fn nodes_on(&self, chain: u64) -> Vec<String> {
        let site = self.site.as_ref().and_then(|s| s.chain(chain)).map(|c| c.nodes.clone()).unwrap_or_default();
        site.into_iter().chain(self.own_nodes(chain)).collect()
    }

    pub(crate) fn on(&self, chain: u64) -> Option<On> {
        let all: Vec<(u64, Vec<String>, Option<String>)> = self.site.as_ref()?.chains.iter().map(|c| (c.id, self.nodes_on(c.id), c.logs.clone())).collect();
        let all = std::sync::Arc::new(all);
        Some(On { table: table(&all, chain)?, registries: self.judges.clone() })
    }
}

type Tables = std::sync::Arc<Vec<(u64, Vec<String>, Option<String>)>>;

fn table(all: &Tables, chain: u64) -> Option<Table> {
    let (_, nodes, logs) = all.iter().find(|(c, ..)| *c == chain)?;
    let logs: Vec<&str> = logs.iter().map(String::as_str).collect();
    let kin = all.clone();
    let t = Table::new(chain, nodes.clone()).ok()?;
    Some(t.with_indexes(Indexes::written(chain, &logs)).with_kin(Kin::of(move |c| table(&kin, c))))
}
