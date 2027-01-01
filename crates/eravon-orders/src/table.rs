use eravon_dispute::view::{self, CaseView};
use eravon_scan::scan::{self as a3, Side};
#[cfg(feature = "net")]
use eravon_store::record::Kind;
#[cfg(feature = "net")]
use eravon_store::seam::Box_;
use eravon_store::settings::TokenRow;
use eravon_vault::tokens;
#[cfg(feature = "net")]
use eravon_watch::order;
use eravon_watch::order::{Order, State};

use crate::status::{self, Status};
#[cfg(feature = "net")]
use crate::a5w;
use crate::{Why, Wire, a3w, why};

#[cfg(not(feature = "net"))]
#[path = "page/rows.rs"]
pub mod rows;

#[derive(Clone, Debug)]
pub struct Row {
    pub chain_id: u64,
    pub instance: String,
    pub case_id: String,
    pub record: String,
    pub number: String,
    pub buyer: String,
    pub party: String,
    pub label: String,
    pub product: String,
    pub amount: String,
    pub token: String,
    pub status: Result<Status, Why>,
    pub deadline: u64,
    pub placed: u64,
    pub block: Option<u64>,
    pub chain: Option<CaseView>,
    pub local: Option<State>,
    pub handed: bool,
    pub note: String,
    pub seen: status::Seen,
    pub terms_hash: String,
    pub decimals: Option<u64>,
    pub past: bool,
    pub logic: String,
    pub series: Option<eravon_terms::doc::Series>,
    pub unread: Option<Why>,
}

pub fn in_flight(rows: &[Row], fund: &str) -> Vec<(String, eravon_terms::u256::U256)> {
    let mut out: Vec<(String, eravon_terms::u256::U256)> = Vec::new();
    for v in rows.iter().filter_map(|r| r.chain.as_ref()) {
        if v.deposit.is_zero() || !v.seller_fund.eq_ignore_ascii_case(fund) {
            continue;
        }
        let token = v.token.to_ascii_lowercase();
        match out.iter_mut().find(|(t, _)| *t == token) {
            Some((_, sum)) => *sum = sum.overflowing_add(&v.deposit).0,
            None => out.push((token, v.deposit)),
        }
    }
    out
}

impl Row {
    pub fn keeps(&mut self, old: &Row) -> bool {
        let Err(e) = &self.status else { return false };
        if !eravon_watch::act::unread(&e.0) || old.status.is_err() || self.chain_id != old.chain_id || !self.instance.eq_ignore_ascii_case(&old.instance) {
            return false;
        }
        self.unread = Some(e.clone());
        (self.status, self.chain, self.deadline) = (old.status.clone(), old.chain.clone(), old.deadline);
        true
    }

    pub fn shape(&self) -> String {
        format!("{:?}", Row { unread: None, ..self.clone() })
    }

    pub fn on_former(&self) -> bool {
        self.past && !self.trial()
    }

    pub fn trial(&self) -> bool {
        self.past && eravon_literals::constants::trial_logic(&self.logic)
    }

    pub fn wire<'a>(&'a self, w: &Wire<'a>) -> Wire<'a> {
        Wire { logic: if self.logic.is_empty() { w.logic } else { &self.logic }, ..*w }
    }
}

pub fn keep_read(old: &[Row], fresh: &mut [Row]) {
    for r in fresh.iter_mut() {
        if let Some(o) = old.iter().find(|o| o.chain_id == r.chain_id && o.instance.eq_ignore_ascii_case(&r.instance)) {
            r.keeps(o);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Table {
    pub rows: Vec<Row>,
    pub foreign: u64,
    pub agreement: String,
    pub unscanned: Option<Why>,
}

impl Table {
    pub fn complete(self) -> Result<Table, Why> {
        match self.unscanned {
            Some(w) => Err(w),
            None => Ok(self),
        }
    }
}

#[cfg(feature = "net")]
struct Local {
    chain: u64,
    instance: String,
    case_id: String,
    record: String,
    created: u64,
    order: Option<Order>,
    state: Option<State>,
    decimals: Option<u64>,
    until: u64,
    handed_by: Option<String>,
    past: Option<String>,
    series: Option<eravon_terms::doc::Series>,
    party: String,
}

pub const CONFIRM_HANDED: &str = "confirmHanded";

pub const CONFIRM_BY: &str = "confirmBy";

pub fn pack_of(bytes: &[u8]) -> Option<std::sync::Arc<eravon_link::pack::Pack>> {
    let read = eravon_vault::kept::worked("pack", bytes, || eravon_link::pack::pack(bytes).ok().map(std::sync::Arc::new));
    (*read).clone()
}

pub fn listing_of(bytes: &[u8]) -> Option<std::sync::Arc<eravon_link::listing::Listing>> {
    let read = eravon_vault::kept::worked("listing", bytes, || eravon_link::listing::listing(bytes).ok().map(std::sync::Arc::new));
    (*read).clone()
}

pub fn hand_holds(w: &Wire<'_>, by: &str, instance: &str, case_id: &str) -> Result<bool, Why> {
    eravon_watch::order::still_acting(w, by, instance, case_id)
}


#[cfg(feature = "net")]
fn hand_of(r: &eravon_store::record::Record, owner: &str) -> Option<String> {
    r.field(CONFIRM_HANDED).is_some_and(|x| !x.is_empty()).then(|| r.field(CONFIRM_BY).filter(|k| !k.is_empty()).unwrap_or(owner).to_ascii_lowercase())
}

#[cfg(feature = "net")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandOut {
    pub record: String,
    pub instance: String,
    pub chain: u64,
    pub by: String,
}

#[cfg(feature = "net")]
pub fn hand_outs(data: &str, owners: &[String]) -> Result<Vec<HandOut>, Why> {
    let s = eravon_vault::store::open_read(data).map_err(a5w)?;
    let mut out = Vec::new();
    for o in owners {
        let rows = match s.list(o, Box_::Packs) {
            Ok(r) => r,
            Err(eravon_store::fault::Fault::Missing(_)) => continue,
            Err(e) => return Err(a5w(e)),
        };
        for r in rows.into_iter().filter(|r| r.kind == Kind::OrderFile) {
            let Some(by) = hand_of(&r, o) else { continue };
            let chain = s.part(o, Box_::Packs, &r.id, "pack.json").ok().and_then(|p| pack_of(&p)).map_or(0, |p| p.listing.chain_id);
            out.push(HandOut { record: r.id.clone(), instance: r.field("instance").unwrap_or_default().to_ascii_lowercase(), chain, by });
        }
    }
    Ok(out)
}

#[cfg(feature = "net")]
fn in_force(w: &Wire<'_>, l: Option<&Local>) -> bool {
    l.and_then(|l| l.handed_by.as_deref().map(|k| (k, l.instance.as_str(), l.case_id.as_str()))).is_some_and(|(k, at, case)| hand_holds(w, k, at, case).unwrap_or(true))
}

#[cfg(feature = "net")]
pub fn handed_on(data: &str, owners: &[String], instance: &str, w: &Wire<'_>) -> Result<bool, Why> {
    for o in owners {
        if let Some((by, case_id)) = locals(data, o, Side::Buyer, w.table.on)?.into_iter().find(|l| l.instance.eq_ignore_ascii_case(instance)).and_then(|l| l.handed_by.map(|by| (by, l.case_id))) {
            return hand_holds(w, &by, instance, &case_id);
        }
    }
    Ok(false)
}

#[cfg(feature = "net")]
fn locals(data: &str, me: &str, side: Side, chain: u64) -> Result<Vec<Local>, Why> {
    locals_on(data, me, side, Some(chain))
}

#[cfg(feature = "net")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Party {
    pub party: String,
    pub chain: u64,
    pub instance: String,
}

#[cfg(feature = "net")]
pub fn parties(data: &str, owners: &[String], side: Side) -> Result<Vec<Party>, Why> {
    let mut out = Vec::new();
    for o in owners {
        out.extend(locals_on(data, o, side, None)?.into_iter().filter(|l| !l.party.is_empty() && !l.instance.is_empty()).map(|l| Party { party: l.party, chain: l.chain, instance: l.instance }));
    }
    Ok(out)
}

#[cfg(feature = "net")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub chain: u64,
    pub instance: String,
    pub record: String,
    pub product: String,
}

