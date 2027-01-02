use crate::air::{Air, Ask};
use crate::keep::{Change, Keep, PAPER};
use crate::ship::{Bought, Says};
use eravon_casepost::host::{Fact, Host, Known, Said, Set, Shelf, Store, Want};
use eravon_casepost::member::Members;
use eravon_casepost::outbox::{File, Outbox, Sealed, Staged};
use eravon_casepost::relay::{Ear, Heard};
use eravon_casepost::wire::Wire as _;
use eravon_casepost::{book, letter, listen, post};
use std::cell::{Cell, RefCell};
use eravon_evidence_case::seal::{seal_for, sealing_why, Pick};
use std::collections::{BTreeMap, BTreeSet};
use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

pub const SEAT: &str = "buyer";
const LONG: Duration = Duration::from_secs(3_600);
const TURNS: usize = 200;
const ASK_AGAIN: u64 = 60;

pub type Picked = Result<Pick, (String, String)>;

pub trait Keys {
    fn address(&self) -> String;
    fn derive(&self, info: &str) -> Option<[u8; 32]>;
    fn sign(&self, text: &str) -> Option<[u8; 65]>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub title: String,
    pub members: Members,
    pub phase: u64,
    pub judge: String,
    pub block: u64,
    pub opened: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct At(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    Connecting,
    Ok,
    Unreachable,
}

impl Live {
    pub fn as_str(self) -> &'static str {
        match self {
            Live::Connecting => "connecting",
            Live::Ok => "ok",
            Live::Unreachable => "unreachable",
        }
    }
}

pub struct Other {
    pub keys: Rc<dyn Keys>,
    pub formers: Vec<Rc<dyn Keys>>,
}

pub struct House {
    keys: Box<dyn Keys>,
    others: Vec<Other>,
    pub me: String,
    pub keep: Rc<Keep>,
    set: RefCell<Option<Set>>,
    widened: RefCell<Option<Set>>,
    cases: RefCell<BTreeMap<String, (Case, At)>>,
    keys_now: RefCell<BTreeMap<(String, u64), Fact<String>>>,
    needs: RefCell<BTreeMap<u64, u64>>,
    tried: RefCell<BTreeMap<u64, At>>,
    live: RefCell<BTreeMap<String, (Live, u64)>>,
    now_ms: Cell<u64>,
    pokes: Cell<u64>,
    turns: Cell<u64>,
    pub pulled: Cell<Option<u64>>,
    bought: RefCell<Vec<Bought>>,
    lodged: RefCell<BTreeSet<String>>,
    picks: RefCell<BTreeMap<(u64, String), (Picked, u64)>>,
    pick_wants: RefCell<BTreeSet<(u64, String)>>,
    says: RefCell<Rc<dyn Says>>,
}

fn key_of(c: &letter::Case) -> String {
    post::case_record(c)
}

fn no_key() -> Said {
    (eravon_casepost::refuse::KEY.to_string(), "the key could not be used".to_string())
}

impl House {
    pub fn poke(&self) {
        self.pokes.set(self.pokes.get() + 1);
        self.turned();
    }

    pub fn bought(&self) -> Vec<Bought> {
        self.bought.borrow().clone()
    }

    pub fn buys(&self, all: Vec<Bought>) {
        *self.bought.borrow_mut() = all;
        self.poke();
    }

    pub fn says(&self) -> Rc<dyn Says> {
        self.says.borrow().clone()
    }

    pub fn speaks(&self, says: Rc<dyn Says>) {
        *self.says.borrow_mut() = says;
    }

    fn turned(&self) {
        self.turns.set(self.turns.get() + 1);
    }

    fn clock(&self, now_ms: u64) {
        self.now_ms.set(self.now_ms.get().max(now_ms));
    }

    pub fn begins(&self, now_ms: u64) -> At {
        self.clock(now_ms);
        At(self.stamp())
    }

