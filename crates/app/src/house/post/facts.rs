use eravon_casepost::host::{Fact, Known, Said, Shelf, Store, Want};
use eravon_casepost::json::{self as cj, Value};
use eravon_casepost::letter::Case;
use eravon_casepost::member::{Members, Reading, SeatRead};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

pub const E_CHAIN_UNREAD: &str = eravon_casepost::post::E_CHAIN_UNREAD;
pub const E_NO_CASE: &str = "E_MSG_NO_CASE";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ev {
    pub name: String,
    pub block: u64,
    pub at: u64,
    pub tx: String,
    pub log: u64,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseFacts {
    pub chain: u64,
    pub venue: String,
    pub case_id: String,
    pub roles: String,
    pub parties: Vec<String>,
    pub seats: Vec<SeatRead>,
    pub current: Vec<(String, String)>,
    pub phase: u64,
    pub events: Vec<Ev>,
    pub block: u64,
    pub read: u64,
    pub ev_read: u64,
}

impl CaseFacts {
    pub fn case(&self) -> Option<Case> {
        Case::new(self.chain, &self.venue, &self.case_id)
    }

    pub fn reading(&self) -> Option<Reading> {
        Some(Reading { case: self.case()?, roles: self.roles.clone(), parties: self.parties.clone(), seats: self.seats.clone(), current: self.current.clone() })
    }

    pub fn opened(&self) -> Option<u64> {
        ["Opened", "Seated"].iter().find_map(|n| self.events.iter().find(|e| e.name == *n && e.at > 0)).map(|e| e.at)
    }

    pub fn accepted(&self) -> u64 {
        self.seats.last().map_or(0, |s| s.accepted)
    }

    pub fn judge_accepted(&self) -> bool {
        self.members().is_ok_and(|m| m.judge_accepted())
    }

    pub fn awaits_delivery(&self) -> bool {
        self.phase == eravon_deliver::deliver::FUNDED && self.judge_accepted()
    }

    pub fn members(&self) -> Result<Members, Said> {
        self.reading().ok_or_else(|| (E_NO_CASE.to_string(), format!("order {} has no case", self.venue)))?.members().map_err(eravon_casepost::host::said)
    }

    pub fn seat_of(&self, who: &str) -> &'static str {
        let party = |i: usize| eravon_orders::detail::stands_for(&self.parties, &self.current, i, who);
        match () {
            _ if party(0) => "buyer",
            _ if party(1) => "seller",
            _ if self.judges_ever().iter().any(|j| j.eq_ignore_ascii_case(who)) => "judge",
            _ if self.parties.len() > 1 => "other",
            _ => "",
        }
    }

    pub fn judges_ever(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for j in self.events.iter().filter(|e| e.name == "Seated").filter_map(|e| e.args.first()).chain(self.seats.iter().map(|s| &s.judge)) {
            let j = j.to_ascii_lowercase();
            if !j.is_empty() && !out.contains(&j) {
                out.push(j);
            }
        }
        out
    }

    pub fn has(&self, who: &str) -> bool {
        let same = |a: &String| a.eq_ignore_ascii_case(who);
        self.parties.iter().any(same) || self.current.iter().any(|(k, v)| same(k) || same(v)) || self.judges_ever().iter().any(same)
    }

    pub fn holds_seat(&self, lineage: &[String]) -> bool {
        let n = eravon_casepost::member::role_count(&self.roles).max(2).min(self.parties.len());
        (0..n).any(|i| lineage.iter().any(|k| eravon_orders::detail::stands_for(&self.parties, &self.current, i, k)))
    }

    pub fn stands_as(&self, v: &eravon_dispute::view::CaseView) -> bool {
        let last = self.seats.last();
        self.phase == v.phase
            && self.seats.len() as u64 == v.seats
            && last.map_or("", |s| s.judge.as_str()).eq_ignore_ascii_case(&v.judge)
            && last.map(|s| u64::from(s.state)) == v.seat_state
            && self.accepted() == v.accepted
    }

    pub fn dispute_events(&self) -> Vec<eravon_dispute::view::Ev> {
        self.events.iter().map(|e| eravon_dispute::view::Ev { name: e.name.clone(), block: e.block, log_index: e.log, tx: e.tx.clone(), args: e.args.clone() }).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatKey {
    pub chain: u64,
    pub current: String,
    pub block: u64,
    pub read: u64,
}

static START: AtomicU64 = AtomicU64::new(0);

pub fn run_start() -> u64 {
    match START.compare_exchange(0, stamp(), Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) => START.load(Ordering::SeqCst),
        Err(at) => at,
    }
}

#[cfg(test)]
pub(super) fn run_again() {
    START.store(stamp(), Ordering::SeqCst);
}

pub fn stamp() -> u64 {
    eravon_casepost::observe::wall_ms()
}

fn case_name(chain: u64, venue: &str) -> String {
    let h = eravon_casepost::file::sha256(format!("{chain}|{}", venue.to_ascii_lowercase()).as_bytes());
    format!("{}{}", eravon_dispute::host::FACTS, eravon_casepost::hexs::lower(&h[..16]))
}

fn key_name(chain: u64) -> String {
    format!("{}key-{chain}", eravon_dispute::host::FACTS)
}

fn kept(data: &str) -> eravon_dispute::host::Kept<'_> {
    eravon_dispute::host::Kept { data, writer: crate::house::seam::WRITER, now: crate::house::desk::wall_now() }
}