#[cfg(feature = "net")]
pub fn known(data: &str, owners: &[String], side: Side) -> Result<Vec<Known>, Why> {
    let titled = |b: &eravon_galeed::Value, held: Option<&str>| eravon_goods::terms::goods_of(b, held).map(|t| eravon_goods::terms::name_of(&t));
    let mut out = Vec::new();
    for o in owners {
        for l in locals_on(data, o, side, None)? {
            let product = match &l.order {
                Some(x) => {
                    let held = order::part(data, o, &x.id, PART_GOODS_TEXT).ok().and_then(|b| String::from_utf8(b).ok());
                    order::part(data, o, &x.id, &order::part_terms()).ok().and_then(|b| eravon_terms::doc::terms(&b).ok()).and_then(|t| titled(&t.block, held.as_deref()))
                }
                None => eravon_vault::store::open_read(data).ok().and_then(|s| s.part(o, Box_::Packs, &l.record, "pack.json").ok()).and_then(|b| pack_of(&b)).and_then(|p| titled(&p.listing.terms.block, None)),
            };
            out.push(Known { chain: l.chain, instance: l.instance, record: l.record, product: product.unwrap_or_default() });
        }
    }
    Ok(out)
}

#[cfg(feature = "net")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalCase {
    pub chain: u64,
    pub instance: String,
    pub case_id: String,
    pub created: u64,
    pub party: String,
}

#[cfg(feature = "net")]
pub fn disk_cases(data: &str, owners: &[String], side: Side) -> Result<Vec<LocalCase>, Why> {
    let mut out: Vec<LocalCase> = Vec::new();
    for o in owners {
        out.extend(locals_on(data, o, side, None)?.into_iter().filter(|l| !l.instance.is_empty() && !l.case_id.is_empty()).map(|l| LocalCase { chain: l.chain, instance: l.instance.to_ascii_lowercase(), case_id: l.case_id, created: l.created, party: l.party }));
    }
    Ok(out)
}

#[cfg(feature = "net")]
pub fn local_cases(data: &str, owners: &[String], side: Side) -> Result<Vec<LocalCase>, Why> {
    let mut out = disk_cases(data, owners, side)?;
    for c in scanned_for(data, owners, side) {
        match out.iter_mut().find(|l| l.chain == c.chain && l.instance.eq_ignore_ascii_case(&c.instance)) {
            Some(l) if l.party.is_empty() => l.party = c.party,
            Some(_) => {}
            None => out.push(c),
        }
    }
    Ok(out)
}

#[cfg(feature = "net")]
fn scanned_for(data: &str, owners: &[String], side: Side) -> Vec<LocalCase> {
    scanned().iter().filter(|(d, o, s, _)| d == data && *s == side && owners.iter().any(|x| x.eq_ignore_ascii_case(o))).map(|(_, _, _, c)| c.clone()).collect()
}

#[cfg(feature = "net")]
type Scanned = Vec<(String, String, Side, LocalCase)>;

#[cfg(feature = "net")]
fn scanned() -> std::sync::MutexGuard<'static, Scanned> {
    static SEEN: std::sync::Mutex<Scanned> = std::sync::Mutex::new(Vec::new());
    SEEN.lock().unwrap_or_else(|p| p.into_inner())
}

#[cfg(feature = "net")]
fn trials() -> std::sync::MutexGuard<'static, Vec<String>> {
    static HELD: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    HELD.lock().unwrap_or_else(|p| p.into_inner())
}

#[cfg(feature = "net")]
pub fn note_trial(data: &str) {
    let mut held = trials();
    if !held.iter().any(|d| d == data) {
        held.push(data.to_string());
    }
}

#[cfg(feature = "net")]
pub fn holds_trial(data: &str) -> bool {
    trials().iter().any(|d| d == data)
}

#[cfg(feature = "net")]
fn keep_scanned(data: &str, me: &str, side: Side, rows: &[Row]) {
    let mut seen = scanned();
    for r in rows.iter().filter(|r| r.block.is_some() && !r.instance.is_empty() && !r.case_id.is_empty()) {
        seen.retain(|(d, o, s, c)| !(d == data && o.eq_ignore_ascii_case(me) && *s == side && c.chain == r.chain_id && c.instance.eq_ignore_ascii_case(&r.instance)));
        seen.push((data.to_string(), me.to_ascii_lowercase(), side, LocalCase { chain: r.chain_id, instance: r.instance.to_ascii_lowercase(), case_id: r.case_id.clone(), created: r.placed, party: r.party.clone() }));
    }
}