    pub fn case_read(&self, c: &letter::Case, read: Case, at: At) {
        self.cases.borrow_mut().insert(key_of(c), (read, at));
        self.poke();
    }

    pub fn case(&self, c: &letter::Case) -> Option<Case> {
        self.cases.borrow().get(&key_of(c)).map(|(c, _)| c.clone())
    }

    pub fn key_read(&self, owner: &str, chain: u64, key: &str, block: u64, at: At) {
        self.keys_now.borrow_mut().insert((owner.to_ascii_lowercase(), chain), Fact { value: key.to_ascii_lowercase(), block, read: at.0 });
        self.poke();
    }

    pub fn tried(&self, chain: u64, at: At) {
        let mut all = self.tried.borrow_mut();
        let last = all.entry(chain).or_insert(at);
        *last = at.max(*last);
        drop(all);
        self.poke();
    }

    fn needs_from(&self, chain: u64, since: u64) {
        let mut all = self.needs.borrow_mut();
        let n = all.entry(chain).or_insert(since);
        *n = since.max(*n);
    }

    fn lacks(&self, chain: u64, since: u64) -> bool {
        self.tried.borrow().get(&chain).is_none_or(|t| t.0 < since)
    }

    pub fn needs(&self) -> Vec<u64> {
        self.needs.borrow().iter().filter(|(c, since)| self.lacks(**c, **since)).map(|(c, _)| *c).collect()
    }

    pub async fn reads(&self, chain: u64) -> u64 {
        let since = self.stamp();
        self.needs_from(chain, since);
        poll_fn(|_| if self.lacks(chain, since) { Poll::Pending } else { Poll::Ready(()) }).await;
        since
    }

    pub fn live_of(&self, url: &str) -> Option<(Live, u64)> {
        self.live.borrow().get(url).copied()
    }

    fn is(&self, url: &str, l: Live) {
        self.live.borrow_mut().insert(url.to_string(), (l, self.now()));
        self.turned();
    }

    pub fn takes_widened(&self) -> Option<Set> {
        self.widened.borrow_mut().take()
    }

    pub fn books(&self) -> Vec<post::Book> {
        self.owners().iter().flat_map(|o| post::books(self, o).unwrap_or_default()).collect()
    }

    pub fn owners(&self) -> Vec<String> {
        std::iter::once(self.me.clone()).chain(self.others.iter().map(|o| o.keys.address().to_ascii_lowercase())).collect()
    }

    pub fn who(&self, venue: &str) -> String {
        let buyer = self.bought.borrow().iter().find(|b| b.at.case.venue.eq_ignore_ascii_case(venue)).map(|b| b.buyer.to_ascii_lowercase());
        let stands = |b: &String| self.others.iter().find(|o| o.keys.address().eq_ignore_ascii_case(b) || o.formers.iter().any(|f| f.address().eq_ignore_ascii_case(b))).map(|o| o.keys.address().to_ascii_lowercase());
        buyer.as_ref().and_then(stands).unwrap_or_else(|| self.me.clone())
    }

    pub fn hands_on(&self, from: &str, to: &str) {
        let (from, to) = (from.to_ascii_lowercase(), to.to_ascii_lowercase());
        for shelf in [Shelf::Post, Shelf::Outbox] {
            for name in Store::names(self, &from, shelf).unwrap_or_default() {
                if Store::fields(self, &to, shelf, &name).is_ok_and(|f| f.is_some()) {
                    continue;
                }
                self.keep.copies(&from, &to, shelf, &name);
            }
        }
        self.poke();
    }

    fn key_for(&self, owner: &str) -> Option<&dyn Keys> {
        if owner.eq_ignore_ascii_case(&self.me) {
            return Some(&*self.keys);
        }
        self.others.iter().flat_map(|o| std::iter::once(&o.keys).chain(&o.formers)).find(|k| k.address().eq_ignore_ascii_case(owner)).map(|k| &**k)
    }
}

