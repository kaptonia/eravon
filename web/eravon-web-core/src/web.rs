use crate::entry::Arrival;
use crate::host::Host;
use crate::pay::Placed;
use crate::recovery::Inside;
use crate::safe::{self, Entropy, Handed, Kdf, Lack, Open, Safe};
use crate::say::{bool_of, maybe, num_of, obj, say, str_of, text, Lang, Secret, Word};
use crate::shelf::{Change, Shelf};
use crate::site::Site;
use eravon_galeed::vault::Key;
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_web_post::{Ask, Came, Desk};
use std::collections::{BTreeMap, VecDeque};

const HELD_MOST: usize = 256 << 20;

pub(crate) type Work = Box<dyn FnOnce(&mut Web) -> Go>;
pub(crate) type After = Box<dyn FnOnce(&mut Web, bool) -> Go>;
type Later = Box<dyn FnOnce(&mut Web, bool)>;
pub(crate) type Check = Box<dyn FnMut(&mut Web) -> Option<Go>>;

pub(crate) enum Go {
    Done(Reply),
    Then(Work),
    Save(Vec<Change>, After),
    Give(String, Vec<u8>, After),
    Wait(Check),
}

enum Doing {
    Work(Work),
    Saving(u64, Vec<Change>, After),
    Giving(u64, After),
    Waiting(Check),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Push,
    Replace,
    Clear,
    Back,
}