#[cfg(feature = "net")]
fn locals_on(data: &str, me: &str, side: Side, only: Option<u64>) -> Result<Vec<Local>, Why> {
    let s = eravon_vault::store::open_read(data).map_err(a5w)?;
    let (b, kind) = match side {
        Side::Seller => (Box_::Orders, Kind::Receipt),
        Side::Buyer => (Box_::Packs, Kind::OrderFile),
    };
    let rows = match s.list(me, b) {
        Ok(r) => r,
        Err(eravon_store::fault::Fault::Missing(_)) => return Ok(Vec::new()),
        Err(e) => return Err(a5w(e)),
    };
    let mut out = Vec::new();
    for r in rows.into_iter().filter(|r| r.kind == kind) {
        let order = match side {
            Side::Seller => Some(Order::of(&r)?),
            Side::Buyer => None,
        };
        let pack = match (&order, side) {
            (None, Side::Buyer) => s.part(me, b, &r.id, "pack.json").ok().and_then(|p| pack_of(&p)),
            _ => None,
        };
        let (instance, case_id) = match &order {
            Some(o) => (o.instance.clone(), o.case_id.clone()),
            None => (r.field("instance").unwrap_or_default().to_string(), r.field("caseId").unwrap_or_default().to_string()),
        };
        let learned = match &order {
            Some(o) => o.source == eravon_watch::order::FROM_SCAN,
            None => pack.is_none(),
        };
        let until = pack.as_ref().map(|p| open_until(p)).unwrap_or(0);
        let party = match (&order, &pack) {
            (Some(o), _) => o.buyer_key.to_ascii_lowercase(),
            (None, Some(p)) => p.listing.order.seller_key.to_ascii_lowercase(),
            (None, None) => s
                .part(me, b, &r.id, "rebuilt.json")
                .ok()
                .and_then(|x| eravon_literals::json::read(&x).ok().and_then(|v| v.get("seller").and_then(|x| x.as_str()).map(str::to_ascii_lowercase)))
                .unwrap_or_default(),
        };
        let of = |l: &eravon_link::listing::Listing| (l.chain_id, l.terms.series.clone());
        let listing = match (&order, side) {
            (Some(o), _) => eravon_watch::order::part(data, me, &o.id, &eravon_watch::order::part_listing()).ok().and_then(|b| listing_of(&b)).map(|l| of(&l)),
            (None, Side::Buyer) => pack.map(|p| of(&p.listing)),
            (None, Side::Seller) => None,
        };
        let on = match (&order, &listing) {
            (Some(o), _) => eravon_watch::poll::order_chain(data, me, o),
            (None, Some((chain, _))) => *chain,
            (None, None) => r.field(eravon_watch::order::CHAIN).and_then(|x| x.parse().ok()).unwrap_or_else(|| eravon_vault::store::network(data, me).unwrap_or(eravon_literals::constants::default_network().chain_id)),
        };
        if only.is_some_and(|c| c != on) {
            continue;
        }
        let chain = on;
        if learned && !instance.is_empty() {
            let made = order.as_ref().and_then(|o| o.extra(eravon_watch::order::LOGIC)).unwrap_or(eravon_literals::constants::STANDARD_TABLE.logic);
            if eravon_standard::chain::misplaced(chain, made, &instance, &case_id) {
                continue;
            }
        }
        let past = match (&order, side) {
            _ if eravon_literals::constants::past_rows(chain).is_empty() => None,
            (Some(o), _) => eravon_watch::poll::made_logic(data, me, o),
            (None, Side::Buyer) => s
                .part(me, b, &r.id, "pack.json")
                .ok()
                .and_then(|p| pack_of(&p))
                .and_then(|p| eravon_watch::poll::past_logic(p.listing.chain_id, &p.listing.logic)),
            (None, Side::Seller) => None,
        };
        out.push(Local {
            chain,
            instance: instance.to_ascii_lowercase(),
            case_id,
            record: r.id.clone(),
            created: r.created,
            order,
            state: r.field(KEPT_STATE).filter(|_| side == Side::Buyer).and_then(ended_of),
            decimals: r.field(eravon_watch::units::FIELD).and_then(|x| x.parse().ok()),
            until,
            handed_by: if side == Side::Buyer { hand_of(&r, me) } else { None },
            past,
            series: listing.and_then(|(_, series)| series).map(|x| eravon_terms::doc::Series { id: x.id.to_ascii_lowercase(), ..x }),
            party,
        });
    }
    Ok(out)
}

pub fn shown(trial: bool, switch: bool) -> bool {
    !trial || switch
}

#[cfg(feature = "net")]
fn union(locals: Vec<Local>, cases: &[a3::Case], chain: u64) -> Vec<(Option<Local>, Option<a3::Case>)> {
    let mut out: Vec<(Option<Local>, Option<a3::Case>)> = Vec::new();
    for l in locals {
        let c = cases.iter().find(|c| l.chain == chain && c.instance.eq_ignore_ascii_case(&l.instance)).cloned();
        out.push((Some(l), c));
    }
    for c in cases {
        if !out.iter().any(|(l, x)| x.as_ref().is_some_and(|x| x.instance.eq_ignore_ascii_case(&c.instance)) && l.as_ref().is_none_or(|l| l.chain == chain)) {
            out.push((None, Some(c.clone())));
        }
    }
    out
}


#[cfg(feature = "net")]
pub fn table(data: &str, me: &str, side: Side, w: &Wire<'_>) -> Result<Table, Why> {
    table_with(data, me, side, w, None)
}

#[cfg(feature = "net")]
pub fn table_at(data: &str, me: &str, side: Side, w: &Wire<'_>, now: u64) -> Result<Table, Why> {
    table_with(data, me, side, w, Some(now))
}

#[cfg(feature = "net")]
fn table_with(data: &str, me: &str, side: Side, w: &Wire<'_>, now: Option<u64>) -> Result<Table, Why> {
    let owners = match side {
        Side::Seller => eravon_vault::store::archive_of(data, me).map_err(|e| (e.name().to_string(), e.detail()))?,
        Side::Buyer => vec![me.to_string()],
    };
    rows_on(data, &owners, &keys_of(data, me, side)?, side, &Reach::Wire(w), None, now)
}

pub fn chain_time(w: &Wire<'_>) -> Result<u64, Why> {
    eravon_chain::clock::now(w.t, w.table).map(|(n, _)| n.timestamp).map_err(|e| (e.name().to_string(), e.detail()))
}

#[cfg(feature = "net")]
pub fn keys_of(data: &str, me: &str, side: Side) -> Result<Vec<String>, Why> {
    match side {
        Side::Seller => eravon_watch::scan::party_keys(data, me),
        Side::Buyer => Ok(vec![me.to_string()]),
    }
}

#[cfg(feature = "net")]
pub fn record_at(data: &str, owners: &[String], side: Side, chain: u64, instance: &str) -> Result<Option<String>, Why> {
    for o in owners {
        if let Some(l) = locals(data, o, side, chain)?.into_iter().find(|l| l.instance.eq_ignore_ascii_case(instance)) {
            return Ok(Some(l.record));
        }
    }
    Ok(None)
}

#[cfg(feature = "net")]
pub fn table_of(data: &str, owners: &[String], keys: &[String], side: Side, w: &Wire<'_>) -> Result<Table, Why> {
    table_for(data, owners, keys, side, w, None)
}

#[cfg(feature = "net")]
pub fn table_one(data: &str, me: &str, side: Side, w: &Wire<'_>, instance: &str) -> Result<Table, Why> {
    let owners = match side {
        Side::Seller => eravon_vault::store::archive_of(data, me).map_err(|e| (e.name().to_string(), e.detail()))?,
        Side::Buyer => vec![me.to_string()],
    };
    table_for(data, &owners, &keys_of(data, me, side)?, side, w, Some(instance))
}

#[cfg(feature = "net")]
pub fn table_for(data: &str, owners: &[String], keys: &[String], side: Side, w: &Wire<'_>, only: Option<&str>) -> Result<Table, Why> {
    rows_on(data, owners, keys, side, &Reach::Wire(w), only, None)
}

#[cfg(feature = "net")]
pub fn table_unread(data: &str, me: &str, side: Side, chain: u64, why: Why) -> Result<Table, Why> {
    let owners = match side {
        Side::Seller => eravon_vault::store::archive_of(data, me).map_err(|e| (e.name().to_string(), e.detail()))?,
        Side::Buyer => vec![me.to_string()],
    };
    rows_unread(data, &owners, &keys_of(data, me, side)?, side, chain, why)
}

#[cfg(feature = "net")]
pub fn rows_unread(data: &str, owners: &[String], keys: &[String], side: Side, chain: u64, why: Why) -> Result<Table, Why> {
    rows_on(data, owners, keys, side, &Reach::Unread { chain, why }, None, None)
}

#[cfg(feature = "net")]
pub enum Reach<'a, 'b> {
    Wire(&'a Wire<'b>),
    Unread { chain: u64, why: Why },
}

#[cfg(feature = "net")]
impl Reach<'_, '_> {
    fn on(&self) -> u64 {
        match self {
            Reach::Wire(w) => w.table.on,
            Reach::Unread { chain, .. } => *chain,
        }
    }