fn lodging(instance: &str, manifest: &str) -> String {
    format!("{} {}", instance.to_ascii_lowercase(), manifest.to_ascii_lowercase())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paper {
    pub manifest: Vec<u8>,
    pub files: Vec<File>,
}

impl House {
    pub fn lodges(&self, instance: &str, manifests: impl IntoIterator<Item = String>) {
        let mut new = false;
        for m in manifests {
            let marked = format!("{PAPER}{}/l", eravon_casepost::outbox::record_id(instance, &m));
            new |= self.lodged.borrow_mut().insert(lodging(instance, &m));
            if self.keep.get(&marked).is_none() && self.paper_names(&eravon_casepost::outbox::record_id(instance, &m)).is_some() {
                self.keep.set(vec![(marked, Some(Vec::new()))]);
            }
        }
        if new {
            self.poke();
        }
    }

    pub fn lodged(&self, instance: &str, manifest: &str) -> bool {
        self.lodged.borrow().contains(&lodging(instance, manifest)) || self.keep.get(&format!("{PAPER}{}/l", eravon_casepost::outbox::record_id(instance, manifest))).is_some()
    }

    pub fn pick_read(&self, chain: u64, judge: &str, got: Picked) {
        let at = (chain, judge.to_ascii_lowercase());
        self.pick_wants.borrow_mut().remove(&at);
        self.picks.borrow_mut().insert(at, (got, self.now()));
        self.poke();
    }

    pub fn pick(&self, chain: u64, judge: &str) -> Option<Picked> {
        self.picks.borrow().get(&(chain, judge.to_ascii_lowercase())).map(|(p, _)| p.clone())
    }

    pub fn pick_wanted(&self) -> Option<(u64, String)> {
        self.pick_wants.borrow().iter().next().cloned()
    }

    pub fn wants_pick(&self, chain: u64, judge: &str) {
        self.pick_wants.borrow_mut().insert((chain, judge.to_ascii_lowercase()));
        self.turned();
    }

    pub fn keeps_paper(&self, id: &str, p: &Paper) {
        let names = eravon_casepost::json::Value::Arr(p.files.iter().map(|(n, m, _)| eravon_casepost::json::Value::Arr(vec![eravon_casepost::json::Value::Str(n.clone()), eravon_casepost::json::Value::Str(m.clone())])).collect());
        let mut all: Vec<Change> = vec![(format!("{PAPER}{id}/n"), Some(eravon_casepost::json::wire(&names).into_bytes())), (format!("{PAPER}{id}/m"), Some(p.manifest.clone()))];
        all.extend(p.files.iter().enumerate().map(|(i, (_, _, b))| (format!("{PAPER}{id}/f{i}"), Some(b.clone()))));
        self.keep.set(all);
    }

    fn paper_names(&self, id: &str) -> Option<Vec<(String, String)>> {
        let n = self.keep.get(&format!("{PAPER}{id}/n"))?;
        eravon_casepost::json::parse(&n)?.arr()?.iter().map(|p| Some((p.arr()?.first()?.str()?.to_string(), p.arr()?.get(1)?.str()?.to_string()))).collect()
    }

    pub fn paper(&self, id: &str) -> Option<Paper> {
        let part = |k: String| self.keep.get(&format!("{PAPER}{id}/{k}")).map(|b| b.to_vec());
        let files = self.paper_names(id)?.into_iter().enumerate().map(|(i, (n, m))| Some((n, m, part(format!("f{i}"))?))).collect::<Option<Vec<File>>>()?;
        Some(Paper { manifest: part("m".into())?, files })
    }

    pub fn files_of(&self, s: &Staged) -> u64 {
        self.paper_names(&s.id).map_or(s.plain.len().max(s.sealed.len().saturating_sub(1)), |n| n.len()) as u64
    }

    pub fn drops_paper(&self, id: &str) {
        let head = format!("{PAPER}{id}/");
        self.keep.set(self.keep.under(&head).into_iter().map(|k| (format!("{head}{k}"), None)).collect());
    }
}

impl Store for House {
    fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        self.keep.fields(owner, shelf, name)
    }

    fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        self.keep.part(owner, shelf, name, part)
    }

    fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        self.keep.put(owner, shelf, name, fields, parts)
    }

    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
        self.keep.names(owner, shelf)
    }

    fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said> {
        self.keep.delete(owner, shelf, name)
    }
}