impl How {
    fn as_str(self) -> &'static str {
        match self {
            How::Push => "push",
            How::Replace => "replace",
            How::Clear => "clear",
            How::Back => "back",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args {
    pub flow: Option<String>,
    pub p: Option<String>,
    pub n: Option<u64>,
    pub o: Option<u64>,
    pub i: Option<u64>,
    pub left: Option<u64>,
    pub from: Option<String>,
    pub kind: Option<String>,
    pub seat: Option<String>,
    pub m: Option<String>,
    pub k: Option<u64>,
    pub chain: Option<u64>,
}

impl Args {
    pub fn read(v: &Raw) -> Args {
        Args { flow: str_of(v, "flow"), p: str_of(v, "p"), n: num_of(v, "n"), o: num_of(v, "o"), i: num_of(v, "i"), left: num_of(v, "left"), from: str_of(v, "from"), kind: str_of(v, "kind"), seat: str_of(v, "seat"), m: str_of(v, "m"), k: num_of(v, "k"), chain: num_of(v, "chain") }
    }

    pub fn carried(&self) -> Args {
        Args { left: None, ..self.clone() }
    }

    pub fn flow(&self, flow: &str) -> Args {
        Args { flow: Some(flow.to_string()), ..self.carried() }
    }

    pub fn left(&self, left: u32) -> Args {
        Args { left: Some(left.into()), ..self.clone() }
    }

    pub fn is(&self, flow: &str) -> bool {
        self.flow.as_deref() == Some(flow)
    }

    fn out(&self) -> Out {
        let mut m = Vec::new();
        for (k, v) in [("flow", &self.flow), ("from", &self.from), ("kind", &self.kind), ("m", &self.m), ("p", &self.p), ("seat", &self.seat)] {
            if let Some(v) = v {
                m.push((k, text(v.clone())));
            }
        }
        for (k, v) in [("i", self.i), ("k", self.k), ("n", self.n), ("o", self.o), ("left", self.left), ("chain", self.chain)] {
            if let Some(v) = v {
                m.push((k, Out::N(v)));
            }
        }
        Out::O(m)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub code: String,
    pub detail: String,
}

impl Trouble {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Trouble {
        Trouble { code: code.into(), detail: detail.into() }
    }
}

impl From<Lack> for Trouble {
    fn from(l: Lack) -> Trouble {
        Trouble::new(l.code(), l.detail())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub applied: String,
    pub ok: bool,
    pub goto: Option<String>,
    pub how: Option<How>,
    pub args: Args,
    pub hit: Option<bool>,
    pub fault: Option<Trouble>,
    pub toast: bool,
    pub leave: Option<String>,
}

impl Reply {
    pub fn to(goto: String, how: How, args: Args) -> Reply {
        Reply { ok: true, goto: Some(goto), how: Some(how), args, ..Reply::default() }
    }

    pub fn stay() -> Reply {
        Reply { ok: true, ..Reply::default() }
    }

    pub fn back() -> Reply {
        Reply { ok: true, how: Some(How::Back), ..Reply::default() }
    }

    pub fn failed(self) -> Reply {
        Reply { ok: false, ..self }
    }

    pub fn trouble(self, t: Trouble) -> Reply {
        Reply { ok: false, fault: Some(t), toast: true, ..self }
    }

    pub fn out(&self, lang: Lang) -> Vec<(&'static str, Out)> {
        let mut m = vec![("applied", text(self.applied.clone())), ("ok", Out::B(self.ok))];
        if let Some(how) = self.how {
            m.push(("how", text(how.as_str())));
        }
        if let Some(goto) = &self.goto {
            m.push(("goto", text(goto.clone())));
            m.push(("args", self.args.out()));
        }
        if let Some(to) = &self.leave {
            m.push(("leave", text(to.clone())));
        }
        if let Some(hit) = self.hit {
            m.push(("hit", Out::B(hit)));
        }
        if let Some(t) = &self.fault {
            m.push(("fault", obj(vec![("code", text(t.code.clone())), ("detail", text(t.detail.clone()))])));
            if self.toast {
                m.push(("toast", obj(vec![("tone", text("bad")), ("head", text(say(Word::FirstFailed, lang))), ("next", text(say(Word::FaultNextWorkerPanicked, lang))), ("detail", text(format!("{}: {}", t.code, t.detail)))])));
            }
        }
        m
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Save {
    pub id: u64,
    pub changes: Vec<Change>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Give {
    pub id: u64,
    pub name: String,
    pub kind: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Done {
    #[default]
    No,
    Yes,
    Said(Reply),
}

#[derive(Debug, Default)]
pub struct Turn {
    pub wake_ms: Option<u64>,
    pub done: Done,
    pub save: Option<Save>,
    pub give: Option<Give>,
    pub ask: Vec<Ask>,
    pub drop: Vec<u64>,
    pub stir: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stepped {
    pub reply: Reply,
    pub more: bool,
}

pub(crate) struct Fresh {
    pub entropy: Entropy,
    pub words: Vec<String>,
    pub picks: Vec<usize>,
    pub bad: Vec<usize>,
    pub shown: bool,
    pub seen: bool,
    pub checked: bool,
}

impl Drop for Fresh {
    fn drop(&mut self) {
        self.words.iter_mut().for_each(|w| drop(Secret::new(std::mem::take(w))));
    }
}

pub(crate) struct Unshut {
    pub inside: Inside,
    pub kdf: Kdf,
    pub key: Key,
    pub name: String,
}

#[derive(Default)]
pub(crate) struct Hold {
    pub fresh: Option<Fresh>,
    pub brought: Option<Entropy>,
    pub bad_word: Option<usize>,
    pub file: Option<(String, Vec<u8>)>,
    pub unshut: Option<Unshut>,
    pub verify: Option<&'static str>,
    pub looked: bool,
    pub merged: usize,
    pub shown: Option<Vec<String>>,
    pub pin_left: Option<u32>,
    pub recovered: bool,
    pub form: crate::ship::Form,
    pub chat: crate::chat::Look,
    pub stations: crate::post::Looked,
    pub proof: crate::proof::Picked,
    pub quick: bool,
    pub complaint: crate::complaint::Complaint,
    pub exporting: crate::export::Exporting,
    pub quoting: Option<crate::proof::Quoting>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Absent,
    Locked,
    Dead,
    Damaged,
    Open,
}

#[derive(Default)]
pub(crate) struct Place {
    pub persisted: Option<bool>,
    pub ios_tab: bool,
    pub blocked: bool,
}

pub(crate) struct Prefs {
    pub auto_lock: bool,
    pub minutes: u32,
    pub utc: bool,
}

impl Prefs {
    fn read(shelf: &Shelf) -> Prefs {
        use eravon_literals::constants::{AUTO_LOCK_DEFAULT_MINUTES, AUTO_LOCK_DEFAULT_ON, IDLE_MINUTES};
        let v = shelf.get(safe::PREFS).and_then(|b| read_raw(b).ok()).unwrap_or(Raw::Null);
        Prefs {
            auto_lock: bool_of(&v, "autoLock").unwrap_or(AUTO_LOCK_DEFAULT_ON),
            minutes: num_of(&v, "minutes").and_then(|m| u32::try_from(m).ok()).filter(|m| IDLE_MINUTES.contains(m)).unwrap_or(AUTO_LOCK_DEFAULT_MINUTES),
            utc: bool_of(&v, "utc").unwrap_or(false),
        }
    }

    pub fn change(&self) -> Change {
        (safe::PREFS.to_string(), Some({
            let mut m = vec![("autoLock", Out::B(self.auto_lock)), ("minutes", Out::N(self.minutes.into()))];
            if self.utc {
                m.push(("utc", Out::B(true)));
            }
            write(&obj(m))
        }))
    }
}

pub struct Web {
    pub(crate) host: Host,
    pub(crate) shelf: Shelf,
    pub(crate) version: String,
    pub(crate) now_ms: u64,
    touched_ms: u64,
    pub(crate) lang: Lang,
    pub(crate) site: Option<Site>,
    pub(crate) fatal: Option<Trouble>,
    pub(crate) arrival: Arrival,
    pub(crate) place: Place,
    pub(crate) states: BTreeMap<&'static str, &'static str>,
    pub(crate) safe: Option<Safe>,
    pub(crate) damaged: Option<String>,
    pub(crate) handed: Option<Handed>,
    pub(crate) open: Option<Open>,
    pub(crate) hold: Hold,
    pub(crate) prefs: Prefs,
    pub(crate) placed: Option<Placed>,
    pub(crate) here: String,
    doing: Option<Doing>,
    doing_name: String,
    said: Option<Reply>,
    saves: VecDeque<Save>,
    out: Option<u64>,
    behind: Option<(u64, Vec<Change>)>,
    give: Option<Give>,
    pub(crate) desk: Option<Desk>,
    last: u64,
    pub(crate) reads: crate::reads::Reads,
    pub(crate) book: Vec<crate::book::Order>,
    pub(crate) ways: BTreeMap<String, crate::book::Way>,
    pub(crate) quiet: BTreeMap<u64, Vec<Change>>,
    afters: BTreeMap<u64, Later>,
    pub(crate) outgoing: crate::sent::Outgoing,
    pub(crate) after: crate::after::After,
    pub(crate) purse: crate::purse::Purse,
    pub(crate) checkouts: BTreeMap<String, crate::checkout::Checkout>,
    pub(crate) paying_link: Option<String>,
    pub(crate) paying_order: Option<String>,
    pub(crate) entry_fail: Option<(&'static str, String)>,
    pub(crate) way_in: crate::gate::WayIn,
    pub(crate) many: crate::many::Many,
    pub(crate) seen: BTreeMap<String, crate::gate::Seen>,
    pub(crate) handing: crate::gate::Handing,
    pub(crate) lists: crate::orders::Lists,
    pub(crate) order_n: usize,
    pub(crate) inside: crate::order::Inside,
    pub(crate) net: crate::net::Net,
    pub(crate) restore: crate::restore::Restore,
    pub(crate) zone: Option<i32>,
    pub(crate) here_ms: u64,
    pub(crate) judges: Vec<String>,
    pub(crate) asks: Vec<Ask>,
    pub(crate) drops: Vec<u64>,
    pub(crate) stir: bool,
    wake_ms: Option<u64>,
    ids: u64,
    files: BTreeMap<u64, (String, Vec<u8>)>,
    pub(crate) own_stations: eravon_casepost::table::Stations,
    pub(crate) quick_can: bool,
    pub(crate) sought: crate::asking::Sought,
    pub(crate) signed_back: Option<String>,
    pub(crate) asking: std::collections::BTreeSet<String>,
    pub(crate) laters: crate::later::Laters,
    pub(crate) agents: crate::agent_pages::Agents,
    pub(crate) notify: crate::notify::Notify,
    pub(crate) phone: bool,
}

pub(crate) enum Asked {
    Right(Key),
    Wrong(u32),
    Dead,
    Not(Trouble),
}

impl Web {
    pub fn new(kept: impl IntoIterator<Item = (String, Vec<u8>)>, version: &str, host: Host) -> Web {
        eravon_casepost::refuse::set_random(Some(crate::host::drawn));
        let shelf = Shelf::new(kept);
        let (safe, damaged) = match Safe::read(&shelf) {
            Ok(s) => (s, None),
            Err(e) => (None, Some(e)),
        };
        Web {
            host,
            handed: Handed::read(&shelf),
            prefs: Prefs::read(&shelf),
            shelf,
            version: version.to_string(),
            now_ms: 0,
            touched_ms: 0,
            lang: Lang::default(),
            site: None,
            fatal: None,
            arrival: Arrival::default(),
            place: Place::default(),
            states: BTreeMap::new(),
            safe,
            damaged,
            open: None,
            hold: Hold::default(),
            placed: None,
            here: String::new(),
            doing: None,
            doing_name: String::new(),
            said: None,
            saves: VecDeque::new(),
            out: None,
            behind: None,
            give: None,
            desk: None,
            last: 0,
            reads: Default::default(),
            book: Vec::new(),
            ways: BTreeMap::new(),
            quiet: BTreeMap::new(),
            afters: BTreeMap::new(),
            outgoing: Default::default(),
            after: Default::default(),
            purse: Default::default(),
            checkouts: BTreeMap::new(),
            paying_link: None,
            paying_order: None,
            entry_fail: None,
            way_in: Default::default(),
            many: Default::default(),
            seen: BTreeMap::new(),
            handing: Default::default(),
            lists: Default::default(),
            order_n: 0,
            inside: Default::default(),
            net: Default::default(),
            restore: Default::default(),
            zone: None,
            here_ms: 0,
            judges: Vec::new(),
            asks: Vec::new(),
            drops: Vec::new(),
            stir: false,
            wake_ms: None,
            ids: 0,
            files: BTreeMap::new(),
            own_stations: eravon_casepost::table::Stations { directory: Vec::new(), inbox: Vec::new(), files: Vec::new() },
            quick_can: false,
            sought: Default::default(),
            signed_back: None,
            asking: Default::default(),
            laters: Default::default(),
            agents: Default::default(),
            notify: Default::default(),
            phone: false,
        }
    }

    pub fn reads_judges_at(&mut self, registries: Vec<String>) {
        self.judges = registries;
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    pub(crate) fn secs(&self) -> u64 {
        self.now_ms / 1000
    }

    pub fn standing(&self) -> Standing {
        if self.damaged.is_some() {
            Standing::Damaged
        } else if self.safe.is_none() {
            Standing::Absent
        } else if self.open.is_some() {
            Standing::Open
        } else if self.tries_left() == 0 {
            Standing::Dead
        } else {
            Standing::Locked
        }
    }

    pub(crate) fn tries_left(&self) -> u32 {
        safe::TRIES_MAX - safe::tries(&self.shelf)
    }

    pub(crate) fn address(&self) -> Option<String> {
        self.safe.as_ref().map(|s| s.address.clone())
    }

    pub(crate) fn orders(&self) -> Vec<String> {
        safe::order_ids(&self.shelf)
    }

    pub(crate) fn orders_unfiled(&self) -> usize {
        let had = self.handed.as_ref().map(|h| h.orders.as_slice()).unwrap_or_default();
        self.orders().iter().filter(|o| !had.contains(o)).count()
    }

    pub(crate) fn stale(&self) -> Option<&'static str> {
        if self.orders_unfiled() > 0 {
            return Some("order");
        }
        if self.handed.is_some() && !self.hands_unfiled().is_empty() {
            return Some("hand");
        }
        let (safe, handed) = (self.safe.as_ref()?, self.handed.as_ref()?);
        (safe.kdf.salt != handed.salt).then_some("passcode")
    }

    pub(crate) fn set(&mut self, screen: &'static str, sub: &'static str) -> String {
        self.states.insert(screen, sub);
        name_of(screen, sub)
    }

    pub(crate) fn go(&mut self, screen: &'static str, sub: &'static str, how: How, args: Args) -> Reply {
        self.stands_at(screen);
        Reply::to(self.set(screen, sub), how, args)
    }

    fn stands_at(&mut self, screen: &str) {
        if self.here != screen {
            self.here = screen.to_string();
            self.here_ms = self.now_ms;
        }
    }

    pub(crate) fn is_here(&self, screen: &str) -> bool {
        self.here == screen
    }

    pub(crate) fn leads(&mut self, r: Reply) {
        if self.doing.is_none() && self.said.is_none() {
            self.said = Some(r);
        }
    }

    pub(crate) fn queue(&mut self, changes: Vec<Change>) -> u64 {
        self.ids += 1;
        self.saves.push_back(Save { id: self.ids, changes });
        self.ids
    }

    pub(crate) fn later(&mut self, changes: Vec<Change>, then: impl FnOnce(&mut Web, bool) + 'static) {
        let id = self.queue(changes.clone());
        self.quiet.insert(id, changes);
        self.afters.insert(id, Box::new(then));
    }

    pub(crate) fn at(&self, screen: &str) -> &'static str {
        self.states.get(screen).copied().unwrap_or_default()
    }

    pub(crate) fn take_open(&mut self, safe: Safe, open: Open) {
        self.safe = Some(safe);
        self.open = Some(open);
        self.sit_down();
    }

    pub(crate) fn close(&mut self) {
        self.get_up();
        self.open = None;
        self.hold = Hold::default();
        self.placed = None;
        self.book.clear();
        self.ways.clear();
        self.checkouts.clear();
        (self.paying_link, self.paying_order, self.entry_fail) = (None, None, None);
        self.seen.clear();
        self.handing = Default::default();
        self.many = Default::default();
        self.lists = Default::default();
        self.inside = Default::default();
        self.net = Default::default();
        self.afters.clear();
        self.outgoing = Default::default();
        self.after = Default::default();
        self.asking.clear();
        self.laters = Default::default();
        self.agents.closes();
        self.notify.closes();
        self.restore = Default::default();
        self.files.clear();
        self.states.clear();
    }

    pub(crate) fn take_file(&mut self, args: &Raw) -> Option<(String, Vec<u8>)> {
        self.files.remove(&num_of(args, "file")?)
    }

    pub(crate) fn work(&mut self, w: impl FnOnce(&mut Web) -> Go + 'static) {
        self.doing = Some(Doing::Work(Box::new(w)));
    }

    pub(crate) fn ask(&mut self, typed: Secret, then: impl FnOnce(&mut Web, Asked) -> Go + 'static) -> Go {
        let left = self.tries_left();
        let Some(safe) = self.safe.clone() else { return then(self, Asked::Dead) };
        if left == 0 {
            return then(self, Asked::Dead);
        }
        if !crate::passcode::shaped(&typed) {
            return then(self, Asked::Wrong(left));
        }
        let wrong = safe::TRIES_MAX - left + 1;
        Go::Save(vec![safe::tries_change(wrong)], Box::new(move |w, took| {
            if !took {
                return then(w, Asked::Not(unstored()));
            }
            Go::Then(Box::new(move |w| {
                let key = match safe.kdf.key(&w.host, &typed) {
                    Ok(Some(k)) => k,
                    Ok(None) => return then(w, Asked::Not(Trouble::new("E_WEB_VAULT", "kdf"))),
                    Err(lack) => return Go::Save(vec![safe::tries_change(wrong - 1)], Box::new(move |w, _| then(w, Asked::Not(lack.into())))),
                };
                match safe.master_by_passcode(&key) {
                    Some(master) => Go::Save(vec![safe::tries_change(0)], Box::new(move |w, _| then(w, Asked::Right(master)))),
                    None if wrong >= safe::TRIES_MAX => {
                        w.close();
                        then(w, Asked::Dead)
                    }
                    None => then(w, Asked::Wrong(safe::TRIES_MAX - wrong)),
                }
            }))
        }))
    }

    fn run(&mut self, go: Go) {
        match go {
            Go::Done(r) => self.said = Some(Reply { applied: std::mem::take(&mut self.doing_name), ..r }),
            Go::Then(w) => self.doing = Some(Doing::Work(w)),
            Go::Save(changes, after) => {
                self.ids += 1;
                self.saves.push_back(Save { id: self.ids, changes: changes.clone() });
                self.doing = Some(Doing::Saving(self.ids, changes, after));
            }
            Go::Give(name, bytes, after) => {
                self.ids += 1;
                self.give = Some(Give { id: self.ids, name, kind: "application/octet-stream", bytes });
                self.doing = Some(Doing::Giving(self.ids, after));
            }
            Go::Wait(check) => self.doing = Some(Doing::Waiting(check)),
        }
    }

    pub fn file(&mut self, name: &str, bytes: Vec<u8>) -> u64 {
        if self.files.values().map(|(_, b)| b.len()).sum::<usize>().saturating_add(bytes.len()) > HELD_MOST {
            self.files.clear();
        }
        self.ids += 1;
        self.files.insert(self.ids, (name.to_string(), bytes));
        self.ids
    }

    pub fn tick(&mut self, now_ms: u64) -> Turn {
        self.now_ms = self.now_ms.max(now_ms);
        match self.doing.take() {
            Some(Doing::Work(w)) => {
                let go = w(self);
                self.run(go);
            }
            other => self.doing = other,
        }
        self.turn()
    }

    pub fn saved(&mut self, id: u64, took: bool, now_ms: u64) -> Turn {
        self.now_ms = self.now_ms.max(now_ms);
        if self.out == Some(id) {
            self.out = None;
        }
        if let Some((_, changes)) = self.behind.take_if(|(mine, _)| *mine == id) {
            if took {
                self.shelf.stored(changes);
            }
            if let Some(d) = &self.desk {
                d.house.keep.landed(took);
            }
        }
        if let Some(changes) = self.quiet.remove(&id).filter(|_| took) {
            let orders = changes.iter().any(|(k, _)| k.starts_with(safe::ORDERS));
            self.shelf.stored(changes);
            if orders {
                self.orders_known();
            }
        }
        if let Some(after) = self.afters.remove(&id) {
            after(self, took);
        }
        match self.doing.take() {
            Some(Doing::Saving(mine, changes, after)) if mine == id => {
                if took {
                    self.shelf.stored(changes);
                }
                let go = after(self, took);
                self.run(go);
            }
            other => self.doing = other,
        }
        self.turn()
    }

    pub fn given(&mut self, id: u64, took: bool, now_ms: u64) -> Turn {
        self.now_ms = self.now_ms.max(now_ms);
        match self.doing.take() {
            Some(Doing::Giving(mine, after)) if mine == id => {
                let go = after(self, took);
                self.run(go);
            }
            other => self.doing = other,
        }
        self.turn()
    }

    pub fn answer(&mut self, ticket: u64, came: u32, status: u32, body: Vec<u8>, now_ms: u64) -> Turn {
        self.now_ms = self.now_ms.max(now_ms);
        if self.node_said(ticket, came, status, body.clone()) {
            return self.turn();
        }
        if let Some(d) = &self.desk {
            d.air.answer(ticket, Came::of(came), u16::try_from(status).unwrap_or(0), body);
        }
        self.turn()
    }

    pub fn heard(&mut self, line: u64, what: u32, text: Vec<u8>, now_ms: u64) -> Turn {
        self.now_ms = self.now_ms.max(now_ms);
        if let Some(d) = &self.desk {
            match what {
                0 => d.air.heard(line, text),
                _ => d.air.hung_up(line),
            }
        }
        self.turn()
    }

    pub(crate) fn sat(&mut self, desk: Desk) {
        self.desk = Some(desk);
    }

    pub(crate) fn seat_from(&self) -> u64 {
        self.last
    }

    pub(crate) fn behind_keys(&self) -> Vec<String> {
        self.behind.iter().flat_map(|(_, c)| c.iter().map(|(k, _)| k.clone())).collect()
    }

    pub(crate) fn get_up(&mut self) {
        if let Some(d) = self.desk.take() {
            let (drops, last) = d.hang_up();
            self.drops.extend(drops);
            self.last = last;
            self.asks.clear();
        }
        self.drop_reads();
    }

    fn goes_on(&mut self) {
        let waits = self.behind.is_some();
        self.wake_ms = None;
        let Some(d) = self.desk.as_mut() else { return };
        let b = d.beat(self.now_ms, !waits);
        let wide = d.house.takes_widened();
        self.asks.extend(b.asks);
        self.drops.extend(b.drops);
        self.stir |= b.stir;
        self.wake_ms = b.wake_ms;
        if let Some(changes) = b.save {
            self.ids += 1;
            self.behind = Some((self.ids, changes.clone()));
            self.saves.push_back(Save { id: self.ids, changes });
        }
        if let Some(set) = wide {
            self.keeps_wide(set);
        }
        self.sync_asked();
    }

    fn waited(&mut self) {
        while let Some(Doing::Waiting(_)) = &self.doing {
            let Some(Doing::Waiting(mut check)) = self.doing.take() else { return };
            match check(self) {
                Some(go) => {
                    self.run(go);
                    self.goes_on();
                }
                None => {
                    self.doing = Some(Doing::Waiting(check));
                    return;
                }
            }
        }
    }

    pub(crate) fn waits(&self) -> bool {
        matches!(self.doing, Some(Doing::Waiting(_)))
    }

    fn locks_at(&self) -> Option<u64> {
        (self.open.is_some() && self.prefs.auto_lock).then(|| self.touched_ms.saturating_add(u64::from(self.prefs.minutes) * 60_000))
    }

    fn turn(&mut self) -> Turn {
        self.goes_on();
        self.waited();
        self.looks_again();
        while self.reads_go_on() {
            self.goes_on();
            self.waited();
        }
        if (self.doing.is_none() || self.waits()) && self.said.is_none() && self.locks_at().is_some_and(|at| at <= self.now_ms) {
            self.doing = None;
            self.close();
            let sub = self.arrive("unlock", "").map_or("", |(_, s)| s);
            let r = self.go("unlock", sub, How::Clear, Args::default());
            self.said = Some(Reply { applied: "Lock".to_string(), ..r });
        }
        let done = match (&self.doing, self.said.take()) {
            (_, Some(r)) => Done::Said(r),
            (None, None) => Done::Yes,
            (Some(_), None) => Done::No,
        };
        let wake_ms = match self.doing {
            Some(Doing::Work(_)) => Some(self.now_ms),
            None | Some(Doing::Waiting(_)) => self.locks_at(),
            Some(_) => None,
        };
        let save = if self.out.is_none() { self.saves.pop_front() } else { None };
        self.out = self.out.or(save.as_ref().map(|s| s.id));
        Turn { wake_ms: wake_ms.into_iter().chain(self.wake_ms).chain(self.reads.wake_ms()).chain(self.next_look()).min(), done, save, give: self.give.take(), ask: std::mem::take(&mut self.asks), drop: std::mem::take(&mut self.drops), stir: std::mem::take(&mut self.stir) }
    }

    pub fn step(&mut self, name: &str, asked: &[u8], now_ms: u64) -> Stepped {
        self.now_ms = self.now_ms.max(now_ms);
        self.touched_ms = self.now_ms;
        let said = |r: Reply, more: bool| Stepped { reply: Reply { applied: if r.ok || r.goto.is_some() || r.fault.is_none() { name.to_string() } else { String::new() }, ..r }, more };
        let no = |code: &str, detail: &str| said(Reply::default().trouble(Trouble::new(code, detail)), false);
        let Ok(v) = read_raw(if asked.is_empty() { b"{}" } else { asked }) else { return no("E_WEB_ARGS", name) };
        let empty = Raw::Obj(Vec::new());
        let args = v.get("args").unwrap_or(&empty);
        match name {
            "Start" => return said(self.start(args), false),
            "Stay" => return said(Reply::stay(), false),
            "Open" => {
                let screen = str_of(args, "screen").unwrap_or_default();
                return match self.opened(&screen, args) {
                    Some(r) => said(r, false),
                    None => no("E_WEB_NO_PAGE", &screen),
                };
            }
            _ => {}
        }
        if name == "Lock" && self.waits() {
            self.doing = None;
        }
        if self.doing.is_some() {
            return no("E_WEB_BUSY", &self.doing_name.clone());
        }
        let at = v.get("at").unwrap_or(&empty);
        let here = str_of(at, "screen").unwrap_or_else(|| self.here.clone());
        let with = Args::read(at.get("args").unwrap_or(&empty));
        self.doing_name = name.to_string();
        let brought = self.files.len();
        let did = self.act(&here, name, args, with);
        if self.files.len() < brought {
            self.files.clear();
        }
        match did {
            Some(Go::Done(r)) => said(r, false),
            Some(go) => {
                self.run(go);
                said(Reply::stay(), true)
            }
            None => no("E_WEB_NO_STEP", &format!("{name} on {here}")),
        }
    }

    fn start(&mut self, args: &Raw) -> Reply {
        self.zone = args.get("zone").and_then(|z| match z {
            Raw::Num(m) | Raw::Str(m) => m.parse().ok(),
            _ => None,
        });
        self.zoned();
        if let Some(l) = str_of(args, "lang").and_then(|l| Lang::of(&l)) {
            self.lang = l;
        }
        self.placed_here(args.get("store"));
        self.quick_can = bool_of(args, "quick").unwrap_or(false);
        self.phone = bool_of(args, "phone").unwrap_or(false);
        if let Some(o) = str_of(args, "origin") {
            self.agents.origin = o.trim_end_matches('/').to_string();
        }
        self.agents.comes(args.get("entry"));
        self.notify.comes(args.get("entry"));
        self.site = args.get("site").and_then(Site::read);
        self.fatal = self.site.is_none().then(|| Trouble::new("E_WEB_SITE", "the site's settings name no chains that read"));
        self.stations_here();
        self.sought = crate::asking::Sought::read(args.get("entry"));
        self.arrival = Arrival::read(args.get("entry"));
        self.way_in = crate::gate::WayIn::read(args.get("entry"), self.site.as_ref());
        Reply { ok: self.fatal.is_none(), ..Reply::default() }
    }

    fn placed_here(&mut self, v: Option<&Raw>) {
        let Some(v) = v else { return };
        self.place = Place { persisted: bool_of(v, "persisted").or(self.place.persisted), ios_tab: bool_of(v, "iosTab").unwrap_or(self.place.ios_tab), blocked: bool_of(v, "writable").map_or(self.place.blocked, |w| !w) };
    }

    fn opened(&mut self, screen: &str, args: &Raw) -> Option<Reply> {
        let beside = str_of(args, "by").as_deref() == Some("beside");
        let state = str_of(args, "state").unwrap_or_default();
        let empty = Raw::Obj(Vec::new());
        let with = Args::read(args.get("args").unwrap_or(&empty));
        if !beside {
            self.left_for(screen);
            self.notify_left();
        }
        let (to, sub) = self.arrive_with(screen, &state, &with)?;
        if !beside {
            self.settle_in(to, &with);
        }
        let full = self.set(to, sub);
        if beside {
            return Some(Reply::stay());
        }
        self.stands_at(to);
        if to == screen {
            return Some(Reply::stay());
        }
        Some(Reply { goto: Some(full), args: with.carried(), ..Reply::stay() })
    }

    fn act(&mut self, here: &str, name: &str, args: &Raw, with: Args) -> Option<Go> {
        match name {
            "SetLang" => {
                self.lang = Lang::of(&str_of(args, "lang")?)?;
                if let Some(h) = self.house() {
                    h.speaks(std::rc::Rc::new(self.lang));
                }
                return Some(Go::Done(Reply::stay()));
            }
            "PurseSaid" => return Some(self.purse_said(args)),
            "StoreSaid" => {
                self.placed_here(Some(args));
                return Some(Go::Done(Reply::stay()));
            }
            _ => {}
        }
        self.quickly(here, name, args, &with)
            .or_else(|| self.signs_in(here, name, args))
            .or_else(|| self.setup(here, name, args, with.clone()))
            .or_else(|| self.settings(here, name, args))
            .or_else(|| self.notifying(here, name))
            .or_else(|| self.stations(here, name, args))
            .or_else(|| self.shipping(here, name, args, &with))
            .or_else(|| self.chatting(here, name, args, &with))
            .or_else(|| self.proving(here, name, args, &with))
            .or_else(|| self.complaining(here, name, args))
            .or_else(|| self.exporting(here, name, args))
            .or_else(|| self.paying(here, name, args, &with))
            .or_else(|| self.lately(here, name))
            .or_else(|| self.doors(here, name, args))
            .or_else(|| self.batching(here, name))
            .or_else(|| self.listing(here, name, args))
            .or_else(|| self.aftering(here, name, args, &with))
            .or_else(|| self.ordering(here, name, args, &with))
            .or_else(|| self.networking(here, name, args, &with))
            .or_else(|| self.restoring(here, name, &with))
            .or_else(|| self.agenting(here, name, args))
            .or_else(|| self.entered(here, name))
    }

    pub fn page(&self, name: &str) -> Option<Out> {
        match name {
            "shell" => return Some(self.shell()),
            "vault" => return Some(self.vault()),
            _ => {}
        }
        let (screen, sub) = self.states.get_key_value(name)?;
        let sub = &self.live_state(screen).unwrap_or(sub);
        let mut m = self.fields(screen);
        m.push(("state", text(name_of(screen, sub))));
        Some(Out::O(m))
    }

    fn shell(&self) -> Out {
        obj(vec![
            ("flying", Out::A(if self.doing.is_some() { vec![text(self.doing_name.clone())] } else { Vec::new() })),
            ("messages", Out::N(self.unread())),
            ("nodes", self.nodes_out()),
            ("sync", obj(vec![("at", text(self.sync_state().1)), ("secs", crate::when::secs(self.synced_at())), ("state", text(self.sync_state().0))])),
        ])
    }

    fn vault(&self) -> Out {
        obj(vec![
            ("anchor", maybe(self.address(), text)),
            ("autoLock", Out::B(self.prefs.auto_lock)),
            ("autoLockSecs", Out::N(u64::from(self.prefs.minutes) * 60)),
            ("backup", obj(vec![("name", maybe(self.file_name(), text))])),
            ("pending", self.pending()),
            ("quick", text(self.quick_word())),
            ("sealed", self.quick_sealed_out()),
            ("triesLeft", Out::N(self.tries_left().into())),
        ])
    }

    pub(crate) fn awaited(&self) -> bool {
        self.ask_waits().is_some() || self.arrival.title().is_some() || self.pair_waits()
    }

    pub(crate) fn pending(&self) -> Out {
        if let Some((kind, site)) = self.ask_waits().filter(|_| self.signed_back.is_none()) {
            return obj(vec![("kind", text(kind)), ("title", text(site))]);
        }
        if let Some(t) = self.arrival.title() {
            return obj(vec![("kind", text("pay")), ("title", text(t))]);
        }
        if self.pair_waits() { obj(vec![("kind", text("agent")), ("title", text(self.site_name()))]) } else { Out::Null }
    }

    pub(crate) fn file_name(&self) -> Option<String> {
        let safe = self.safe.as_ref()?;
        let fresh = self.stale().is_none();
        Some(self.handed.as_ref().filter(|_| fresh).map_or_else(|| crate::recovery::name(&safe.address, self.secs()), |h| h.name.clone()))
    }
}

pub(crate) fn unstored() -> Trouble {
    Trouble::new("E_WEB_STORE", "the browser did not store it")
}

pub(crate) fn name_of(screen: &str, sub: &str) -> String {
    if sub.is_empty() { screen.to_string() } else { format!("{screen}.{sub}") }
}