    fn chain_id(&self) -> u64 {
        match self {
            Reach::Wire(w) => w.chain_id,
            Reach::Unread { chain, .. } => *chain,
        }
    }

    fn logic(&self) -> String {
        match self {
            Reach::Wire(w) => w.logic.to_string(),
            Reach::Unread { .. } => eravon_literals::constants::STANDARD_TABLE.logic.to_string(),
        }
    }

    fn wire(&self) -> Option<&Wire<'_>> {
        match self {
            Reach::Wire(w) => Some(w),
            Reach::Unread { .. } => None,
        }
    }
}

#[cfg(feature = "net")]
fn rows_on(data: &str, owners: &[String], keys: &[String], side: Side, reach: &Reach<'_, '_>, only: Option<&str>, now: Option<u64>) -> Result<Table, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let me = owners.first().map(String::as_str).unwrap_or_default();
    let mut cases: Vec<a3::Case> = Vec::new();
    let (mut foreign, mut agreement) = (0u64, String::new());
    let mut unscanned: Option<Why> = None;
    let scanned = match reach {
        Reach::Wire(w) => a3::by_keys(w.t, w.table, w.logic, side, keys, 0, eravon_chain::seam::Upto::Latest, &[]).map_err(a3w),
        Reach::Unread { why, .. } => Err(why.clone()),
    };
    match scanned {
        Ok(s) => {
            foreign += s.foreign;
            agreement = s.agreement.to_string();
            for c in s.cases {
                if !cases.iter().any(|x| x.instance.eq_ignore_ascii_case(&c.instance)) {
                    cases.push(c);
                }
            }
        }
        Err(e) => unscanned = Some(e),
    }
    let sweep = a3::Sweep { cases, foreign, agreement: if agreement == "single" { "single" } else { "agreed" } };
    let mut mine = Vec::new();
    for o in owners {
        mine.extend(locals(data, o, side, reach.on())?);
    }
    let pairs = union(mine, &sweep.cases, reach.on());
    let mut stamps: Vec<(u64, u64)> = Vec::new();
    let mut refused: Option<Why> = None;
    if let Some(w) = reach.wire() {
        a3::ahead_stamps(w.t, w.table, &sweep.cases.iter().map(|c| c.block).collect::<Vec<_>>());
    }
    for c in &sweep.cases {
        let Some(w) = reach.wire() else { break };
        if !stamps.iter().any(|(b, _)| *b == c.block) {
            match a3::block_stamp(w.t, w.table, c.block) {
                Ok(t) => stamps.push((c.block, t)),
                Err(e) if e.name() == eravon_chain::fault::Fault::Unread(String::new()).name() => {
                    refused.get_or_insert(a3w(e));
                }
                Err(e) => return Err(a3w(e)),
            }
        }
    }
    if let Some(e) = refused {
        return Err(e);
    }
    let stamp_of = |b: u64| stamps.iter().find(|(x, _)| *x == b).map(|(_, s)| *s).unwrap_or(0);
    let mut pairs = pairs;
    if let Some(one) = only {
        let is = |l: &Option<Local>, c: &Option<a3::Case>| c.as_ref().map(|c| c.instance.as_str()).or_else(|| l.as_ref().map(|l| l.instance.as_str())).is_some_and(|i| i.eq_ignore_ascii_case(one));
        pairs.retain(|(l, c)| is(l, c));
    }
    let labels = crate::label::all(data, me)?;
    let goods = std::cell::OnceCell::new();
    let shelf = |hashes: &[&str]| goods.get_or_init(|| eravon_goods::goods::relist::Shelf::of(data, me).ok()).as_ref()?.by_terms(data, hashes).map(|d| d.name);
    let inputs: Vec<(Option<State>, bool, String, status::Seen)> = pairs.iter().map(|(l, _)| local_inputs(l.as_ref(), side, reach.wire())).collect();
    let reads_chain = |l: &Option<Local>, c: &Option<a3::Case>, local: Option<State>| -> bool {
        c.is_some() || matches!(local, Some(State::Deployed) | Some(State::Expired)) || (side == Side::Buyer && l.is_some()) || (unscanned.is_some() && l.is_some())
    };
    let kept = crate::ended::known();
    let opened_of = |l: &Option<Local>, c: &Option<a3::Case>| {
        let ended = || l.as_ref().and_then(|l| kept.get(&(reach.chain_id(), l.instance.to_ascii_lowercase()))).filter(|k| k.view.seats == 0).map(|k| k.end.block);
        c.as_ref().map(|c| c.block).or_else(|| l.as_ref().and_then(|l| l.order.as_ref().map(|o| o.opened)).filter(|b| *b > 0)).or_else(ended).unwrap_or(0)
    };
    let instance_of = |l: &Option<Local>, c: &Option<a3::Case>| c.as_ref().map(|c| c.instance.to_ascii_lowercase()).or_else(|| l.as_ref().map(|l| l.instance.clone())).unwrap_or_default();
    let case_id_of = |l: &Option<Local>, c: &Option<a3::Case>| c.as_ref().map(|c| c.case_id.clone()).or_else(|| l.as_ref().map(|l| l.case_id.clone())).unwrap_or_default();
    let wanted: Vec<view::Sought> = pairs.iter().zip(&inputs).filter(|((l, c), i)| reads_chain(l, c, i.0)).map(|((l, c), _)| view::Sought::of(&instance_of(l, c), Some(opened_of(l, c)))).filter(|s| !s.instance.is_empty()).collect();
    let clock: Result<u64, Why> = match (now, reach) {
        (Some(t), _) => Ok(t),
        (None, Reach::Wire(w)) if !wanted.is_empty() => chain_time(w),
        (None, Reach::Wire(_)) => Ok(0),
        (None, Reach::Unread { why, .. }) => Err(why.clone()),
    };
    let mut events: Vec<(String, Vec<view::Ev>)> = match reach.wire().filter(|_| eravon_chain::recall::current().is_none()).map(|w| view::events_of_many(w, &wanted)) {
        Some(Ok(evs)) => wanted.iter().map(|s| s.instance.clone()).zip(evs).collect(),
        _ => Vec::new(),
    };
    let mut ended = crate::ended::Record::new();
    let reading: Vec<(String, String)> = pairs
        .iter()
        .zip(&inputs)
        .filter(|((l, c), i)| reads_chain(l, c, i.0))
        .map(|((l, c), _)| (instance_of(l, c), case_id_of(l, c)))
        .filter(|(i, _)| !i.is_empty() && !crate::ended::serves(&kept, reach.chain_id(), i, events.iter().find(|(x, _)| x == i).map(|(_, e)| e.as_slice())))
        .collect();
    if let Some(w) = reach.wire() {
        view::ahead_cases(w, &reading);
    }
    let row_reads: Vec<(String, String, bool, u64, Option<Vec<view::Ev>>)> = pairs
        .iter()
        .zip(&inputs)
        .map(|((l, c), (local, _, _, _))| {
            let instance = instance_of(l, c);
            let opened = opened_of(l, c);
            let held = events.iter().position(|(i, _)| *i == instance).map(|at| events.swap_remove(at).1);
            (instance, case_id_of(l, c), reads_chain(l, c, *local), opened, held)
        })
        .collect();
    let mut reads: Vec<(Result<Option<CaseView>, Why>, crate::ended::Record)> = match reach {
        Reach::Wire(w) => {
            let ctx = std::sync::Arc::new((w.held(), kept));
            let read_row = move |(instance, case_id, read_chain, opened, held): (String, String, bool, u64, Option<Vec<view::Ev>>)| {
                let mut new = crate::ended::Record::new();
                let read = if read_chain { crate::ended::case_of(&ctx.0.wire(), &ctx.1, &mut new, &instance, &case_id, opened, held) } else { Ok(None) };
                (read, new)
            };
            if eravon_chain::recall::current().is_none() { eravon_chain::read::side_by_side(row_reads, read_row) } else { row_reads.into_iter().map(&read_row).collect() }
        }
        Reach::Unread { why, .. } => row_reads.into_iter().map(|(_, _, read_chain, _, _)| (if read_chain { Err(why.clone()) } else { Ok(None) }, crate::ended::Record::new())).collect(),
    };
    let mut rows = Vec::new();
    for (((l, c), (local, handed, note, seen)), (read, new)) in pairs.into_iter().zip(inputs).zip(reads.drain(..)) {
        ended.extend(new);
        let instance = instance_of(&l, &c);
        let case_id = case_id_of(&l, &c);
        let chain = read.as_ref().ok().cloned().flatten();
        let buyer = c.as_ref().map(|c| c.buyer.clone()).or_else(|| l.as_ref().and_then(|l| l.order.as_ref().map(|o| o.buyer_key.clone()))).unwrap_or_default();
        let (product, terms_amount) = l.as_ref().and_then(|l| l.order.as_ref()).map(|o| terms_facts(data, me, o)).unwrap_or_default();
        let amount = chain.as_ref().filter(|v| v.seats > 0).map(|v| v.amount.to_dec()).unwrap_or(terms_amount);
        let token = chain.as_ref().filter(|v| !v.token.is_empty()).map(|v| v.token.clone()).or_else(|| l.as_ref().and_then(|l| l.order.as_ref().map(|o| o.token.clone()))).unwrap_or_default();
        let status = match &read {
            Err(e) if e.0 == eravon_chain::fault::Fault::Unread(String::new()).name() && matches!(local, Some(State::Cancelled | State::Expired)) => status::judge_seen(local, None, handed, &note, seen.clone(), &clock),
            Err(e) => Err(e.clone()),
            Ok(_) => status::judge_seen(local, chain.as_ref(), handed, &note, seen.clone(), &clock),
        };
        let deadline = deadline_of(status.as_ref().ok(), chain.as_ref(), l.as_ref().and_then(|l| l.order.as_ref())).max(l.as_ref().filter(|_| matches!(status.as_ref().map(|s| s.word), Ok(w) if w.unopened())).map_or(0, |l| l.until));
        let listed = l.as_ref().and_then(|l| l.past.clone());
        let past = chain.as_ref().is_some_and(|v| v.past) || listed.is_some();
        let logic = chain.as_ref().map(|v| v.logic.clone()).or(listed).unwrap_or_else(|| reach.logic());
        let number = eravon_literals::constants::order_number(reach.chain_id(), &instance);
        let placed = c.as_ref().map(|c| stamp_of(c.block)).or_else(|| l.as_ref().map(|l| l.created)).unwrap_or(0);
        let party = match side {
            Side::Seller => buyer.to_ascii_lowercase(),
            Side::Buyer => l.as_ref().map(|l| l.party.clone()).filter(|x| !x.is_empty()).or_else(|| c.as_ref().map(|c| c.seller.to_ascii_lowercase())).unwrap_or_default(),
        };
        let label = eravon_addrbook::named(&labels, &party).map(|e| e.label.clone()).unwrap_or_default();
        let terms_hash = l
            .as_ref()
            .and_then(|l| l.order.as_ref())
            .and_then(|o| order::part(data, me, &o.id, &order::part_receipt()).ok())
            .and_then(|b| eravon_link::receipt::receipt(&b).ok())
            .map(|r| r.terms_hash)
            .unwrap_or_default();
        let product = product_named(&shelf, product, &terms_hash, chain.as_ref());
        rows.push(Row {
            chain_id: reach.on(),
            instance,
            case_id,
            record: l.as_ref().map(|l| l.record.clone()).unwrap_or_default(),
            number,
            buyer,
            party,
            label,
            product,
            amount,
            token,
            status,
            deadline,
            placed,
            block: c.as_ref().map(|c| c.block),
            chain,
            local,
            handed,
            note,
            seen,
            terms_hash,
            decimals: l.as_ref().and_then(|l| l.order.as_ref().and_then(eravon_watch::units::of).or(l.decimals)),
            past,
            logic,
            series: l.as_ref().and_then(|l| l.series.clone()),
            unread: None,
        });
    }
    crate::ended::add(ended);
    keep_scanned(data, me, side, &rows);
    if rows.iter().any(Row::trial) {
        note_trial(data);
    }
    rows.retain(|r| shown(r.trial(), eravon_literals::constants::past_switch()));
    rows.sort_by(|a, b| b.placed.cmp(&a.placed).then(b.case_id.cmp(&a.case_id)));
    let rows = group(rows);
    Ok(Table { rows, foreign: sweep.foreign, agreement: sweep.agreement.to_string(), unscanned })
}