impl eravon_casepost::host::Keys for House {
    fn address(&self, owner: &str) -> Result<String, Said> {
        self.key_for(owner).map(|k| k.address().to_ascii_lowercase()).ok_or_else(no_key)
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        self.key_for(owner).and_then(|k| k.derive(info)).ok_or_else(no_key)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        self.key_for(owner).and_then(|k| k.sign(text)).ok_or_else(no_key)
    }
}

impl Host for House {
    fn set(&self) -> Option<Set> {
        self.set.borrow().clone()
    }

    fn widen(&self, set: &Set) -> Result<(), Said> {
        *self.set.borrow_mut() = Some(set.clone());
        *self.widened.borrow_mut() = Some(set.clone());
        self.turned();
        Ok(())
    }

    fn facts(&self, _owner: &str, case: &letter::Case, since: u64) -> Known<Fact<Members>> {
        if let Some((c, at)) = self.cases.borrow().get(&key_of(case)).filter(|(_, at)| at.0 >= since) {
            return Known::Is(Fact { value: c.members.clone(), block: c.block, read: at.0 });
        }
        if self.bought.borrow().iter().any(|b| b.at.case.venue.eq_ignore_ascii_case(&case.venue)) {
            self.needs_from(case.chain, since);
        }
        Known::NotYet
    }

    fn current(&self, owner: &str, chain: u64, since: u64) -> Known<Fact<String>> {
        if let Some(f) = self.keys_now.borrow().get(&(owner.to_ascii_lowercase(), chain)).filter(|f| f.read >= since) {
            return Known::Is(f.clone());
        }
        self.needs_from(chain, since);
        Known::NotYet
    }

    fn ask(&self, _owner: &str, _want: &Want) {}

    fn locals(&self) -> Vec<(String, String)> {
        self.owners().into_iter().map(|o| (o, SEAT.to_string())).collect()
    }

    fn formers(&self, owner: &str) -> Vec<String> {
        self.others.iter().find(|o| o.keys.address().eq_ignore_ascii_case(owner)).map(|o| o.formers.iter().map(|f| f.address().to_ascii_lowercase()).collect()).unwrap_or_default()
    }

    fn first_opened(&self, _owner: &str, only: Option<&letter::Case>) -> Option<u64> {
        let cases = self.cases.borrow();
        match only {
            Some(c) => cases.get(&key_of(c)).and_then(|(c, _)| c.opened),
            None => cases.values().filter_map(|(c, _)| c.opened).min(),
        }
    }

    fn title(&self, case: &letter::Case) -> String {
        self.case(case).map(|c| c.title).unwrap_or_default()
    }

    fn now(&self) -> u64 {
        self.now_ms.get() / 1000
    }

    fn stamp(&self) -> u64 {
        self.now_ms.get()
    }
}

struct Lodger<'a>(&'a House);

impl Lodger<'_> {
    fn case(&self, s: &Staged) -> Option<Case> {
        self.0.case(&letter::Case::new(s.chain, &s.instance, &s.case_id)?)
    }
}