pub fn keys(data: &str, owner: &str) -> Vec<String> {
    eravon_vault::store::keys_of(data, owner).unwrap_or_else(|_| vec![owner.to_ascii_lowercase()])
}

pub fn lineage(data: &str, owner: &str) -> Vec<String> {
    let mut out = vec![owner.to_ascii_lowercase()];
    for k in eravon_vault::store::archive_of(data, owner).unwrap_or_default() {
        let k = k.to_ascii_lowercase();
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

fn list(v: &[String]) -> Value {
    Value::Arr(v.iter().map(|x| Value::s(x)).collect())
}

fn pairs(v: &[(String, String)]) -> Value {
    Value::Arr(v.iter().map(|(a, b)| Value::Arr(vec![Value::s(a), Value::s(b)])).collect())
}

fn ev_value(e: &Ev) -> Value {
    Value::Obj(vec![("name".into(), Value::s(&e.name)), ("block".into(), Value::n(e.block)), ("at".into(), Value::n(e.at)), ("tx".into(), Value::s(&e.tx)), ("log".into(), Value::n(e.log)), ("args".into(), list(&e.args))])
}

fn ev_of(v: &Value) -> Option<Ev> {
    Some(Ev { name: v.member("name")?.str()?.into(), block: v.member("block")?.u64()?, at: v.member("at")?.u64()?, tx: v.member("tx")?.str()?.into(), log: v.member("log")?.u64()?, args: v.member("args")?.str_list()? })
}

fn seats_value(f: &CaseFacts) -> Value {
    Value::Arr(f.seats.iter().map(|s| Value::Arr(vec![Value::s(&s.judge), Value::n(u64::from(s.state)), Value::n(s.accepted)])).collect())
}

static SHELF: Mutex<()> = Mutex::new(());

fn newer(kept: u64, read: u64) -> bool {
    kept > read && kept <= stamp()
}

fn both_halves(had: &CaseFacts, f: &CaseFacts) -> CaseFacts {
    let mut out = if newer(had.read, f.read) { had.clone() } else { f.clone() };
    let (at, other) = if newer(had.ev_read, f.ev_read) { (had, f) } else { (f, had) };
    (out.block, out.ev_read, out.events) = (at.block, at.ev_read, at.events.clone());
    out.events.extend(other.events.iter().filter(|e| e.block > at.block).cloned());
    out
}

pub fn keep_case(data: &str, owner: &str, f: &CaseFacts) -> Result<(), Said> {
    let _one = SHELF.lock().unwrap_or_else(|e| e.into_inner());
    let had = load_case_of(data, owner, Some(f.chain), &f.venue).filter(|h| h.case_id.eq_ignore_ascii_case(&f.case_id));
    let f = &had.map_or_else(|| f.clone(), |h| both_halves(&h, f));
    let fields = vec![
        ("chain".to_string(), f.chain.to_string()),
        ("venue".to_string(), f.venue.clone()),
        ("case".to_string(), f.case_id.clone()),
        ("roles".to_string(), f.roles.clone()),
        ("phase".to_string(), f.phase.to_string()),
        ("block".to_string(), f.block.to_string()),
        ("read".to_string(), f.read.to_string()),
        ("evRead".to_string(), f.ev_read.to_string()),
    ];
    let parts = vec![
        ("parties".to_string(), cj::wire(&list(&f.parties)).into_bytes()),
        ("seats".to_string(), cj::wire(&seats_value(f)).into_bytes()),
        ("current".to_string(), cj::wire(&pairs(&f.current)).into_bytes()),
        ("events".to_string(), cj::wire(&Value::Arr(f.events.iter().map(ev_value).collect())).into_bytes()),
    ];
    kept(data).put(owner, Shelf::Post, &case_name(f.chain, &f.venue), &fields, &parts)
}

fn case_names(st: &eravon_dispute::host::Kept<'_>, owner: &str) -> Vec<String> {
    st.names(owner, Shelf::Post).unwrap_or_default().into_iter().filter(|n| n.strip_prefix(eravon_dispute::host::FACTS).is_some_and(|h| h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()))).collect()
}

fn load_case_of(data: &str, owner: &str, chain: Option<u64>, venue: &str) -> Option<CaseFacts> {
    let st = kept(data);
    let names: Vec<String> = match chain {
        Some(c) => vec![case_name(c, venue)],
        None => st.names(owner, Shelf::Post).ok()?.into_iter().filter(|n| n.starts_with("facts-") && !n.starts_with("facts-key-")).collect(),
    };
    names.iter().find_map(|n| load_named(&st, owner, n, Some(venue)))
}

fn load_named(st: &eravon_dispute::host::Kept<'_>, owner: &str, name: &str, venue: Option<&str>) -> Option<CaseFacts> {
    let fields = st.fields(owner, Shelf::Post, name).ok()??;
    let f = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
    if venue.is_some_and(|v| !f("venue").eq_ignore_ascii_case(v)) {
        return None;
    }
    if eravon_standard::chain::misplaced(f("chain").parse().unwrap_or(0), eravon_literals::constants::STANDARD_TABLE.logic, &f("venue"), &f("case")) {
        return None;
    }
    let part = |n: &str| st.part(owner, Shelf::Post, name, n).ok().flatten().and_then(|b| cj::parse(&b));
    let num = |k: &str| f(k).parse::<u64>().unwrap_or(0);
    let seat = |x: &Value| x.arr().and_then(|p| Some(SeatRead { judge: p.first()?.str()?.to_string(), state: u8::try_from(p.get(1)?.u64()?).ok()?, accepted: p.get(2).and_then(Value::u64).unwrap_or(0) }));
    let seats = part("seats").and_then(|v| v.arr().map(|a| a.iter().filter_map(seat).collect())).unwrap_or_default();
    let current = part("current").and_then(|v| v.arr().map(|a| a.iter().filter_map(|x| x.arr().and_then(|p| Some((p.first()?.str()?.to_string(), p.get(1)?.str()?.to_string())))).collect())).unwrap_or_default();
    Some(CaseFacts {
        chain: num("chain"),
        venue: f("venue"),
        case_id: f("case"),
        roles: f("roles"),
        parties: part("parties").and_then(|v| v.str_list()).unwrap_or_default(),
        seats,
        current,
        phase: num("phase"),
        events: part("events").and_then(|v| v.arr().map(|a| a.iter().filter_map(ev_of).collect())).unwrap_or_default(),
        block: num("block"),
        read: num("read"),
        ev_read: num("evRead"),
    })
}

type Began = std::collections::HashMap<(String, String), u64>;

static BEGAN: Mutex<Option<Began>> = Mutex::new(None);

fn opened_here(data: &str, owner: &str) -> (Option<u64>, Vec<Case>) {
    let st = kept(data);
    let mut unread = Vec::new();
    let mut first: Option<u64> = None;
    let mut g = BEGAN.lock().unwrap_or_else(|e| e.into_inner());
    let began = g.get_or_insert_with(Began::new);
    for o in lineage(data, owner) {
        for name in case_names(&st, &o) {
            let key = (data.to_string(), name);
            let at = match began.get(&key) {
                Some(t) => Some(*t),
                None => {
                    let Some(f) = load_named(&st, &o, &key.1, None) else { continue };
                    match f.opened() {
                        Some(t) => {
                            began.insert(key, t);
                            Some(t)
                        }
                        None => {
                            unread.extend(f.case().filter(|_| f.ev_read == 0));
                            None
                        }
                    }
                }
            };
            first = first.into_iter().chain(at).min();
        }
    }
    (first, unread)
}

fn began(data: &str, owner: &str, case: &Case, inline: bool) -> Result<Option<u64>, Said> {
    let have = load_case(data, owner, Some(case.chain), &case.venue);
    if let Some(f) = have.filter(|f| f.ev_read > 0 || f.opened().is_some()) {
        return Ok(f.opened());
    }
    if inline {
        return read_case(data, owner, case.chain, &case.venue, Some(&case.case_id), true).map(|f| f.opened());
    }
    let want = Want::Case(case.clone());
    if failed_asking(data, owner, &want, 0).is_none() {
        ask(data, owner, &want);
    }
    Ok(None)
}

pub fn first_opened(data: &str, owner: &str, seat: eravon_store::vault::Seat, only: Option<&Case>, inline: bool) -> Option<u64> {
    if let Some(c) = only {
        return began(data, owner, c, inline).ok().flatten();
    }
    let (first, mut unread) = opened_here(data, owner);
    if inline {
        let here = eravon_orders::table::disk_cases(data, &lineage(data, owner), super::side(seat)).unwrap_or_default();
        let new = here.iter().filter_map(|l| Case::new(l.chain, &l.instance, &l.case_id)).filter(|c| load_case(data, owner, Some(c.chain), &c.venue).is_none());
        unread.extend(new);
    }
    let more = unread.iter().map_while(|c| began(data, owner, c, inline).ok()).flatten();
    first.into_iter().chain(more).min()
}

pub fn load_case(data: &str, owner: &str, chain: Option<u64>, venue: &str) -> Option<CaseFacts> {
    lineage(data, owner).iter().filter_map(|o| load_case_of(data, o, chain, venue)).max_by_key(|f| f.read)
}

pub fn keep_key(data: &str, owner: &str, k: &SeatKey) -> Result<(), Said> {
    let _one = SHELF.lock().unwrap_or_else(|e| e.into_inner());
    if load_key(data, owner, k.chain).is_some_and(|h| newer(h.read, k.read)) {
        return Ok(());
    }
    let fields = vec![("chain".to_string(), k.chain.to_string()), ("current".to_string(), k.current.clone()), ("block".to_string(), k.block.to_string()), ("read".to_string(), k.read.to_string())];
    kept(data).put(owner, Shelf::Post, &key_name(k.chain), &fields, &[])
}

pub fn load_key(data: &str, owner: &str, chain: u64) -> Option<SeatKey> {
    let st = kept(data);
    let fields = st.fields(owner, Shelf::Post, &key_name(chain)).ok().flatten()?;
    let f = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
    Some(SeatKey { chain, current: f("current"), block: f("block").parse().unwrap_or(0), read: f("read").parse().unwrap_or(0) })
}

fn chain_unread(n: String, d: String) -> Said {
    if n == E_NO_CASE || n == E_CHAIN_UNREAD { (n, d) } else { (E_CHAIN_UNREAD.to_string(), format!("{n}: {d}")) }
}

fn head_of(w: &eravon_cli::shared::Wire) -> u64 {
    eravon_chain::read::read_agreed(&w.t, &w.table, eravon_chain::seam::M_BLOCK_NUMBER, Vec::new())
        .ok()
        .and_then(|r| r.value.as_str().map(str::to_string))
        .and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok())
        .unwrap_or(0)
}