#[cfg(feature = "net")]
fn local_inputs(l: Option<&Local>, side: Side, w: Option<&Wire<'_>>) -> (Option<State>, bool, String, status::Seen) {
    let local = l.and_then(|l| l.order.as_ref().map(|o| o.state).or(l.state)).or_else(|| (side == Side::Buyer && l.is_some()).then_some(State::Ready));
    let handed = match w {
        Some(w) => in_force(w, l),
        None => l.is_some_and(|l| l.handed_by.is_some()),
    };
    let note = l.and_then(|l| l.order.as_ref()).map(|o| o.note.clone()).unwrap_or_default();
    let seen = l.and_then(|l| l.order.as_ref()).filter(|_| side == Side::Seller).map(status::seen_of).unwrap_or_else(|| status::Seen { cleared: l.is_some_and(|l| l.state == Some(State::Revoked)), ..Default::default() });
    (local, handed, note, seen)
}

#[cfg(feature = "net")]
pub fn reread(data: &str, owner: &str, side: Side, w: &Wire<'_>, row: &mut Row) -> Result<(), Why> {
    reread_with(&locals(data, owner, side, row.chain_id)?, side, w, row, None, &chain_time(w))
}

#[cfg(feature = "net")]
pub fn reread_many(data: &str, side: Side, w: &Wire<'_>, rows: &mut [(String, &mut Row)]) -> Vec<Result<(), Why>> {
    let wanted: Vec<view::Sought> = rows.iter().map(|(_, r)| view::Sought::of(&r.instance, r.block)).collect();
    let mut events: Vec<Option<Vec<view::Ev>>> = match (rows.len() > 1 && eravon_chain::recall::current().is_none()).then(|| view::events_of_many(w, &wanted)) {
        Some(Ok(evs)) => evs.into_iter().map(Some).collect(),
        _ => vec![None; rows.len()],
    };
    view::ahead_cases(w, &rows.iter().map(|(_, r)| (r.instance.clone(), r.case_id.clone())).collect::<Vec<_>>());
    let clock = if rows.is_empty() { Ok(0) } else { chain_time(w) };
    let mut read: std::collections::BTreeMap<(String, u64), Result<Vec<Local>, Why>> = std::collections::BTreeMap::new();
    rows.iter_mut()
        .zip(events.iter_mut())
        .map(|((owner, row), evs)| {
            let mine = read.entry((owner.to_ascii_lowercase(), row.chain_id)).or_insert_with(|| locals(data, owner, side, row.chain_id));
            reread_with(mine.as_ref().map_err(Clone::clone)?, side, w, row, evs.take(), &clock)
        })
        .collect()
}