impl Outbox for Lodger<'_> {
    fn phase(&self, _owner: &str, s: &Staged) -> Known<u64> {
        self.case(s).map_or(Known::NotYet, |c| Known::Is(c.phase))
    }

    fn committed(&self, _owner: &str, s: &Staged, _mine: &[String]) -> Known<bool> {
        if self.0.lodged(&s.instance, &s.manifest) { Known::Is(true) } else { Known::NotYet }
    }

    fn reading(&self, _owner: &str, s: &Staged) -> Known<(Members, String)> {
        self.case(s).map_or(Known::NotYet, |c| Known::Is((c.members, c.judge)))
    }

    fn originals(&self, s: &Staged) -> Option<Vec<File>> {
        self.0.paper(&s.id).map(|p| p.files)
    }

    fn seal(&self, _owner: &str, s: &Staged, files: &[File], judge: &str) -> Sealed {
        let at = (s.chain, judge.to_ascii_lowercase());
        let Some((got, read)) = self.0.picks.borrow().get(&at).cloned() else {
            self.0.wants_pick(s.chain, judge);
            return Sealed::NotYet;
        };
        if sealing_why(&got).is_some() && read + ASK_AGAIN <= self.0.now() {
            self.0.wants_pick(s.chain, judge);
        }
        seal_for(&s.manifest_bytes, files, got)
    }

    fn mine(&self, owner: &str) -> Vec<String> {
        std::iter::once(owner.to_string()).chain(Host::formers(self.0, owner)).collect()
    }
}

type Going = Pin<Box<dyn Future<Output = ()>>>;

pub type Slot<T> = Rc<RefCell<Option<T>>>;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Beat {
    pub asks: Vec<Ask>,
    pub drops: Vec<u64>,
    pub save: Option<Vec<Change>>,
    pub wake_ms: Option<u64>,
    pub stir: bool,
}

pub struct Desk {
    pub house: Rc<House>,
    pub air: Air,
    steps: Vec<Going>,
    behind: Vec<Going>,
    turned: u64,
}

impl Desk {
    pub fn new(keys: Box<dyn Keys>, keep: Rc<Keep>, set: Option<Set>, says: Rc<dyn Says>, last: u64) -> Desk {
        Desk::with(keys, Vec::new(), keep, set, says, last)
    }

    pub fn with(keys: Box<dyn Keys>, others: Vec<Other>, keep: Rc<Keep>, set: Option<Set>, says: Rc<dyn Says>, last: u64) -> Desk {
        let me = keys.address().to_ascii_lowercase();
        keep.belongs_to(&me);
        let house = House {
            keys,
            others,
            me,
            keep: keep.clone(),
            set: RefCell::new(set),
            widened: RefCell::default(),
            cases: RefCell::default(),
            keys_now: RefCell::default(),
            needs: RefCell::default(),
            tried: RefCell::default(),
            live: RefCell::default(),
            now_ms: Cell::new(0),
            pokes: Cell::new(0),
            turns: Cell::new(0),
            pulled: Cell::new(None),
            bought: RefCell::default(),
            lodged: RefCell::default(),
            picks: RefCell::default(),
            pick_wants: RefCell::default(),
            says: RefCell::new(says),
        };
        let mut d = Desk { house: Rc::new(house), air: Air::new(keep, last), steps: Vec::new(), behind: Vec::new(), turned: 0 };
        d.listen();
        d
    }

    pub fn alone(self) -> Desk {
        Desk { air: self.air.clone().one_at_a_time(), behind: Vec::new(), ..self }
    }

    pub fn change_set(&mut self, set: Option<Set>) {
        *self.house.set.borrow_mut() = set;
        self.house.live.borrow_mut().clear();
        self.house.turned();
        self.listen();
    }

    pub fn listens_again(&mut self) {
        self.house.live.borrow_mut().clear();
        self.house.turned();
        self.listen();
    }

    fn listen(&mut self) {
        self.behind.clear();
        let Some(set) = self.house.set().filter(|s| s.on) else { return };
        for url in book::targets(&post::directory(), &set.inbox) {
            self.behind.push(Box::pin(station(self.house.clone(), self.air.clone(), url)));
        }
        self.behind.push(Box::pin(rounds(self.house.clone(), self.air.clone())));
    }