pub fn read_case(data: &str, owner: &str, chain: u64, venue: &str, case_id: Option<&str>, with_events: bool) -> Result<CaseFacts, Said> {
    let started = stamp();
    let w = crate::house::orders::wire_on(data, owner, chain).map_err(|s| chain_unread(s.name.clone(), s.detail.clone()))?;
    let sw = crate::house::orders::sw(&w);
    let case_id = match case_id {
        Some(c) => c.to_string(),
        None => {
            let o = eravon_dispute::settle::opened(&sw, venue).map_err(|(n, d)| if n == "E_DISPUTE_NOT_OPEN" { (E_NO_CASE.to_string(), d) } else { chain_unread(n, d) })?;
            opened_at(chain, venue, o.3);
            o.0
        }
    };
    let r = eravon_dispute::view::post_read(&sw, venue, &case_id).map_err(|(n, d)| chain_unread(n, d))?.ok_or_else(|| (E_NO_CASE.to_string(), format!("no order contract at {venue} on chain {chain}: the case is not open yet, or this is no order; its messages, the shipping address among them, can go once the case is open")))?;
    let before = lineage(data, owner).iter().filter_map(|o| load_case_of(data, o, Some(chain), venue)).filter(|f| f.case_id.eq_ignore_ascii_case(&case_id)).max_by_key(|f| f.ev_read.max(f.block));
    let (events, block, ev_read) = if with_events {
        let (events, block) = scan_events(&w, &sw, chain, venue, before.as_ref().filter(|f| f.block > 0))?;
        (events, block, started)
    } else {
        before.as_ref().map_or((Vec::new(), 0, 0), |f| (f.events.clone(), f.block, f.ev_read))
    };
    let norm = |x: &str| x.to_ascii_lowercase();
    let mut current = r.current;
    let ours = keys(data, owner);
    for by in ours.iter().chain(events.iter().filter(|e| e.name == "Committed").filter_map(|e| e.args.get(1))).filter(|by| !r.seats.iter().any(|s| s.judge.eq_ignore_ascii_case(by))) {
        current.extend(eravon_orders::detail::between_keys(&sw, &r.parties, &current, by));
    }
    let f = CaseFacts { chain, venue: norm(venue), case_id, roles: r.roles, parties: r.parties, seats: r.seats, current, phase: r.phase, events, block, read: started, ev_read };
    keep_case(data, owner, &f)?;
    Ok(f)
}