#[cfg(feature = "net")]
fn reread_with(locals: &[Local], side: Side, w: &Wire<'_>, row: &mut Row, events: Option<Vec<view::Ev>>, clock: &Result<u64, Why>) -> Result<(), Why> {
    let l = locals.iter().find(|l| l.instance.eq_ignore_ascii_case(&row.instance));
    let chain = view::case_if_deployed_with(w, &row.instance, &row.case_id, row.block.unwrap_or(0), events)?;
    (row.local, row.handed, row.note, row.seen) = local_inputs(l, side, Some(w));
    if let Some(v) = chain.as_ref() {
        row.past |= v.past;
        row.logic = v.logic.clone();
    }
    row.chain = chain;
    row.status = status::judge_seen(row.local, row.chain.as_ref(), row.handed, &row.note, row.seen.clone(), clock);
    Ok(())
}

impl Row {
    pub fn unrecorded(&self) -> bool {
        self.record.is_empty()
    }
}

pub const KEPT_STATE: &str = "state";

pub fn ended_of(word: &str) -> Option<State> {
    [State::Expired, State::Cancelled, State::Revoked].into_iter().find(|s| s.word() == word)
}

pub fn open_until(p: &eravon_link::pack::Pack) -> u64 {
    p.listing.order.expiry.min(p.receipt.open_by)
}

#[cfg(feature = "net")]
pub fn keep_ended(data: &str, writer: &str, owner: &str, record: &str, state: State, now: u64) -> Result<(), eravon_store::fault::Fault> {
    let st = eravon_vault::store::open_write(data, writer, now)?;
    let old = match st.get(owner, Box_::Packs, record) {
        Ok(x) => x.fields,
        Err(eravon_store::fault::Fault::Missing(_)) => Vec::new(),
        Err(e) => return Err(e),
    };
    let mut fields: Vec<(String, String)> = old.into_iter().filter(|(k, _)| k != KEPT_STATE).collect();
    fields.push((KEPT_STATE.into(), state.word().into()));
    st.put(owner, Kind::OrderFile, record, &fields, &[], now).map(|_| ())
}

#[cfg(feature = "net")]
pub const PART_GOODS_TEXT: &str = eravon_goods::goods::PART_GOODS_TEXT;

#[cfg(feature = "net")]
fn product_named(shelf: &dyn Fn(&[&str]) -> Option<String>, product: String, terms_hash: &str, chain: Option<&CaseView>) -> String {
    if !product.is_empty() {
        return product;
    }
    let opened = chain.and_then(|v| v.events.iter().find(|e| e.name == "Opened")).map(|e| e.args.clone()).unwrap_or_default();
    let hashes: Vec<&str> = std::iter::once(terms_hash).chain(opened.iter().map(String::as_str)).collect();
    shelf(&hashes).unwrap_or_default()
}

#[cfg(feature = "net")]
fn terms_facts(data: &str, me: &str, o: &Order) -> (String, String) {
    let Ok(b) = order::part(data, me, &o.id, &order::part_terms()) else { return Default::default() };
    let Ok(t) = eravon_terms::doc::terms(&b) else { return Default::default() };
    let held = order::part(data, me, &o.id, PART_GOODS_TEXT).ok().and_then(|x| String::from_utf8(x).ok());
    let name = match eravon_goods::terms::goods_of(&t.block, held.as_deref()) {
        Some(text) => eravon_goods::terms::name_of(&text),
        None => t.block.get("goodsHash").and_then(eravon_galeed::Value::as_str).map(|h| format!("私密货物 {}…", &h[..h.len().min(10)])).unwrap_or_default(),
    };
    (name, t.amount.to_dec())
}

fn deadline_of(s: Option<&Status>, v: Option<&CaseView>, o: Option<&Order>) -> u64 {
    use crate::status::Word;
    match (s.map(|s| s.word), v) {
        (Some(Word::AwaitRedraw), Some(v)) => v.redraw_deadline,
        (Some(Word::AwaitAccept | Word::AwaitDelivery | Word::AwaitConfirm | Word::ConfirmHanded | Word::Disputed | Word::AcceptOverdue | Word::DeliveryOverdue | Word::ConfirmPassed | Word::JudgeOverdue), Some(v)) => v.window_end,
        (Some(w), _) if w.unopened() => o.map(|o| if o.open_by == 0 { o.expiry } else { o.expiry.min(o.open_by) }).unwrap_or(0),
        _ => 0,
    }
}

pub fn opened(r: &Row) -> bool {
    status::opened(r.chain.as_ref())
}

pub fn done(r: &Row) -> bool {
    r.status.as_ref().is_ok_and(Status::done)
}

pub fn done_in(rows: &[Row], r: &Row) -> bool {
    match &r.series {
        Some(s) => rows.iter().filter(|x| x.series.as_ref().is_some_and(|y| y.id == s.id)).all(done),
        None => done(r),
    }
}

pub fn counts(rows: &[Row]) -> (usize, usize) {
    let done = rows.iter().filter(|r| done_in(rows, r)).count();
    (rows.len() - done, done)
}

pub fn group(rows: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::with_capacity(rows.len());
    let mut taken = vec![false; rows.len()];
    for i in 0..rows.len() {
        if taken[i] {
            continue;
        }
        match rows[i].series.as_ref().map(|s| s.id.clone()) {
            None => {
                taken[i] = true;
                out.push(rows[i].clone());
            }
            Some(id) => {
                let mut mates: Vec<usize> = (i..rows.len()).filter(|j| !taken[*j] && rows[*j].series.as_ref().is_some_and(|s| s.id == id)).collect();
                mates.sort_by_key(|j| rows[*j].series.as_ref().map(|s| s.stage).unwrap_or(0));
                for j in mates {
                    taken[j] = true;
                    out.push(rows[j].clone());
                }
            }
        }
    }
    out
}

pub fn search<'a>(rows: &'a [Row], q: &str, from: &str, to: &str) -> Result<Vec<&'a Row>, Why> {
    let (from, to) = (crate::day::bound(from)?, crate::day::bound(to)?);
    let q = q.trim().to_lowercase();
    Ok(rows
        .iter()
        .filter(|r| {
            q.is_empty()
                || keyword_fields(r).iter().any(|x| x.to_lowercase().contains(&q))
        })
        .filter(|r| in_range(r.placed, from.as_deref(), to.as_deref()))
        .collect())
}

fn keyword_fields(r: &Row) -> [&String; 5] {
    [&r.number, &r.party, &r.label, &r.product, &r.instance]
}


fn in_range(placed: u64, from: Option<&str>, to: Option<&str>) -> bool {
    crate::when::within(placed, from, to)
}


