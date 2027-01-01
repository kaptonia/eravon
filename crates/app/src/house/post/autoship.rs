use super::ops::{self, CaseRef, Sending};
use eravon_casepost::book::Session as Directory;
use eravon_casepost::post;
use eravon_cli::deskops::buyerpage::{Ship, SHIP_PART};
use eravon_literals::json::Out;
use eravon_orders::shipto;
use eravon_shipto::auto;
use eravon_store::record::Kind;
use eravon_store::seam::Box_;
use eravon_store::vault::Seat;

pub use eravon_shipto::auto::{AWAITING_ACCEPT, NOT_SET_UP, NO_ADDRESS, SELLER_NOT_SET_UP};

pub const WAITING: &str = "waiting";
pub const READY: &str = "ready";
pub const SENDING: &str = "sending";
pub const SENT: &str = "sent";
pub const FAILED: &str = "failed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paid {
    pub instance: String,
    pub owner: String,
    pub record: String,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub instance: String,
    pub label: Option<String>,
    pub state: &'static str,
    pub why: String,
}

impl Row {
    pub fn out(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        Out::O(vec![("instance", s(&self.instance)), ("label", self.label.clone().map_or(Out::Null, Out::S)), ("state", s(self.state)), ("why", if self.why.is_empty() { Out::Null } else { s(&self.why) })])
    }
}

pub struct Round<'a> {
    pub x: Sending<'a>,
    pub send: bool,
    pub leave: Option<String>,
}

type Held = (String, String);

static HELD: std::sync::Mutex<Vec<Held>> = std::sync::Mutex::new(Vec::new());
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn held_key(data: &str, me: &str, instance: &str) -> String {
    format!("{data}|{}|{}", me.to_ascii_lowercase(), instance.to_ascii_lowercase())
}

pub fn held(data: &str, me: &str, instance: &str) -> Option<String> {
    let k = held_key(data, me, instance);
    HELD.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(x, _)| *x == k).map(|(_, w)| w.clone())
}