fn scan_events(w: &eravon_cli::shared::Wire, sw: &eravon_watch::Wire<'_>, chain: u64, venue: &str, before: Option<&CaseFacts>) -> Result<(Vec<Ev>, u64), Said> {
    let since = before.map_or_else(|| opened_hint(chain, venue), |f| f.block);
    let kept_below = eravon_chain::read::instance_from(&w.table, since);
    let evs = eravon_dispute::view::events(sw, venue, since).map_err(|(n, d)| chain_unread(n, d))?;
    let mut stamps: Vec<(u64, u64)> = Vec::new();
    let mut events: Vec<Ev> = before.map(|f| f.events.iter().filter(|e| e.block < kept_below).cloned().collect()).unwrap_or_default();
    for e in evs.into_iter().filter(|e| matches!(e.name.as_str(), "Opened" | "Seated" | "Committed" | "DeliveryClaimed")) {
        if events.iter().any(|x| x.tx.eq_ignore_ascii_case(&e.tx) && x.log == e.log_index) {
            continue;
        }
        let at = match stamps.iter().find(|(b, _)| *b == e.block) {
            Some((_, t)) => *t,
            None => {
                let t = eravon_scan::scan::block_stamp(&w.t, &w.table, e.block).map_err(|x| chain_unread(x.name().to_string(), x.detail()))?;
                stamps.push((e.block, t));
                t
            }
        };
        events.push(Ev { name: e.name, block: e.block, at, tx: e.tx, log: e.log_index, args: e.args });
    }
    for e in events.iter_mut().filter(|e| e.at == 0) {
        e.at = eravon_scan::scan::block_stamp(&w.t, &w.table, e.block).map_err(|x| chain_unread(x.name().to_string(), x.detail()))?;
    }
    events.sort_by(|a, b| a.block.cmp(&b.block).then(a.log.cmp(&b.log)));
    let block = head_of(&w).max(events.iter().map(|e| e.block).max().unwrap_or(0));
    Ok((events, block))
}