pub fn find<'a>(t: &'a Table, instance: &str) -> Result<&'a Row, Why> {
    t.rows.iter().find(|r| r.instance.eq_ignore_ascii_case(instance)).ok_or_else(|| why("E_ORDERS_NONE", format!("表上没有 {instance}")))
}

pub fn token_word(rows: &[TokenRow], chain: u64, addr: &str) -> String {
    tokens::name(rows, chain, addr, &tokens::ZH)
}

pub fn short(addr: &str) -> String {
    tokens::short(addr)
}

pub fn taken(r: &Row) -> bool {
    !done(r) && r.chain.as_ref().is_some_and(|v| v.accepted != 0)
}

pub fn open(r: &Row) -> bool {
    !done(r)
}

pub fn name(r: &Row) -> String {
    r.number.clone()
}

pub fn amount_in(rows: &[TokenRow], chain: u64, w: &tokens::Words, amount: &str, decimals: Option<u64>, token: &str, form: tokens::Form) -> String {
    tokens::amount(amount, tokens::decimals_of(rows, chain, token, decimals), &tokens::name(rows, chain, token, w), form, w)
}


pub fn amount_pair_in(rows: &[TokenRow], chain: u64, w: &tokens::Words, amount: &str, decimals: Option<u64>, token: &str) -> (String, String) {
    tokens::pair(amount, decimals_known(rows, chain, token, decimals), Some(&tokens::name(rows, chain, token, w)), w)
}

fn decimals_known(rows: &[TokenRow], chain: u64, token: &str, decimals: Option<u64>) -> Option<u8> {
    tokens::decimals_of(rows, chain, token, decimals)
}