    pub fn start<T: 'static, F: Future<Output = T> + 'static>(&mut self, f: impl FnOnce(Rc<House>, Air) -> F) -> Slot<T> {
        let slot: Slot<T> = Rc::default();
        let (work, put) = (f(self.house.clone(), self.air.clone()), slot.clone());
        self.steps.push(Box::pin(async move {
            let got = work.await;
            *put.borrow_mut() = Some(got);
        }));
        slot
    }

    pub fn beat(&mut self, now_ms: u64, saves: bool) -> Beat {
        self.house.clock(now_ms);
        let mut c = Context::from_waker(Waker::noop());
        for _ in 0..TURNS {
            self.air.at(now_ms);
            let before = (self.steps.len(), self.house.pokes.get(), self.house.keep.turn());
            let mut pending = |g: &mut Going| g.as_mut().poll(&mut c).is_pending();
            self.steps.retain_mut(&mut pending);
            self.behind.retain_mut(&mut pending);
            if before == (self.steps.len(), self.house.pokes.get(), self.house.keep.turn()) {
                break;
            }
        }
        let turned = self.house.turns.get() + self.house.keep.turn();
        let stir = std::mem::replace(&mut self.turned, turned) != turned;
        Beat { asks: self.air.asked(), drops: self.air.dropped(), save: if saves { self.house.keep.going_out() } else { None }, wake_ms: self.air.wake_ms(), stir }
    }

    pub fn hang_up(mut self) -> (Vec<u64>, u64) {
        self.steps.clear();
        self.behind.clear();
        (self.air.dropped(), self.air.last())
    }
}

async fn station(h: Rc<House>, air: Air, url: String) {
    let mut retry = listen::RETRY_FIRST;
    loop {
        h.is(&url, Live::Connecting);
        let owners = h.owners();
        let comms: Vec<[u8; 32]> = owners.iter().flat_map(|o| std::iter::once(o.clone()).chain(Host::formers(&*h, o))).filter_map(|o| book::Me::of(&*h, &o).ok().map(|m| m.comm)).collect();
        if comms.is_empty() {
            return;
        }
        let since = owners.iter().map(|o| post::since(&*h, o, &url)).min().unwrap_or(0);
        let filter = post::live_filter(&comms, since);
        if let Ok(mut ear) = Ear::open(&air, &url, filter, comms.clone(), h.now()).await {
            retry = listen::RETRY_FIRST;
            while let Ok(heard) = ear.take(LONG).await {
                let mut wraps = Vec::new();
                for x in heard {
                    match x {
                        Heard::Wrap(e) => wraps.push(e),
                        Heard::CaughtUp => {
                            post::caught_up(&*h, &url);
                            h.is(&url, Live::Ok);
                            h.pulled.set(Some(h.now()));
                        }
                    }
                }
                if !wraps.is_empty() && post::take_pushed_over(&air, &*h, wraps).await.is_ok_and(|n| n > 0) {
                    h.pulled.set(Some(h.now()));
                }
            }
        }
        h.is(&url, Live::Unreachable);
        air.until(air.now_ms().saturating_add(retry.as_millis() as u64)).await;
        retry = listen::longer(retry);
    }
}

async fn rounds(h: Rc<House>, air: Air) {
    let mut first = true;
    loop {
        let (at, now) = (h.pokes.get(), air.now_ms());
        for o in h.owners() {
            if let Some(set) = h.set().filter(|s| s.on) {
                post::publish_told_over(&air, &*h, &o, &set, first).await;
            }
        }
        first = false;
        listen::facts_changed_over(&air, &*h, Some(&Lodger(&h))).await;
        crate::ship::round(&air, &h).await;
        let until = now.saturating_add(listen::TURN_EVERY.as_millis() as u64);
        let mut slept = std::pin::pin!(air.until(until));
        poll_fn(|c| if h.pokes.get() != at { Poll::Ready(()) } else { slept.as_mut().poll(c) }).await;
    }
}