pub fn read_key(data: &str, owner: &str, chain: u64) -> Result<SeatKey, Said> {
    let started = stamp();
    let w = crate::house::orders::wire_on(data, owner, chain).map_err(|s| chain_unread(s.name.clone(), s.detail.clone()))?;
    let cur = eravon_standard::chain::current(&w.t, &w.table, owner).map_err(|e| (E_CHAIN_UNREAD.to_string(), e.detail()))?;
    let k = SeatKey { chain, current: cur.value.to_ascii_lowercase(), block: 0, read: started };
    keep_key(data, owner, &k)?;
    Ok(k)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Job {
    Fact(Want),
    Pick(u64, String),
}

struct Asked {
    data: String,
    owner: String,
    job: Job,
    seen: Option<Seen>,
}

#[derive(Clone)]
struct Seen {
    view: eravon_dispute::view::CaseView,
    keys: Vec<(String, String)>,
}

impl Seen {
    fn holds(&self, f: &CaseFacts) -> bool {
        f.stands_as(&self.view)
            && self.keys.iter().all(|(k, now)| f.current.iter().any(|(x, had)| x == k && had.eq_ignore_ascii_case(now)))
            && self.view.events.iter().filter(|e| NOTED.contains(&e.name.as_str())).all(|e| f.events.iter().any(|x| x.at != 0 && x.log == e.log_index && x.tx.eq_ignore_ascii_case(&e.tx)))
    }
}

const NOTED: [&str; 3] = ["Seated", "Committed", "DeliveryClaimed"];

#[derive(Default)]
struct Lane {
    asked: Vec<Asked>,
    failed: Vec<(String, Job, Said, u64)>,
    picks: Vec<Picked>,
}

struct Picked {
    data: String,
    chain: u64,
    judge: String,
    pick: Result<eravon_dispute::seal::Pick, Said>,
    entry: Option<String>,
    turn: u64,
}

pub(crate) fn checked_now(checked: u64, now: u64) -> bool {
    checked.saturating_add(1) >= now
}

pub(crate) fn pick_kept(kept_entry: Option<&str>, kept_ok: bool, entry_now: Option<&str>) -> bool {
    kept_ok && kept_entry.is_some() && kept_entry == entry_now
}

static LANE: Mutex<Option<Lane>> = Mutex::new(None);
static RING: Condvar = Condvar::new();
static GEN: AtomicU64 = AtomicU64::new(0);
static TURN: Mutex<u64> = Mutex::new(0);
static TURNED: Condvar = Condvar::new();

fn lane<T>(f: impl FnOnce(&mut Lane) -> T) -> T {
    let mut g = LANE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Lane::default))
}