pub fn amount_word(rows: &[TokenRow], chain: u64, amount: &str, decimals: Option<u64>, token: &str, form: tokens::Form) -> String {
    amount_in(rows, chain, &tokens::ZH, amount, decimals, token, form)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_on(chain: u64, instance: &str) -> Local {
        Local { chain, instance: instance.into(), case_id: String::new(), record: format!("r-{chain}"), created: 1, order: None, state: None, decimals: None, until: 0, handed_by: None, past: None, series: None, party: String::new() }
    }

    #[test]
    fn the_same_instance_on_two_chains_is_two_rows_and_on_one_chain_one() {
        let at = "0x00000000000000000000000000000000000000c1";
        let case = a3::Case { case_id: "0x01".into(), instance: at.to_ascii_uppercase().replacen("0X", "0x", 1), seller: String::new(), buyer: String::new(), block: 7, tx: String::new() };
        let rows = union(vec![local_on(1, at), local_on(10, at)], std::slice::from_ref(&case), 1);
        assert_eq!(rows.len(), 2, "one instance address on two chains: two orders");
        assert!(rows.iter().any(|(l, c)| l.as_ref().is_some_and(|l| l.chain == 1) && c.is_some()), "the chain-1 record meets the chain-1 case");
        assert!(rows.iter().any(|(l, c)| l.as_ref().is_some_and(|l| l.chain == 10) && c.is_none()), "the chain-10 record does not take the chain-1 case");
        let one = union(vec![local_on(1, at)], std::slice::from_ref(&case), 1);
        assert_eq!(one.len(), 1, "a record and a case on one chain are one row");
        let other = union(vec![local_on(10, at)], std::slice::from_ref(&case), 1);
        assert_eq!(other.len(), 2, "a record on another chain and the case read here stay apart");
    }

    #[test]
    fn an_end_this_seat_made_before_a_case_opens_is_kept_by_its_word_and_read_back() {
        for s in [State::Cancelled, State::Expired, State::Revoked] {
            assert_eq!(ended_of(s.word()), Some(s));
        }
        assert_eq!(ended_of(State::Ready.word()), None, "only the ends are kept");
        let (mut r, done) = (row("A", "0xa", 1), row("B", "0xb", 1));
        assert!(done.unrecorded(), "no local record");
        r.record = "rec-a".into();
        assert!(!r.unrecorded());
        assert_eq!(status::judge(Some(State::Cancelled), None).map(|s| s.word), Ok(status::Word::Cancelled), "the chain not read yet: the kept end says it");
    }

    #[test]
    fn what_is_in_flight_is_the_deposit_each_case_holds_back_for_this_fund_by_token() {
        let n = |x: u64| eravon_terms::u256::U256::from_u64(x);
        let fund = format!("0x{}", "f0".repeat(20));
        let view = |deposit: u64, token: &str, to: &str| eravon_dispute::view::CaseView {
            phase: 3,
            seats: 1,
            premium: n(0),
            deposit: n(deposit),
            lf_held: n(0),
            pending_redraw: false,
            redraw_deadline: 0,
            judge: String::new(),
            accepted: 0,
            window_end: 0,
            seat_state: None,
            amount: n(1000),
            token: token.into(),
            buyer_payout: String::new(),
            seller_fund: to.into(),
            seller_payout: String::new(),
            lf: n(0),
            events: Vec::new(),
            past: false,
            logic: String::new(),
        };
        let with = |v: eravon_dispute::view::CaseView| Row { chain: Some(v), ..row("A", "0xa", 1) };
        let former = format!("0x{}", "f1".repeat(20));
        let rows = vec![
            with(view(150, "0xAA", &fund.to_ascii_uppercase().replacen("0X", "0x", 1))),
            with(view(50, "0xaa", &fund)),
            with(view(0, "0xaa", &fund)),
            with(view(70, "0xbb", &fund)),
            with(view(900, "0xaa", &former)),
            row("B", "0xb", 1),
        ];
        assert_eq!(in_flight(&rows, &fund), vec![("0xaa".to_string(), n(200)), ("0xbb".to_string(), n(70))], "by token; a case that gave its deposit back counts nothing; a deposit going back to a former key's fund is not this fund's");
        assert!(in_flight(&[], &fund).is_empty());
    }

    #[test]
    fn a_case_found_on_chain_and_not_on_disk_is_a_case_messages_can_open() {
        let mut r = row("A", "0x07", 5);
        r.instance = "0x00000000000000000000000000000000000000C9".into();
        r.block = Some(3);
        let unscanned = Row { instance: "0x00000000000000000000000000000000000000ca".into(), ..row("B", "0x08", 6) };
        keep_scanned("/data/one", "0xAB", Side::Buyer, &[r, unscanned]);
        let mine = scanned_for("/data/one", &["0xab".to_string()], Side::Buyer);
        assert_eq!(mine.len(), 1, "victim: a buyer who restored the key on a phone and cannot open the messages of an order the order list shows");
        assert_eq!((mine[0].instance.as_str(), mine[0].case_id.as_str()), ("0x00000000000000000000000000000000000000c9", "0x07"));
        assert!(scanned_for("/data/two", &["0xab".to_string()], Side::Buyer).is_empty(), "another home does not see it");
        assert!(scanned_for("/data/one", &["0xab".to_string()], Side::Seller).is_empty(), "the other seat does not see it");
    }

    #[test]
    fn a_past_case_is_listed_only_with_the_switch_on() {
        assert!(!shown(true, false));
        assert!(shown(true, true));
        assert!(shown(false, false) && shown(false, true));
    }

    fn row(number: &str, case_id: &str, placed: u64) -> Row {
        Row {
            chain_id: 1,
            instance: String::new(),
            case_id: case_id.into(),
            record: String::new(),
            number: number.into(),
            buyer: format!("0x{}", "be".repeat(20)),
            party: format!("0x{}", "be".repeat(20)),
            label: String::new(),
            product: "瓷碗".into(),
            amount: String::new(),
            token: String::new(),
            status: Err(why("E_ORDERS_NONE", "-")),
            deadline: 0,
            placed,
            block: None,
            chain: None,
            local: None,
            handed: false,
            note: String::new(),
            seen: Default::default(),
            terms_hash: String::new(),
            decimals: None,
            past: false,
            logic: String::new(),
            series: None,
            unread: None,
        }
    }

    #[test]
    fn a_row_whose_new_reading_brought_no_answer_keeps_what_was_last_read() {
        let status = |word| status::Status { word, ..status::judge_seen(Some(State::Cancelled), None, false, "", Default::default(), &Ok(0)).expect("a status") };
        let on = |s: Result<Status, Why>| Row { instance: "0xaB".into(), deadline: if s.is_ok() { 9 } else { 0 }, status: s, ..row("A", "0xa", 1) };
        let old = [on(Ok(status(status::Word::Refunded)))];
        let mut fresh = vec![Row { instance: "0xAb".into(), ..on(Err(why("E_CHAIN_UNREAD", "x"))) }];
        keep_read(&old, &mut fresh);
        assert_eq!((fresh[0].status.as_ref().map(|s| s.word), fresh[0].deadline), (Ok(status::Word::Refunded), 9), "victim: a buyer whose finished order jumps back to the open tab as unknown each time one node is slow");
        assert_eq!(fresh[0].unread.as_ref().map(|e| e.0.as_str()), Some("E_CHAIN_UNREAD"), "and it is said that nothing newer was read");
        assert_eq!(fresh[0].shape(), old[0].shape().replace("0xaB", "0xAb"), "the open page is not turned over for it");
        for said in [Err(why("E_CHAIN_EXECUTION", "x")), Err(why("E_WATCH_NO_ENDPOINT", "x")), Ok(status(status::Word::Cancelled))] {
            let mut fresh = vec![on(said.clone())];
            keep_read(&old, &mut fresh);
            assert_eq!(fresh[0].status.as_ref().map(|s| s.word), said.as_ref().map(|s| s.word), "a real answer stands");
        }
        let mut other = vec![Row { chain_id: 10, ..on(Err(why("E_CHAIN_UNREAD", "x"))) }];
        keep_read(&old, &mut other);
        assert!(other[0].status.is_err(), "another chain's row is another order");
    }

    #[test]
    fn a_series_is_one_sale_in_the_table() {
        let s = |stage: u64| Some(eravon_terms::doc::Series { id: format!("0x{}", "5e".repeat(32)), stage, stages: 3 });
        let mut a = row("A", "0xa", 50);
        let mut s1 = row("S1", "0x1", 10);
        let mut s3 = row("S3", "0x3", 40);
        let mut s2 = row("S2", "0x2", 20);
        s1.series = s(1);
        s2.series = s(2);
        s3.series = s(3);
        let b = row("B", "0xb", 30);
        let got: Vec<String> = group(vec![a.clone(), s3.clone(), b.clone(), s2.clone(), s1.clone()]).into_iter().map(|r| r.number).collect();
        assert_eq!(got, ["A", "S1", "S2", "S3", "B"]);
        let fin = |mut r: Row| {
            r.status = Ok(crate::status::Status::of(crate::status::Word::Completed));
            r
        };
        a = fin(a);
        let rows = vec![a.clone(), fin(s1.clone()), s2.clone(), s3.clone()];
        assert!(done_in(&rows, &rows[0]));
        assert!(!done_in(&rows, &rows[1]), "前段已结、后段在途:整个系列仍在进行中");
        let listed = |rows: &[Row], done: bool| rows.iter().filter(|r| done_in(rows, r) == done).count();
        assert_eq!(counts(&rows), (listed(&rows, false), listed(&rows, true)), "victim: a seller whose tab says one number and whose list holds another");
        let all = vec![fin(s1), fin(s2), fin(s3)];
        assert!(done_in(&all, &all[0]));
    }

    #[test]
    fn search_fields_and_timeless_rows() {
        let day = 1_780_000_000;
        let rows = [row("R-0526-002", &format!("0x{}001{}", "a".repeat(30), "c".repeat(31)), day), row("R-0526-001", &format!("0x{}", "d".repeat(64)), 0)];
        let hits = |q: &str, from: &str, to: &str| search(&rows, q, from, to).map(|v| v.iter().map(|r| r.number.clone()).collect::<Vec<_>>());
        assert_eq!(hits("001", "", ""), Ok(vec!["R-0526-001".to_string()]), "案号里的 001 不留下另一单");
        assert_eq!(hits("瓷碗", "", ""), Ok(vec!["R-0526-002".to_string(), "R-0526-001".to_string()]));
        assert_eq!(hits("BEBE", "", ""), Ok(vec!["R-0526-002".to_string(), "R-0526-001".to_string()]));
        assert_eq!(hits("", "", "2026-12-31"), Ok(vec!["R-0526-002".to_string()]), "只设止日:无时刻行不列");
        assert_eq!(hits("", "2026-01-01", ""), Ok(vec!["R-0526-002".to_string()]), "只设起日:无时刻行不列");
        assert_eq!(hits("", "", "").map(|v| v.len()), Ok(2), "两头都没设:无时刻行照列");
        let mut at = rows.clone();
        at[0].instance = "0x9c0d1e2f3a4b5c6d7e8f90a1b2c3d4e5f6a77a4b".into();
        let found = |q: &str| search(&at, q, "", "").map(|v| v.iter().map(|r| r.number.clone()).collect::<Vec<_>>());
        assert_eq!(found("0x9c0d1e2f3a4b5c6d7e8f90a1b2c3d4e5f6a77a4b"), Ok(vec!["R-0526-002".to_string()]), "the whole order address finds its order");
        assert_eq!(found("F6A77A4B"), Ok(vec!["R-0526-002".to_string()]), "a slice of the order address finds it, whatever the case");
    }

    #[test]
    fn amount_words() {
        let rows = tokens::factory();
        let usdc = tokens::on_chain(&rows, 1).into_iter().find(|r| r.label == "USDC").map(|r| r.address).expect("钉住那一行的结算币表里有 USDC");
        let full = tokens::Form::Full;
        assert_eq!(amount_word(&rows, 1, "12500000", None, &usdc, full), "12.5 USDC", "登载了的取登载表的位数");
        assert_eq!(amount_word(&rows, 1, "5", Some(6), &usdc, full), "0.000005 USDC");
        assert_eq!(amount_word(&rows, 1, "1234000000", Some(6), &usdc, full), "1,234 USDC");
        let other = format!("0x{}", "4e".repeat(20));
        assert_eq!(amount_word(&rows, 1, "7", Some(0), &other, full), "7 未登载 0x4e4e…4e4e");
        assert_eq!(amount_word(&rows, 1, "7", None, &other, full), "7 最小单位 · 未登载 0x4e4e…4e4e");
        assert_eq!(amount_pair_in(&rows, 1, &tokens::ZH, "123456789", Some(8), &other), ("1.234567… 未登载 0x4e4e…4e4e".to_string(), "1.23456789 未登载 0x4e4e…4e4e".to_string()));
    }
}
