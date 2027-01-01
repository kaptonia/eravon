use crate::orders::Entry;
use crate::safe::{marks, marks_change, Lack};
use crate::say::{arr_of, bool_of, maybe, num_of, obj, str_of, text};
use crate::shelf::Change;
use crate::web::Web;
use eravon_buyer::agent::{self as ag, Handed, Terms};
use eravon_buyer::page::send::Key;
use eravon_galeed::vault::Zeroizing;
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_order_form::derive;
use eravon_store::vault::Seat;
use eravon_web_post::desk::Other;
use eravon_web_post::keys::Held;
use std::rc::Rc;

pub const KIND: &str = "agent-key";
pub const ORDER_KIND: &str = "agent-order";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Made,
    On,
    Stopping,
    Stopped,
}

impl Stage {
    const ALL: [(Stage, &'static str); 4] = [(Stage::Made, "made"), (Stage::On, "on"), (Stage::Stopping, "stopping"), (Stage::Stopped, "stopped")];

    fn word(self) -> &'static str {
        Stage::ALL.iter().find(|(s, _)| *s == self).map_or("", |(_, w)| w)
    }

    fn of(w: &str) -> Option<Stage> {
        Stage::ALL.iter().find(|(_, x)| *x == w).map(|(s, _)| *s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentKey {
    pub seat: Seat,
    pub i: u32,
    pub address: String,
    pub payout: String,
    pub fund: Option<String>,
    pub chains: Vec<u64>,
    pub at: u64,
    pub pair: Option<([u8; 32], String)>,
    pub stage: Stage,
    pub limit: String,
    pub fee: String,
    pub adding: Vec<u64>,
    pub to: Option<(u32, String)>,
    pub moved: Vec<u64>,
    pub taken: Option<String>,
    pub idle: bool,
    pub unasked: bool,
    pub relock: bool,
}

pub fn role_of(seat: Seat) -> &'static str {
    ag::role_of(seat)
}

pub fn owner_index(seat: Seat, i: u32) -> u32 {
    i.saturating_mul(2).saturating_add(u32::from(seat == Seat::Seller))
}

impl AgentKey {
    pub fn new(seat: Seat, i: u32, address: String) -> AgentKey {
        AgentKey { seat, i, address, payout: String::new(), fund: None, chains: Vec::new(), at: 0, pair: None, stage: Stage::Made, limit: String::new(), fee: String::new(), adding: Vec::new(), to: None, moved: Vec::new(), taken: None, idle: false, unasked: false, relock: false }
    }

    pub fn terms(&self) -> Terms {
        Terms { address: self.address.to_ascii_lowercase(), seat: self.seat, payout: self.payout.to_ascii_lowercase(), fund: self.fund.as_ref().map(|f| f.to_ascii_lowercase()), chains: self.chains.clone(), at: self.at }
    }

    pub fn word(&self) -> &'static str {
        if self.seat == Seat::Buyer { "buyer" } else { "shop" }
    }

    pub fn live(&self) -> bool {
        matches!(self.stage, Stage::On | Stage::Stopping)
    }

    pub fn buys(&self) -> bool {
        self.seat == Seat::Buyer && (self.live() || (self.stage == Stage::Stopped && self.idle))
    }

    pub fn holds(&self, chain: u64) -> String {
        match &self.to {
            Some((_, next)) if self.moved.contains(&chain) => next.clone(),
            _ => self.address.clone(),
        }
    }

    pub fn raw(&self) -> Option<Raw> {
        let nums = |v: &[u64]| Out::A(v.iter().map(|c| Out::N(*c)).collect());
        let s = |x: &str| text(x);
        read_raw(&write(&obj(vec![
            ("adding", nums(&self.adding)),
            ("address", s(&self.address)),
            ("at", Out::N(self.at)),
            ("chains", nums(&self.chains)),
            ("fee", s(&self.fee)),
            ("fund", maybe(self.fund.clone(), text)),
            ("i", Out::N(self.i.into())),
            ("idle", Out::B(self.idle)),
            ("kind", s(KIND)),
            ("limit", s(&self.limit)),
            ("moved", nums(&self.moved)),
            ("pair", maybe(self.pair.as_ref(), |(h, id)| obj(vec![("half", text(eravon_terms::form::b64url_encode(h))), ("id", s(id))]))),
            ("payout", s(&self.payout)),
            ("relock", Out::B(self.relock)),
            ("seat", s(self.seat.word())),
            ("stage", s(self.stage.word())),
            ("taken", maybe(self.taken.clone(), text)),
            ("to", maybe(self.to.as_ref(), |(i, a)| obj(vec![("address", s(a)), ("i", Out::N((*i).into()))]))),
            ("unasked", Out::B(self.unasked)),
        ])))
        .ok()
    }

    pub fn read(v: &Raw) -> Option<AgentKey> {
        if str_of(v, "kind").as_deref() != Some(KIND) {
            return None;
        }
        let nums = |k: &str| -> Vec<u64> { arr_of(v, k).iter().filter_map(Raw::as_u64).collect() };
        let pair = v.get("pair").and_then(|p| Some((eravon_terms::form::b64url_decode(&str_of(p, "half")?)?.try_into().ok()?, str_of(p, "id")?)));
        Some(AgentKey {
            seat: ag::seat_of(&str_of(v, "seat")?)?,
            i: u32::try_from(num_of(v, "i")?).ok()?,
            address: str_of(v, "address").filter(|a| ag::is_address(a))?,
            payout: str_of(v, "payout")?,
            fund: str_of(v, "fund"),
            chains: nums("chains"),
            at: num_of(v, "at")?,
            pair,
            stage: Stage::of(&str_of(v, "stage")?)?,
            limit: str_of(v, "limit").unwrap_or_default(),
            fee: str_of(v, "fee").unwrap_or_default(),
            adding: nums("adding"),
            to: v.get("to").and_then(|t| Some((u32::try_from(num_of(t, "i")?).ok()?, str_of(t, "address")?))),
            moved: nums("moved"),
            taken: str_of(v, "taken"),
            idle: bool_of(v, "idle").unwrap_or(false),
            unasked: bool_of(v, "unasked").unwrap_or(false),
            relock: bool_of(v, "relock").unwrap_or(false),
        })
    }
}

fn seed(entropy: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let phrase = Zeroizing::new(eravon_galeed::words::from_entropy(entropy)?);
    Some(Zeroizing::new(eravon_galeed::words::seed(&phrase, "")?.to_vec()))
}

fn at(seed: &[u8], role: &str, i: u32) -> Option<(String, Zeroizing<[u8; 32]>)> {
    let key = Zeroizing::new(derive::at(seed, &derive::path_of(role, i).ok()?).ok()?);
    Some((derive::address(&key).ok()?.to_ascii_lowercase(), key))
}

fn newest(mut all: Vec<AgentKey>) -> Vec<AgentKey> {
    all.sort_by(|a, b| (a.seat.word(), a.i, std::cmp::Reverse((a.at, a.stage as u8))).cmp(&(b.seat.word(), b.i, std::cmp::Reverse((b.at, b.stage as u8)))));
    all.dedup_by(|b, a| a.seat == b.seat && a.i == b.i);
    all
}

impl Web {
    fn seed_here(&self) -> Option<Zeroizing<Vec<u8>>> {
        let (safe, open) = (self.safe.as_ref()?, self.open.as_ref()?);
        seed(&safe.entropy(&open.master)?)
    }

    pub(crate) fn seed_bytes(&self) -> Option<Zeroizing<Vec<u8>>> {
        self.seed_here()
    }

    pub(crate) fn agent_at(&self, seat: Seat, i: u32) -> Option<(String, Zeroizing<[u8; 32]>)> {
        at(&self.seed_here()?, role_of(seat), i)
    }

    pub(crate) fn owner_at(&self, seat: Seat, i: u32) -> Option<(String, Zeroizing<[u8; 32]>)> {
        at(&self.seed_here()?, derive::ROLE_AGENT_OWNER, owner_index(seat, i))
    }

    pub(crate) fn fill_agents(&mut self) {
        let all = self.open.as_ref().and_then(|o| marks(&self.shelf, &o.master)).unwrap_or_default();
        self.agents.keys = newest(all.iter().filter_map(AgentKey::read).collect());
    }

    pub(crate) fn agent_now(&self, seat: Seat) -> Option<&AgentKey> {
        self.agents.keys.iter().rev().find(|k| k.seat == seat && k.stage != Stage::Stopped)
    }

    pub(crate) fn agent_by(&self, address: &str) -> Option<&AgentKey> {
        self.agents.keys.iter().find(|k| k.stage != Stage::Stopped && k.address.eq_ignore_ascii_case(address))
    }

    pub(crate) fn tops_up(&self, t: &eravon_buyer::agent::Topup) -> Option<&AgentKey> {
        self.agent_by(&t.key).filter(|k| t.what != eravon_buyer::agent::Top::Limit || k.stage != Stage::Stopping)
    }

    pub(crate) fn next_index(&self, seat: Seat) -> u32 {
        self.agents.keys.iter().filter(|k| k.seat == seat).map(|k| k.i.max(k.to.as_ref().map_or(0, |t| t.0)) + 1).max().unwrap_or(0)
    }

    pub(crate) fn agent_change(&self, k: &AgentKey) -> Result<Change, Lack> {
        let master = self.open.as_ref().map(|o| o.master.clone()).ok_or(Lack::Memory)?;
        let mut all = marks(&self.shelf, &master).ok_or(Lack::Memory)?;
        all.retain(|x| !AgentKey::read(x).is_some_and(|x| x.seat == k.seat && x.i == k.i));
        all.extend(k.raw());
        marks_change(&self.host, &master, &all)
    }

    pub(crate) fn agent_becomes(&mut self, k: AgentKey, then: impl FnOnce(&mut Web, bool) + 'static) {
        match self.agent_change(&k) {
            Ok(c) => self.later(vec![c], move |w, took| {
                if took {
                    w.takes_agent(k);
                }
                then(w, took);
            }),
            Err(_) => then(self, false),
        }
    }

    pub(crate) fn takes_agent(&mut self, k: AgentKey) {
        let known = self.agents.keys.iter().any(|x| x.address == k.address && x.to == k.to && x.stage == k.stage);
        self.agents.keys.retain(|x| !(x.seat == k.seat && x.i == k.i));
        self.agents.keys.push(k);
        self.agents.keys = newest(std::mem::take(&mut self.agents.keys));
        if !known {
            self.seats_again();
        }
    }

    pub(crate) fn seats_again(&mut self) {
        if self.desk.is_some() && self.open.is_some() {
            self.get_up();
            self.sit_down();
        }
    }

    pub(crate) fn agent_desks(&self) -> Vec<Other> {
        let Some(seed) = self.seed_here().filter(|_| !self.agents.keys.is_empty()) else { return Vec::new() };
        let held = |i: u32| at(&seed, derive::ROLE_AGENT_BUYER, i).map(|(a, k)| Rc::new(Held::new(&a, *k)) as Rc<dyn eravon_web_post::desk::Keys>);
        self.agents.keys.iter().filter(|k| k.seat == Seat::Buyer && k.stage != Stage::Made).filter_map(|k| {
            let old = held(k.i)?;
            match &k.to {
                Some((next, _)) if !k.moved.is_empty() => Some(Other { keys: held(*next)?, formers: vec![old] }),
                _ => Some(Other { keys: old, formers: Vec::new() }),
            }
        }).collect()
    }

    pub(crate) fn key_of(&self, who: &str) -> Option<Key> {
        if self.address().is_some_and(|a| a.eq_ignore_ascii_case(who)) {
            return self.buyer_key().map(|k| Key::new(k.bytes()));
        }
        let (seat, i) = self.agents.keys.iter().find_map(|k| {
            let next = k.to.as_ref().filter(|(_, a)| a.eq_ignore_ascii_case(who)).map(|(i, _)| *i);
            k.address.eq_ignore_ascii_case(who).then_some(k.i).or(next).map(|i| (k.seat, i))
        })?;
        self.agent_at(seat, i).map(|(_, k)| Key::new(*k))
    }

    pub(crate) fn buyers(&self) -> Vec<String> {
        let mine = self.address().map(|a| a.to_ascii_lowercase());
        mine.into_iter().chain(self.agents.keys.iter().filter(|k| k.seat == Seat::Buyer && k.stage != Stage::Made).map(|k| k.address.to_ascii_lowercase())).collect()
    }

    pub(crate) fn is_ours(&self, a: &str) -> bool {
        self.address().is_some_and(|m| m.eq_ignore_ascii_case(a)) || self.agents.keys.iter().any(|k| k.address.eq_ignore_ascii_case(a) || k.to.as_ref().is_some_and(|(_, n)| n.eq_ignore_ascii_case(a)))
    }

    pub(crate) fn buys_on(&self, chain: u64) -> Vec<String> {
        let mine = self.address().map(|a| a.to_ascii_lowercase());
        mine.into_iter().chain(self.agents.keys.iter().filter(|k| k.seat == Seat::Buyer && k.stage != Stage::Made && k.chains.contains(&chain)).map(|k| k.address.to_ascii_lowercase())).collect()
    }

    pub(crate) fn acts_for(&self, chain: u64, buyer: &str) -> Option<String> {
        let held = self.agents.keys.iter().find(|k| k.seat == Seat::Buyer && k.address.eq_ignore_ascii_case(buyer));
        held.map(|k| k.holds(chain)).or_else(|| self.address()).map(|a| a.to_ascii_lowercase())
    }

    pub(crate) fn agent_order(&self, e: &Entry<'_>) -> bool {
        self.agents.keys.iter().any(|k| k.address.eq_ignore_ascii_case(&e.buyer()))
    }

    pub(crate) fn names_on(&self, chains: &[u64]) -> Out {
        Out::A(chains.iter().map(|c| text(self.name_on(*c))).collect())
    }

    pub(crate) fn line_of(&self, k: &AgentKey) -> Option<String> {
        let (half, id) = k.pair.clone()?;
        let owner = self.owner_at(k.seat, k.i)?.0;
        let key = *self.agent_at(k.seat, k.i)?.1;
        ag::sealed(&Handed::Key { terms: k.terms(), key, id, owner, site: self.market_host()? }, &half).ok()
    }

    pub(crate) fn change_line(&self, k: &AgentKey) -> Option<String> {
        let (half, _) = k.pair.clone()?;
        let t = k.terms();
        let sig = ag::signed(&*self.owner_at(k.seat, k.i)?.1, &t.change_text())?;
        ag::sealed(&Handed::Change { terms: t, sig }, &half).ok()
    }

    pub(crate) fn market_host(&self) -> Option<String> {
        let m = self.site.as_ref()?.market.as_ref()?;
        Some(m.split_once("://")?.1.split('/').next()?.to_ascii_lowercase())
    }
}

pub fn order_raw(o: &crate::safe::Order) -> Option<Raw> {
    read_raw(&write(&obj(vec![("at", Out::N(o.at)), ("kind", text(ORDER_KIND)), ("pack", text(o.pack.clone()))]))).ok()
}

pub fn order_read(v: &Raw) -> Option<crate::safe::Order> {
    if str_of(v, "kind").as_deref() != Some(ORDER_KIND) {
        return None;
    }
    let (at, pack) = (num_of(v, "at")?, str_of(v, "pack")?);
    let p = eravon_link::pack::pack(pack.as_bytes()).ok()?;
    Some(crate::safe::Order { id: p.case_id, at, pack })
}

fn place_of(seed: &[u8], seat: Seat, i: u32, on: &[(u64, eravon_buyer::page::check::On)]) -> Result<Option<AgentKey>, String> {
    let (address, _) = at(seed, role_of(seat), i).ok_or("derive")?;
    let mut k = AgentKey::new(seat, i, address.clone());
    k.stage = Stage::On;
    for (chain, on) in on {
        let t = ag::trace(&on.wire(), seat, &address).map_err(|f| f.name().to_string())?;
        if t.blank() {
            continue;
        }
        k.chains.push(*chain);
        if let Some(to) = t.handed_to.map(|a| a.to_ascii_lowercase()) {
            match (1..=ag::QUIET_KEYS).find_map(|n| at(seed, role_of(seat), i + n).filter(|(a, _)| *a == to).map(|_| i + n)) {
                Some(n) => {
                    k.to = Some((n, to));
                    k.moved.push(*chain);
                }
                None => k.taken = Some(to),
            }
        }
    }
    if k.chains.is_empty() {
        return Ok(None);
    }
    k.chains.sort_unstable();
    k.stage = match (&k.taken, k.moved.is_empty()) {
        (Some(_), _) => Stage::Stopped,
        (_, true) => Stage::On,
        _ if k.moved.len() == k.chains.len() => Stage::Stopped,
        _ => Stage::Stopping,
    };
    Ok(Some(k))
}

pub fn sought(on: &[(u64, eravon_buyer::page::check::On)], seed: &[u8]) -> Result<Vec<AgentKey>, String> {
    let mut all = Vec::new();
    for seat in [Seat::Buyer, Seat::Seller] {
        ag::walked(|i| {
            let k = place_of(seed, seat, i, on)?;
            let blank = k.is_none();
            all.extend(k);
            Ok::<bool, String>(blank)
        })?;
    }
    let nexts: Vec<(Seat, u32)> = all.iter().filter_map(|k: &AgentKey| k.to.as_ref().map(|(i, _)| (k.seat, *i))).collect();
    all.retain(|k| !nexts.contains(&(k.seat, k.i)) || !k.moved.is_empty());
    Ok(all)
}