pub fn generation() -> u64 {
    GEN.load(Ordering::SeqCst)
}

pub fn bump() {
    GEN.fetch_add(1, Ordering::SeqCst);
    let mut t = TURN.lock().unwrap_or_else(|e| e.into_inner());
    *t += 1;
    TURNED.notify_all();
    drop(t);
    crate::house::post::listen::bump();
}

pub fn wait_turn(seen: u64, within: std::time::Duration) -> u64 {
    let g = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (g, _) = TURNED.wait_timeout_while(g, within, |t| *t == seen).unwrap_or_else(|e| e.into_inner());
    *g
}

pub fn turn_now() -> u64 {
    *TURN.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn ask(data: &str, owner: &str, want: &Want) {
    asked(data, owner, want, None);
}

fn asked(data: &str, owner: &str, want: &Want, seen: Option<Seen>) {
    let job = Job::Fact(want.clone());
    lane(|l| match l.asked.iter_mut().find(|a| a.data == data && a.owner.eq_ignore_ascii_case(owner) && a.job == job) {
        Some(a) => a.seen = a.seen.take().and(seen),
        None => l.asked.push(Asked { data: data.to_string(), owner: owner.to_ascii_lowercase(), job, seen }),
    });
    RING.notify_all();
}

pub fn failed_since(owner: &str, want: &Want, since: u64) -> Option<Said> {
    failed_at(owner, want, since).map(|(s, _)| s)
}

fn failed_at(owner: &str, want: &Want, since: u64) -> Option<(Said, u64)> {
    let job = Job::Fact(want.clone());
    lane(|l| l.failed.iter().rev().find(|(o, j, _, at)| o.eq_ignore_ascii_case(owner) && *j == job && *at >= since).map(|(_, _, s, at)| (s.clone(), *at)))
}

pub const ASK_AGAIN_MS: u64 = 12_000;

pub(crate) fn ask_again(read_at: u64, now: u64) -> bool {
    now.saturating_sub(read_at) >= ASK_AGAIN_MS
}

fn failed_asking(data: &str, owner: &str, want: &Want, since: u64) -> Option<Said> {
    let (s, at) = failed_at(owner, want, since)?;
    if ask_again(at, stamp()) {
        ask(data, owner, want);
    }
    Some(s)
}

pub fn pick_of(data: &str, owner: &str, chain: u64, judge: &str) -> Option<Result<eravon_dispute::seal::Pick, Said>> {
    let j = judge.to_ascii_lowercase();
    let now = turn_now();
    let got = lane(|l| l.picks.iter().find(|p| p.data == data && p.chain == chain && p.judge == j && checked_now(p.turn, now)).map(|p| p.pick.clone()));
    if got.is_none() {
        lane(|l| {
            let job = Job::Pick(chain, j.clone());
            if !l.asked.iter().any(|a| a.data == data && a.job == job) {
                l.asked.push(Asked { data: data.to_string(), owner: owner.to_ascii_lowercase(), job, seen: None });
            }
        });
        RING.notify_all();
    }
    got
}

pub fn forget_picks() {
    lane(|l| l.picks.clear());
}

fn run(a: &Asked, now: u64) {
    if let (Some(seen), Job::Fact(Want::Case(c))) = (&a.seen, &a.job)
        && load_case(&a.data, &a.owner, Some(c.chain), &c.venue).is_some_and(|f| seen.holds(&f))
    {
        return;
    }
    let failed = |l: &mut Lane, s: Said| {
        l.failed.retain(|(o, j, _, _)| !(o.eq_ignore_ascii_case(&a.owner) && *j == a.job));
        l.failed.push((a.owner.clone(), a.job.clone(), s, stamp()));
    };
    match &a.job {
        Job::Fact(Want::Case(c)) => match read_case(&a.data, &a.owner, c.chain, &c.venue, Some(&c.case_id), true) {
            Ok(_) => lane(|l| l.failed.retain(|(o, j, _, _)| !(o.eq_ignore_ascii_case(&a.owner) && *j == a.job))),
            Err(s) => lane(|l| failed(l, s)),
        },
        Job::Fact(Want::Current(chain)) => match read_key(&a.data, &a.owner, *chain) {
            Ok(_) => lane(|l| l.failed.retain(|(o, j, _, _)| !(o.eq_ignore_ascii_case(&a.owner) && *j == a.job))),
            Err(s) => lane(|l| failed(l, s)),
        },
        Job::Pick(chain, judge) => {
            let entry = crate::house::post::ops::judge_entry(&a.data, &a.owner, *chain, judge, now).ok();
            let kept = lane(|l| l.picks.iter().find(|p| p.data == a.data && p.chain == *chain && p.judge == *judge && pick_kept(p.entry.as_deref(), p.pick.is_ok(), entry.as_deref())).map(|p| p.pick.clone()));
            let pick = match kept {
                Some(p) => p,
                None => crate::house::post::ops::judge_pick(&a.data, &a.owner, *chain, judge, now),
            };
            let turn = turn_now();
            lane(|l| {
                l.picks.retain(|p| !(p.data == a.data && p.chain == *chain && p.judge == *judge));
                l.picks.push(Picked { data: a.data.clone(), chain: *chain, judge: judge.clone(), pick, entry, turn });
            });
        }
    }
}

pub fn drain_inline(now: u64) -> usize {
    let mut n = 0;
    loop {
        let Some(a) = lane(|l| (!l.asked.is_empty()).then(|| l.asked.remove(0))) else { return n };
        run(&a, now);
        n += 1;
    }
}

pub struct Reader {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Reader {
    pub fn start(clock: Arc<dyn Fn() -> u64 + Send + Sync>) -> Option<Reader> {
        let stop = Arc::new(AtomicBool::new(false));
        let halt = stop.clone();
        let handle = crate::house::refresh::start_carrying("post-facts", move || {
            while !halt.load(Ordering::SeqCst) {
                let next = {
                    let mut g = LANE.lock().unwrap_or_else(|e| e.into_inner());
                    let l = g.get_or_insert_with(Lane::default);
                    if l.asked.is_empty() {
                        let (mut g, _) = RING.wait_timeout(g, std::time::Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner());
                        let l = g.get_or_insert_with(Lane::default);
                        (!l.asked.is_empty()).then(|| l.asked.remove(0))
                    } else {
                        Some(l.asked.remove(0))
                    }
                };
                let Some(a) = next else { continue };
                {
                    let _behind = eravon_chain::action::open_behind(None);
                    run(&a, clock());
                }
                bump();
            }
        })
        .ok()?;
        Some(Reader { stop, handle: Some(handle) })
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        RING.notify_all();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn case_since(data: &str, owner: &str, case: &Case, since: u64, inline: bool) -> Known<CaseFacts> {
    let have = load_case(data, owner, Some(case.chain), &case.venue).filter(|f| f.read >= since);
    let have = match (have, inline) {
        (Some(f), _) => Some(f),
        (None, true) => match read_case(data, owner, case.chain, &case.venue, Some(&case.case_id), false) {
            Ok(f) => Some(f),
            Err(s) => return Known::No(s),
        },
        (None, false) => {
            if let Some(s) = failed_asking(data, owner, &Want::Case(case.clone()), since) {
                return Known::No(s);
            }
            None
        }
    };
    match have {
        Some(f) => Known::Is(f),
        None => Known::NotYet,
    }
}

pub fn fact(f: &CaseFacts) -> Known<Fact<Members>> {
    match f.members() {
        Ok(m) => Known::Is(Fact { value: m, block: f.block, read: f.read }),
        Err(s) => Known::No(s),
    }
}

pub fn fact_of(data: &str, owner: &str, case: &Case, since: u64, inline: bool) -> Known<Fact<Members>> {
    match case_since(data, owner, case, since, inline) {
        Known::Is(f) => fact(&f),
        Known::No(s) => Known::No(s),
        Known::NotYet => Known::NotYet,
    }
}

pub fn key_of(data: &str, owner: &str, chain: u64, since: u64, inline: bool) -> Known<Fact<String>> {
    let have = load_key(data, owner, chain).filter(|k| k.read >= since);
    let have = match (have, inline) {
        (Some(k), _) => Some(k),
        (None, true) => match read_key(data, owner, chain) {
            Ok(k) => Some(k),
            Err(s) => return Known::No(s),
        },
        (None, false) => {
            if let Some(s) = failed_asking(data, owner, &Want::Current(chain), since) {
                return Known::No(s);
            }
            None
        }
    };
    match have {
        Some(k) => Known::Is(Fact { value: k.current, block: k.block, read: k.read }),
        None => Known::NotYet,
    }
}

fn note(data: &str, owner: &str, f: &CaseFacts, seen: Seen) {
    if !seen.holds(f)
        && let Some(c) = f.case()
    {
        asked(data, owner, &Want::Case(c), Some(seen));
    }
}

fn kept_ahead(f: &CaseFacts) -> bool {
    eravon_chain::recall::current_on(f.chain).is_some_and(|r| r.store().head < f.block)
}

pub fn noted_table<'a>(data: &str, owner: &str, w: &eravon_cli::shared::Wire, rows: impl Iterator<Item = &'a eravon_orders::table::Row>) {
    let read = eravon_chain::recall::current_on(w.chain_id).is_some();
    for r in rows.filter(|r| !r.case_id.is_empty()) {
        let Some(v) = r.chain.as_ref() else { continue };
        let Some(f) = load_case(data, owner, Some(r.chain_id), &r.instance) else { continue };
        let done = eravon_orders::table::done(r);
        if done && eravon_orders::ended::TERMINALS.contains(&f.phase) {
            continue;
        }
        let live = read && !done;
        let keys: Vec<(String, String)> = f.current.iter().filter(|_| live).filter_map(|(k, _)| Some((k.clone(), eravon_standard::chain::current(&w.t, &w.table, k).ok()?.value))).collect();
        if !kept_ahead(&f) {
            note(data, owner, &f, Seen { view: v.clone(), keys });
        }
    }
}

static OPENED: std::sync::Mutex<Vec<(u64, String, u64)>> = std::sync::Mutex::new(Vec::new());

fn opened_hint(chain: u64, venue: &str) -> u64 {
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(c, v, _)| *c == chain && v.eq_ignore_ascii_case(venue)).map_or(0, |(_, _, b)| *b)
}

pub fn opened_at(chain: u64, venue: &str, block: u64) {
    let mut o = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    o.retain(|(c, v, _)| !(*c == chain && v.eq_ignore_ascii_case(venue)));
    o.push((chain, venue.to_ascii_lowercase(), block));
}

pub fn noted_row(data: &str, owner: &str, r: &eravon_orders::table::Row) {
    if r.case_id.is_empty() {
        return;
    }
    if let Some(b) = r.block.filter(|b| *b > 0) {
        opened_at(r.chain_id, &r.instance, b);
    }
    let Some(case) = Case::new(r.chain_id, &r.instance, &r.case_id) else { return };
    match (r.chain.as_ref(), load_case(data, owner, Some(r.chain_id), &r.instance)) {
        (Some(_), Some(f)) if kept_ahead(&f) => {}
        (Some(v), Some(f)) => note(data, owner, &f, Seen { view: v.clone(), keys: Vec::new() }),
        _ => ask(data, owner, &Want::Case(case)),
    }
}

#[cfg(test)]
pub(super) fn forget_case(data: &str, owner: &str, chain: u64, venue: &str) {
    if let Some(b) = BEGAN.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        b.retain(|(d, _), _| d != data);
    }
    for o in lineage(data, owner) {
        let _ = kept(data).delete(&o, Shelf::Post, &case_name(chain, venue));
    }
}

#[cfg(test)]
mod again_tests {
    #[test]
    fn a_failed_read_is_asked_again_only_after_a_pause_and_a_pick_holds_only_for_the_turn_after_its_check() {
        assert!(!super::ask_again(1_000, 1_000 + super::ASK_AGAIN_MS - 1), "victim: a node asked again on every turn of the listener");
        assert!(super::ask_again(1_000, 1_000 + super::ASK_AGAIN_MS), "victim: a letter left sending after one failed read, never asked again");
        assert!(super::checked_now(7, 7) && super::checked_now(7, 8));
        assert!(!super::checked_now(7, 9), "victim: evidence sealed to a judge key read long before, in the same unlocked session");
        assert!(super::pick_kept(Some("0xroot"), true, Some("0xroot")));
        assert!(!super::pick_kept(Some("0xroot"), true, Some("0xnew")), "a judge that published a new profile is picked again");
        assert!(!super::pick_kept(Some("0xroot"), true, None), "an unread profile is not taken as unchanged");
        assert!(!super::pick_kept(Some("0xroot"), false, Some("0xroot")), "a failed pick is not kept");
    }
}