pub fn forget() {
    HELD.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn hold(data: &str, me: &str, r: &Row) {
    let k = held_key(data, me, &r.instance);
    let mut h = HELD.lock().unwrap_or_else(|e| e.into_inner());
    h.retain(|(x, _)| *x != k);
    if !r.why.is_empty() {
        h.push((k, r.why.clone()));
    }
}

fn paid_for(data: &str, me: &str) -> Vec<Paid> {
    let Ok(st) = eravon_vault::store::open_read(data) else { return Vec::new() };
    let mut out: Vec<Paid> = Vec::new();
    for owner in super::facts::lineage(data, me) {
        for r in st.list(&owner, Box_::Packs).unwrap_or_default().into_iter().filter(|r| r.kind == Kind::OrderFile && r.parts.iter().any(|(n, _)| n == SHIP_PART)) {
            let Some(instance) = r.field("instance").map(str::to_ascii_lowercase) else { continue };
            let kept = eravon_cli::deskops::buyerpage::ship_of(data, &owner, &r.id);
            if kept == Some(Ship { wanted: true, auto: true }) && !out.iter().any(|p| p.instance == instance) {
                out.push(Paid { instance, owner: owner.clone(), record: r.id.clone(), at: r.created });
            }
        }
    }
    out.sort_by_key(|p| p.at);
    out
}

fn over(f: &super::facts::CaseFacts) -> bool {
    f.phase > eravon_deliver::deliver::FUNDED
}

fn left(data: &str, me: &str, p: &Paid) -> bool {
    if super::facts::load_case(data, me, None, &p.instance).is_some_and(|f| over(&f)) {
        return false;
    }
    let Ok(super::Found::Here(c)) = super::case_known(data, me, Seat::Buyer, &p.instance) else { return true };
    match super::ship::last_sent(data, me, &c) {
        Ok(Some(h)) => mine(data, p, &h.id) && super::ship::to_seller(data, me, &c, &h.id).is_some_and(|d| !d.done()),
        _ => true,
    }
}

fn mine(data: &str, p: &Paid, letter: &str) -> bool {
    eravon_cli::deskops::buyerpage::auto_letter(data, &p.owner, &p.record).as_deref() == Some(letter)
}

pub fn due(data: &str, me: &str) -> bool {
    shipto::auto_on(data, me).unwrap_or(false) && paid_for(data, me).iter().any(|p| left(data, me, p))
}

pub fn round(r: &Round<'_>) -> Vec<Row> {
    let Ok(_turn) = TURN.try_lock() else { return Vec::new() };
    let (data, me) = (r.x.data, r.x.me);
    let Ok(book) = shipto::book(data, me) else { return Vec::new() };
    if !book.auto || ops::company(data, me) {
        return Vec::new();
    }
    let mut pulled = false;
    let mut rows = Vec::new();
    for p in paid_for(data, me) {
        if r.leave.as_deref().is_some_and(|i| i.eq_ignore_ascii_case(&p.instance)) {
            continue;
        }
        let got = left(data, me, &p).then(|| one(r, &book, &p, &mut pulled)).flatten().map(|(state, why)| Row { instance: p.instance.clone(), label: crate::house::shipto::default_label(&book), state, why });
        let done = Row { instance: p.instance, label: None, state: SENT, why: String::new() };
        hold(data, me, got.as_ref().unwrap_or(&done));
        rows.extend(got);
    }
    super::listen::bump();
    rows
}

fn name_of(e: &str) -> String {
    e.split_once(": ").map_or(e, |(n, _)| n).to_string()
}

fn one(r: &Round<'_>, book: &shipto::Book, p: &Paid, pulled: &mut bool) -> Option<(&'static str, String)> {
    let (x, instance) = (&r.x, p.instance.as_str());
    let waits = |why: &str| Some((WAITING, why.to_string()));
    let c = match super::case_known(x.data, x.me, Seat::Buyer, instance) {
        Ok(super::Found::Here(c)) => c,
        Ok(super::Found::NotYet) if x.inline => match super::case_on_chain(x.data, x.me, Seat::Buyer, instance) {
            Ok(c) => c,
            Err(e) if e.starts_with(ops::E_NO_CASE) => return waits(AWAITING_ACCEPT),
            Err(e) => return Some((WAITING, name_of(&e))),
        },
        Ok(super::Found::NotYet) => return waits(AWAITING_ACCEPT),
        Err(e) if e.starts_with(ops::E_NO_CASE) => return waits(AWAITING_ACCEPT),
        Err(e) => return Some((WAITING, name_of(&e))),
    };
    let f = match super::facts::case_since(x.data, x.me, &c.case, if x.inline { super::facts::stamp() } else { 0 }, x.inline) {
        eravon_casepost::host::Known::Is(f) => f,
        eravon_casepost::host::Known::No((n, _)) => return Some((WAITING, n)),
        eravon_casepost::host::Known::NotYet => return waits(AWAITING_ACCEPT),
    };
    let last = match super::ship::last_sent(x.data, x.me, &c) {
        Err(_) if over(&f) => return None,
        Err(e) => return Some((WAITING, name_of(&e))),
        Ok(h) => h.map(|h| h.id),
    };
    let sent = last.as_deref().map_or(auto::Sent::None, |id| if mine(x.data, p, id) { auto::Sent::ByItself } else { auto::Sent::ByHand });
    let look = auto::Look { over: over(&f), sent, accepted: f.judge_accepted(), address: book.default_one().is_some(), set_up: post::need_on(&x.home()).is_ok() };
    let k = match (auto::next(&look), book.default_one()) {
        (auto::Next::Nothing, _) => return None,
        (auto::Next::CarryOn, _) => return last.and_then(|id| again(r, &c, &id)),
        (auto::Next::Wait(why), _) => return waits(why),
        (auto::Next::FindSeller, None) => return waits(NO_ADDRESS),
        (auto::Next::FindSeller, Some(k)) => k,
    };
    let seller = f.members().ok().and_then(|m| m.parties.iter().find(|p| ops::role_word(&m, &p.address) == "seller").map(|p| p.address.clone()))?;
    let mut dir = Directory::directory(&ops::directory(), x.now);
    let found = dir.find(&seller);
    dir.close();
    if let Some(why) = auto::seller(found.word()) {
        return waits(why);
    }
    if !r.send {
        return Some((READY, String::new()));
    }
    if !std::mem::replace(pulled, true) && ops::pull_all(x.s, x.data, x.now).is_err() {
        return waits(auto::RELAY_DOWN);
    }
    match super::ship::enter_first(x, &c, k) {
        Ok(None) => None,
        Ok(Some(w)) => {
            if let Ok(st) = eravon_vault::store::open_write(x.data, crate::house::seam::WRITER, x.now) {
                let _ = eravon_cli::deskops::buyerpage::keep_auto_letter(&st, &p.owner, &p.record, &w.out.id, x.now);
            }
            Some(carry(x, &c, &w.out.id))
        }
        Err(e) if e.starts_with(eravon_casepost::refuse::HIDDEN_NO_JUDGE) => waits(AWAITING_ACCEPT),
        Err(e) => Some((WAITING, name_of(&e))),
    }
}

fn carry(x: &Sending<'_>, c: &CaseRef, id: &str) -> (&'static str, String) {
    let _ = ops::deliver(x, c, id);
    reached(x, c, id)
}

fn reached(x: &Sending<'_>, c: &CaseRef, id: &str) -> (&'static str, String) {
    match super::ship::to_seller(x.data, x.me, c, id) {
        Some(d) if d.done() => (SENT, String::new()),
        Some(d) if d.state == post::SENDING => (SENDING, d.why.unwrap_or_default()),
        Some(d) => (FAILED, d.why.unwrap_or(d.state)),
        None => (SENDING, String::new()),
    }
}

fn again(r: &Round<'_>, c: &CaseRef, id: &str) -> Option<(&'static str, String)> {
    let x = &r.x;
    let d = super::ship::to_seller(x.data, x.me, c, id)?;
    if d.done() {
        return None;
    }
    if !r.send {
        return Some(reached(x, c, id));
    }
    if d.state == post::SENDING {
        return Some(carry(x, c, id));
    }
    let _ = ops::resend(x, c, id, Some(&d.address));
    Some(reached(x, c, id))
}
