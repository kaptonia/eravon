use eravon_galeed::Value;
use eravon_goods::bundle::{self, Bundle, Refused};
use eravon_goods::draft::Draft;
use eravon_goods::goods::{self as g1, origin, relist, Act, Ctx, Done, Row};

use super::bundle::{No, Signed};
use super::relist::{Chains, Gas, Through};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fate {
    #[default]
    New,
    Update,
    Same,
}

impl Fate {
    pub fn word(self) -> &'static str {
        match self {
            Fate::New => "new",
            Fate::Update => "update",
            Fate::Same => "same",
        }
    }
}

pub const REMOVE: &str = "remove";
pub const EXPIRY: &str = "expiry";
pub const LISTED: &str = "listed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub draft: usize,
    pub fate: Fate,
    pub changed: Vec<&'static str>,
    pub own: Vec<String>,
    pub over_edit: bool,
    pub taken: u64,
    pub ends: Option<u64>,
    pub off: bool,
    pub relist: bool,
    pub was: Draft,
    pub now: Draft,
    lead: String,
    from: u64,
    every: bool,
    rows: Vec<Row>,
    cands_on: Vec<(u64, Vec<String>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gone {
    pub lead: String,
    pub name: String,
    pub pieces: Vec<(u64, String)>,
    pub keep: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    pub named: bool,
    pub items: Vec<Item>,
    pub gone: Vec<Gone>,
}

impl Board {
    pub fn held(&self, draft: usize) -> Option<&Item> {
        self.items.iter().find(|x| x.draft == draft)
    }

    pub fn fate(&self, draft: usize) -> Fate {
        self.held(draft).map_or(Fate::New, |x| x.fate)
    }

    pub fn relist(&mut self, ids: &[String]) -> Result<(), String> {
        for id in ids {
            match self.items.iter_mut().find(|x| x.off && x.is(id)) {
                Some(x) => x.reopen(true),
                None => return Err(id.clone()),
            }
        }
        Ok(())
    }

    pub fn keep(&mut self, ids: &[String]) -> Result<(), String> {
        for id in ids {
            match self.gone.iter_mut().find(|g| g.lead == *id || g.pieces.iter().any(|(_, x)| x == id)) {
                Some(g) => g.keep = true,
                None => return Err(id.clone()),
            }
        }
        Ok(())
    }
}

impl Item {
    pub fn is(&self, id: &str) -> bool {
        self.lead == id || self.rows.iter().any(|r| r.id == id)
    }

    fn reopen(&mut self, on: bool) {
        self.relist = on;
        self.fate = if on { Fate::Update } else { Fate::Same };
        self.changed = if on { vec![LISTED] } else { Vec::new() };
    }
}

struct Held {
    lead: String,
    rows: Vec<Row>,
    origin: origin::Origin,
    swapping: bool,
    dropped: bool,
}

impl Held {
    fn live(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|r| !r.revoked)
    }

    fn published(&self) -> bool {
        self.rows.iter().any(|r| !r.draft)
    }
}

fn goods(e: g1::Fault) -> No {
    let (n, d) = e.said();
    No::Goods(n, d)
}

fn same_site(a: &str, b: &str) -> bool {
    a == b
}


fn same_key(a: &str, b: &str) -> bool {
    a == b
}


fn old_goes(v: &relist::Version, current: u64) -> bool {
    v.version < current && v.posted.is_some()
}


fn goes_down(r: &eravon_store::record::Record, fingerprint: &str) -> bool {
    origin::dropping(r) == Some(fingerprint)
}


fn renews(expiry: u64, now: u64) -> bool {
    eravon_goods::resign::ends_soon(expiry, now)
}


fn offers() -> bool {
    true
}


fn held_from(data: &str, me: &str, site: &str) -> Result<Vec<Held>, No> {
    let rows = g1::list(data, me, "").map_err(goods)?;
    let recs = g1::records(data, me).map_err(goods)?;
    let rec = |id: &str| recs.iter().map(|(_, r)| r).find(|r| r.id == id);
    let mut out: Vec<Held> = Vec::new();
    for r in &rows {
        if out.iter().any(|h| h.rows.iter().any(|x| x.id == r.id)) {
            continue;
        }
        let Some(origin) = rec(&r.id).and_then(origin::Origin::of).filter(|o| same_site(&o.site, site) && !o.key.is_empty()) else { continue };
        let pieces = g1::pieces_in(&rows, &r.id).map_err(goods)?;
        let any = |f: &dyn Fn(&eravon_store::record::Record) -> bool| pieces.iter().filter_map(|p| rec(&p.id)).any(f);
        let lead = pieces.iter().find(|p| !p.revoked && !p.draft).or_else(|| pieces.iter().find(|p| !p.revoked)).unwrap_or(r).id.clone();
        out.push(Held { lead, origin, swapping: any(&|r| origin::swapping(r) && !origin::reopening(r)), dropped: any(&origin::was_dropped), rows: pieces });
    }
    Ok(out)
}

fn dec(s: &str) -> String {
    let s = s.trim();
    let (i, f) = s.split_once('.').unwrap_or((s, ""));
    let (i, f) = (i.trim_start_matches('0'), f.trim_end_matches('0'));
    let i = if i.is_empty() { "0" } else { i };
    if f.is_empty() { i.to_string() } else { format!("{i}.{f}") }
}

pub fn secs(d: &str, h: &str, m: &str) -> u64 {
    let n = |s: &str| s.trim().parse::<u64>().unwrap_or(0);
    n(d).saturating_mul(86_400).saturating_add(n(h).saturating_mul(3_600)).saturating_add(n(m).saturating_mul(60))
}

fn tails(c: &[String]) -> Vec<String> {
    let mut v: Vec<String> = c.iter().map(|x| super::relist::tail(x)).collect();
    v.sort();
    v.dedup();
    v
}

pub fn changed(was: &Draft, now: &Draft, home: &eravon_payways::ways::Ways) -> Vec<&'static str> {
    let (a, b) = (eravon_goods::opening::of(Some(was), home), eravon_goods::opening::of(Some(now), home));
    let (ra, rb) = (was.refs(), now.refs());
    let ladder = |d: &Draft| d.ladder.iter().map(|t| (t.name.clone(), dec(&t.pct))).collect::<Vec<_>>();
    [
        ("buyerMayOpen", a.buyer_may_open != b.buyer_may_open),
        ("candidates", tails(&was.cands) != tails(&now.cands)),
        ("deliveryNote", was.delivery_note != now.delivery_note),
        ("deliveryPrivate", was.delivery_private != now.delivery_private),
        ("description", ra.body != rb.body || ra.refs.page != rb.refs.page),
        ("goodsPrivate", was.goods_private != now.goods_private),
        ("images", ra.refs.images != rb.refs.images),
        ("ladder", ladder(was) != ladder(now)),
        ("limitOrders", was.limit_orders != now.limit_orders),
        ("maxCount", was.max_count != now.max_count),
        ("maxOrders", now.limit_orders && was.limit_orders && was.cap() != now.cap()),
        ("name", was.name != now.name),
        ("openWindow", a.open_window != b.open_window),
        ("price", dec(&was.price) != dec(&now.price)),
        ("t1", secs(&was.t1, &was.t1h, &was.t1m) != secs(&now.t1, &now.t1h, &now.t1m)),
        ("t2", secs(&was.t2, &was.t2h, &was.t2m) != secs(&now.t2, &now.t2h, &now.t2m)),
        ("token", !was.token.eq_ignore_ascii_case(&now.token)),
    ]
    .into_iter()
    .filter_map(|(k, moved)| moved.then_some(k))
    .collect()
}

fn own_of(live: &[String], h: &Held, pack: &[String]) -> Vec<String> {
    live.iter().filter(|c| !tails(pack).contains(&super::relist::tail(c)) && !h.origin.cands.contains(&super::relist::tail(c))).cloned().collect()
}

fn merged(data: &str, me: &str, b: &Bundle, i: usize, h: &Held, from: u64, live: &Draft) -> Result<(Draft, Vec<String>, u64), No> {
    let raw = &b.drafts[i];
    let has = |k: &str| raw.get(k).is_some();
    let pack: Vec<String> = b.candidates.iter().map(|c| c.address.clone()).collect();
    let mut d = bundle::draft_of(b, i, from, &pack).map_err(No::Bundle)?;
    let series = !d.series_id.trim().is_empty();
    if series != !live.series_id.trim().is_empty() || series && (d.stages.trim() != live.stages.trim() || d.stage.trim() != live.stage.trim()) {
        return Err(No::Bundle(Refused { name: bundle::E_BUNDLE_DRAFT, args: vec![(i + 1).to_string(), "stages".into()], detail: format!("drafts[{i}] is installment {} of {} here and {} of {} in the bundle", live.stage, live.stages, d.stage, d.stages) }));
    }
    d.series_id = live.series_id.clone();
    d.auto_open = live.auto_open;
    d.auto_relist = live.auto_relist;
    if !has("buyerMayOpen") {
        d.buyer_may_open = live.buyer_may_open;
    }
    if !has("openWindow") {
        d.open_window = live.open_window;
    }
    if !has("maxCount") {
        d.max_count = live.max_count;
    }
    if !has("goodsPrivate") {
        d.goods_private = live.goods_private;
    }
    if !has("deliveryPrivate") {
        d.delivery_private = live.delivery_private;
    }
    if !has("limitOrders") {
        d.limit_orders = live.limit_orders;
    }
    let taken = eravon_watch::limit::taken(data, me, &h.lead);
    let again = !h.origin.draft.is_empty() && h.origin.draft == b.draft_digest(i);
    let mine = if h.swapping { g1::load_edit(data, me, &h.lead).map_err(goods)? } else { live.clone() };
    let told = raw.get(eravon_goods::draft::MAX_ORDERS).and_then(Value::as_int).or((!live.limit_orders).then_some(eravon_goods::draft::MAX_ORDERS_DEFAULT));
    d.max_orders = match told.filter(|_| d.limit_orders && !(mine.limit_orders && again)) {
        Some(n) => Some(taken.saturating_add(n).min(eravon_goods::draft::MAX_ORDERS_TOP)),
        None => mine.max_orders,
    };
    d.token = g1::pick_token(data, from, &b.token).unwrap_or_else(|_| live.token.clone());
    let own = if series { Vec::new() } else { own_of(&live.cands, h, &pack) };
    d.cands.extend(own.iter().cloned());
    Ok((d, own, taken))
}

fn end_of(data: &str, me: &str, rows: &[Row]) -> Result<Option<u64>, No> {
    let mut out: Option<u64> = None;
    for r in rows.iter().filter(|r| !r.draft && !r.revoked) {
        let e = origin::ends(data, me, &r.id).map_err(goods)?;
        out = out.into_iter().chain(e).min();
    }
    Ok(out)
}

fn item(data: &str, me: &str, b: &Bundle, i: usize, h: &Held, on: &[u64], at: u64) -> Result<Item, No> {
    let lead = h.rows.iter().find(|r| r.id == h.lead).expect("the lead is one of the pieces");
    let (from, published) = (lead.chain, h.published());
    let was = g1::load(data, me, &h.lead).map_err(goods)?;
    let (now, own, taken) = merged(data, me, b, i, h, from, &was)?;
    let home = eravon_goods::opening::home(data, me).unwrap_or_else(|_| eravon_goods::opening::factory());
    let mut moved = changed(&was, &now, &home);
    let pack = &now.cands[..now.cands.len() - own.len()];
    let mut cands_on = Vec::new();
    for r in h.live().filter(|r| r.chain != from) {
        let live = g1::load(data, me, &r.id).map_err(goods)?.cands;
        let mut next = pack.to_vec();
        if now.series_id.is_empty() {
            next.extend(own_of(&live, h, pack));
        }
        if tails(&live) != tails(&next) && !moved.contains(&"candidates") {
            moved.push("candidates");
        }
        cands_on.push((r.chain, next));
    }
    if on.iter().any(|c| !h.rows.iter().any(|r| r.chain == *c)) {
        moved.push("chains");
    }
    let ends = end_of(data, me, &h.rows)?;
    if ends.is_some_and(|e| renews(e, at)) {
        moved.push(EXPIRY);
    }
    let full = eravon_watch::limit::publishable(data, me, Some(&h.lead), &now).is_err();
    let selling = h.rows.iter().any(|r| !r.draft && !r.revoked);
    let fate = if !published {
        Fate::New
    } else if full {
        Fate::Same
    } else if !selling && h.dropped {
        Fate::New
    } else if h.swapping || !moved.is_empty() {
        Fate::Update
    } else {
        Fate::Same
    };
    let over_edit = fate != Fate::Same && published && !h.swapping && lead.editing && g1::load_edit(data, me, &h.lead).is_ok_and(|e| e != was && e != now);
    if fate != Fate::Update {
        moved.clear();
    }
    moved.sort_unstable();
    let off = fate == Fate::Same && offers() && !full && !selling && !h.rows.iter().any(|r| r.editing);
    Ok(Item { draft: i, fate, changed: moved, own, over_edit, taken, ends, off, relist: false, was, now, lead: h.lead.clone(), from, every: lead.every, rows: h.rows.clone(), cands_on })
}

pub fn judge(data: &str, me: &str, b: &Bundle, on: &[u64], now: u64) -> Result<Board, No> {
    let Some(site) = b.host() else { return Ok(Board::default()) };
    let held = held_from(data, me, &site)?;
    let mut items = Vec::new();
    for i in 0..b.drafts.len() {
        if let Some(h) = b.key(i).and_then(|k| held.iter().find(|h| same_key(&h.origin.key, k))) {
            items.push(item(data, me, b, i, h, on, now)?);
        }
    }
    if b.series() && !items.is_empty() && items.len() != b.drafts.len() {
        let i = (0..b.drafts.len()).find(|i| !items.iter().any(|x: &Item| x.draft == *i)).unwrap_or(0);
        return Err(No::Bundle(Refused { name: bundle::E_BUNDLE_DRAFT, args: vec![(i + 1).to_string(), "stages".into()], detail: format!("drafts[{i}] is an installment this series does not have here") }));
    }
    let groups: Vec<&str> = if b.whole { (0..b.drafts.len()).filter_map(|i| b.group(i)).collect() } else { Vec::new() };
    let gone = held
        .iter()
        .filter(|h| groups.contains(&h.origin.group.as_str()) && !(0..b.drafts.len()).any(|i| b.key(i) == Some(h.origin.key.as_str())))
        .filter_map(|h| {
            let pieces: Vec<(u64, String)> = h.live().filter(|r| !r.draft).map(|r| (r.chain, r.id.clone())).collect();
            let name = h.rows.iter().find(|r| r.id == h.lead).map(|r| r.name.clone()).unwrap_or_default();
            (!pieces.is_empty()).then(|| Gone { lead: h.lead.clone(), name, pieces, keep: false })
        })
        .collect();
    Ok(Board { named: true, items, gone })
}

pub fn on_disk(data: &str, me: &str, fingerprint: &str, at: u64) -> Result<Board, No> {
    if !from_site(data, me, fingerprint) {
        return Ok(Board::default());
    }
    let rows = g1::list(data, me, "").map_err(goods)?;
    let recs = g1::records(data, me).map_err(goods)?;
    let rec = |id: &str| recs.iter().map(|(_, r)| r).find(|r| r.id == id);
    let home = eravon_goods::opening::home(data, me).unwrap_or_else(|_| eravon_goods::opening::factory());
    let mut board = Board { named: true, ..Board::default() };
    for (draft, lead) in super::bundle::groups(data, me, fingerprint) {
        let pieces = g1::pieces_in(&rows, &lead).map_err(goods)?;
        let row = pieces.iter().find(|r| r.id == lead).cloned().unwrap_or_default();
        let swapping = pieces.iter().any(|r| rec(&r.id).is_some_and(origin::swapping));
        let fate = if pieces.iter().all(|r| r.draft) { Fate::New } else if swapping { Fate::Update } else { Fate::Same };
        let (was, now) = (g1::load(data, me, &lead).map_err(goods)?, g1::load_edit(data, me, &lead).map_err(goods)?);
        let pack = rec(&lead).and_then(origin::Origin::of).unwrap_or_default().cands;
        let own = if now.series_id.is_empty() { now.cands.iter().filter(|c| !pack.contains(&super::relist::tail(c))).cloned().collect() } else { Vec::new() };
        let ends = end_of(data, me, &pieces)?;
        let mut moved = if fate == Fate::Update { changed(&was, &now, &home) } else { Vec::new() };
        if fate == Fate::Update && ends.is_some_and(|e| renews(e, at)) {
            moved.push(EXPIRY);
        }
        let relist = pieces.iter().any(|r| rec(&r.id).is_some_and(origin::reopening));
        if relist {
            moved = vec![LISTED];
        }
        let off = relist || fate == Fate::Same && pieces.iter().all(|r| r.revoked && !r.editing) && eravon_watch::limit::publishable(data, me, Some(&lead), &now).is_ok();
        board.items.push(Item { draft, fate, changed: moved, own, over_edit: false, ends, off, relist, taken: eravon_watch::limit::taken(data, me, &lead), was, now, from: row.chain, every: row.every, lead, rows: pieces, cands_on: Vec::new() });
    }
    for r in rows.iter().filter(|r| !r.revoked && rec(&r.id).and_then(origin::dropping) == Some(fingerprint)) {
        match board.gone.iter_mut().find(|g| rows.iter().any(|x| x.id == g.lead && x.group == r.group)) {
            Some(g) => g.pieces.push((r.chain, r.id.clone())),
            None => board.gone.push(Gone { lead: r.id.clone(), name: r.name.clone(), pieces: vec![(r.chain, r.id.clone())], keep: false }),
        }
    }
    Ok(board)
}

pub fn waiting(data: &str, me: &str, fingerprint: &str) -> Result<Vec<(u64, String)>, No> {
    let rows = g1::list(data, me, "").map_err(goods)?;
    let (on, reopened) = (taking(data, me)?, reopened(data, me)?);
    let mut out = Vec::new();
    for (_, lead) in unsigned(data, me, fingerprint)? {
        out.extend(g1::pieces_in(&rows, &lead).map_err(goods)?.into_iter().filter(|r| on(r) && (r.draft || r.editing || reopened.contains(&r.id))).map(|r| (r.chain, r.id)));
    }
    Ok(out)
}

fn reopened(data: &str, me: &str) -> Result<Vec<String>, No> {
    Ok(g1::records(data, me).map_err(goods)?.into_iter().filter(|(_, r)| origin::reopening(r)).map(|(_, r)| r.id).collect())
}

pub fn reopen<'a>(make: &dyn Fn(u64) -> Ctx<'a>, it: &mut Item, fingerprint: &str, on: bool) -> Result<(), g1::Fault> {
    for r in &it.rows {
        origin::reopen(&make(r.chain), &r.id, on.then_some(fingerprint))?;
    }
    it.reopen(on);
    Ok(())
}

pub fn taking(data: &str, me: &str) -> Result<impl Fn(&Row) -> bool + use<>, No> {
    let swapping: Vec<String> = g1::records(data, me).map_err(goods)?.into_iter().filter(|(_, r)| origin::swapping(r)).map(|(_, r)| r.id).collect();
    Ok(move |r: &Row| !r.revoked || swapping.contains(&r.id))
}

pub(super) fn write<'a>(it: &Item, make: &dyn Fn(u64) -> Ctx<'a>, chains: &[u64], set: &[(u64, String)], from: &origin::Source) -> Result<Vec<Done>, g1::Fault> {
    if it.fate == Fate::Same || it.relist {
        let first = make(it.from);
        let old = origin::Origin::of(&g1::record(first.data, first.me, &it.lead)?).unwrap_or_default();
        let told = from.origin.clone().unwrap_or_default();
        let from = origin::Source { origin: Some(origin::Origin { group: told.group, digital: told.digital, draft: told.draft, ..old }), ..from.clone() };
        return it
            .rows
            .iter()
            .map(|r| {
                origin::restamp(&make(r.chain), &r.id, &from)?;
                if it.relist {
                    origin::reopen(&make(r.chain), &r.id, from.bundle.split(':').next())?;
                }
                Ok(Done { chain: r.chain, id: Some(r.id.clone()), got: Ok(as_it_is(r)) })
            })
            .collect();
    }
    let mut on: Vec<u64> = it.rows.iter().filter(|r| !r.revoked).map(|r| r.chain).collect();
    if on.is_empty() {
        on = it.rows.iter().map(|r| r.chain).collect();
    }
    on.extend(chains.iter().copied().filter(|c| !it.rows.iter().any(|r| r.chain == *c)));
    let set: Vec<(u64, String)> = set.iter().filter(|(c, _)| on.contains(c)).cloned().collect();
    let (done, _) = g1::save_group_marked(make, Some(&it.lead), &it.now, it.from, &on, it.every, &set, &it.cands_on, Act::Save, Some(from))?;
    Ok(done)
}

pub fn as_it_is(r: &Row) -> g1::Saved {
    g1::Saved { id: r.id.clone(), chain: r.chain, draft: r.draft, version: r.version, terms_hash: None, verdict: Default::default(), resolved: Default::default(), link: None, link_state: None, company_refused: None, pending: r.pending.clone() }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Move {
    Post,
    Old { tid: String, terms_hash: String },
    Off,
}

impl Move {
    pub fn word(&self) -> &'static str {
        match self {
            Move::Post => "post",
            Move::Old { .. } => "revokeOld",
            Move::Off => "revoke",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leg {
    pub draft: Option<usize>,
    pub name: String,
    pub stage: u64,
    pub chain: u64,
    pub id: String,
    pub moves: Vec<Move>,
}

pub fn from_site(data: &str, me: &str, fingerprint: &str) -> bool {
    g1::records(data, me).is_ok_and(|recs| recs.iter().any(|(_, r)| r.field(g1::BUNDLE).and_then(|b| b.split_once(':')).is_some_and(|(fp, _)| fp == fingerprint) && origin::Origin::of(r).is_some() || origin::dropping(r) == Some(fingerprint)))
}

pub fn legs(data: &str, me: &str, fingerprint: &str, now: u64) -> Result<Vec<Leg>, No> {
    let rows = g1::list(data, me, "").map_err(goods)?;
    let recs = g1::records(data, me).map_err(goods)?;
    let rec = |id: &str| recs.iter().map(|(_, r)| r).find(|r| r.id == id);
    let mut out: Vec<Leg> = Vec::new();
    for (draft, lead) in super::bundle::groups(data, me, fingerprint) {
        for r in g1::pieces_in(&rows, &lead).map_err(goods)?.into_iter().filter(|r| !r.revoked && !r.draft) {
            let swapping = rec(&r.id).is_some_and(origin::swapping);
            let mut moves = Vec::new();
            if r.pending.iter().any(|p| p == g1::POST) {
                moves.push(Move::Post);
            }
            if swapping {
                let old = g1::payable(data, me, &r.id, now).map_err(goods)?;
                moves.extend(old.into_iter().filter(|v| old_goes(v, r.version)).map(|v| Move::Old { tid: v.tid, terms_hash: v.terms_hash }));
            }
            if !moves.is_empty() || swapping {
                out.push(Leg { draft: Some(draft), name: r.name.clone(), stage: r.series.as_ref().map_or(0, |s| s.stage), chain: r.chain, id: r.id.clone(), moves });
            }
        }
    }
    for r in rows.iter().filter(|r| !r.revoked && !r.draft && rec(&r.id).is_some_and(|x| goes_down(x, fingerprint))) {
        out.push(Leg { draft: None, name: r.name.clone(), stage: 0, chain: r.chain, id: r.id.clone(), moves: vec![Move::Off] });
    }
    out.sort_by_key(|l| (l.draft.is_none(), l.chain, l.stage, l.draft));
    Ok(out)
}

pub fn unsigned(data: &str, me: &str, fingerprint: &str) -> Result<Vec<(usize, String)>, No> {
    let rows = g1::list(data, me, "").map_err(goods)?;
    let recs = g1::records(data, me).map_err(goods)?;
    let swapping = |id: &str| recs.iter().any(|(_, r)| r.id == id && origin::swapping(r));
    Ok(super::bundle::groups(data, me, fingerprint)
        .into_iter()
        .filter(|(_, lead)| g1::pieces_in(&rows, lead).is_ok_and(|p| p.iter().all(|r| r.draft) || p.iter().any(|r| swapping(&r.id))))
        .collect())
}

pub fn sign<'a>(data: &str, me: &str, fingerprint: &str, make: &dyn Fn(u64) -> Ctx<'a>) -> Result<Vec<Signed>, No> {
    let (on, reopened) = (taking(data, me)?, reopened(data, me)?);
    let mut todo = Vec::new();
    for (i, lead) in unsigned(data, me, fingerprint)? {
        let pieces = g1::pieces_of(data, me, &lead).map_err(goods)?;
        let mut waiting = false;
        for r in pieces.iter().filter(|r| on(r)) {
            waiting |= if r.editing { !origin::adopt(&make(r.chain), &r.id).map_err(goods)? } else { r.draft || reopened.contains(&r.id) };
        }
        if waiting {
            let d = g1::load_edit(data, me, &lead).map_err(goods)?;
            if let Err((n, w)) = eravon_watch::limit::publishable(data, me, Some(&lead), &d) {
                return Ok(vec![Signed { draft: i, stage: 0, chain: pieces[0].chain, id: lead, got: Err((n, w)) }]);
            }
            todo.push((i, lead));
        }
    }
    if todo.is_empty() {
        return Ok(Vec::new());
    }
    let mut signed = super::bundle::sign_these(data, me, todo, make, &on)?;
    for s in signed.iter_mut() {
        if let Some(why) = s.got.as_ref().ok().and_then(unready) {
            s.got = Err(why);
        }
    }
    Ok(signed)
}

fn unready(sv: &g1::Saved) -> Option<(String, String)> {
    if !sv.draft && sv.company_refused.is_none() && !sv.pending.iter().any(|p| p == g1::PRESIGN) {
        return None;
    }
    sv.verdict.missing.first().map(|m| (m.name.clone(), format!("{} ({})", m.detail, m.cell))).or_else(|| sv.company_refused.clone()).or_else(|| sv.link_state.clone()).or(Some(("E_GOODS_REFUSED".into(), sv.id.clone())))
}

pub fn gas(data: &str, me: &str, legs: &[Leg], now: u64, ch: &dyn Chains) -> Vec<Gas> {
    let mut chains: Vec<u64> = legs.iter().map(|l| l.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    chains
        .into_iter()
        .map(|chain| {
            let on: Vec<&Leg> = legs.iter().filter(|l| l.chain == chain).collect();
            let posts = on.iter().filter(|l| l.moves.contains(&Move::Post)).count() as u64;
            let revokes = on.iter().map(|l| l.moves.iter().map(|m| match m {
                Move::Post => 0,
                Move::Old { .. } => 1,
                Move::Off => g1::revoke_calls(data, me, &l.id, now).map_or(1, |c| c.len() as u64),
            }).sum::<u64>()).sum();
            let ids: Vec<&str> = on.iter().map(|l| l.id.as_str()).collect();
            let next = on.iter().any(|l| leads(data, me, l)) || relist::owed(data, me, chain).is_ok_and(|o| !o.is_empty());
            super::relist::gas_of(data, me, chain, (posts, revokes, next), &ids, ch)
        })
        .filter(|g| g.sends() > 0)
        .collect()
}

fn leads(data: &str, me: &str, l: &Leg) -> bool {
    l.moves.contains(&Move::Post) && relist::versions(data, me, &l.id).is_ok_and(|all| all.iter().any(|v| v.posted.is_some() && !v.revoked))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Went {
    pub leg: Leg,
    pub posted: Option<String>,
    pub link: Option<String>,
    pub max: Option<u64>,
    pub revoked: Vec<String>,
    pub held: Vec<String>,
    pub done: bool,
    pub stopped: Option<(Move, String, String)>,
}

impl Went {
    pub fn of(leg: &Leg) -> Went {
        Went { leg: leg.clone(), posted: None, link: None, max: None, revoked: Vec::new(), held: Vec::new(), done: false, stopped: None }
    }
}

pub struct Run<'r, 'a> {
    pub data: &'r str,
    pub me: &'r str,
    pub make: &'r dyn Fn(u64) -> Ctx<'a>,
    pub chains: &'r dyn Chains,
    pub held: &'r dyn Fn(&str) -> bool,
}

pub fn shut(signed: &[Signed]) -> Vec<u64> {
    let mut v: Vec<u64> = signed.iter().filter(|s| s.got.is_err()).map(|s| s.chain).collect();
    v.sort_unstable();
    v.dedup();
    v
}

pub fn open_legs(legs: Vec<Leg>, shut: &[u64]) -> Vec<Leg> {
    legs.into_iter().filter(|l| !shut.contains(&l.chain)).collect()
}

pub fn run(r: &Run<'_, '_>, legs: &[Leg]) -> Vec<Went> {
    let mut out: Vec<Went> = legs.iter().map(Went::of).collect();
    let mut chains: Vec<u64> = legs.iter().map(|l| l.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    for chain in chains {
        let mut on: Vec<&mut Went> = out.iter_mut().filter(|w| w.leg.chain == chain).collect();
        on_chain(r, chain, &mut on);
    }
    out
}

type Stop = (Move, (String, String));

fn stop(w: &mut Went, (m, (n, d)): Stop) {
    w.stopped = Some((m, n, d));
}

fn on_chain(r: &Run<'_, '_>, chain: u64, on: &mut [&mut Went]) {
    let first = |w: &Went| w.leg.moves.first().cloned().unwrap_or(Move::Post);
    let wire = match r.chains.ready().and_then(|()| r.chains.wire(chain)) {
        Ok(x) => x,
        Err(e) => {
            if let Some(w) = on.first_mut() {
                let m = first(w);
                stop(w, (m, e));
            }
            return;
        }
    };
    let c = (r.make)(chain);
    let mut begun = 0;
    for w in on.iter_mut() {
        begun += 1;
        if let Err(e) = put_up(r, &c, &wire, w) {
            stop(w, e);
            break;
        }
    }
    let linked = relist::post_next(&c, &mut Through { chains: r.chains, chain, w: &wire, last: None });
    if let Err(e) = linked {
        let owed = relist::owed(r.data, r.me, chain);
        for w in on.iter_mut().take(begun).filter(|w| w.stopped.is_none() && super::relist::owes(&owed, &w.leg.id)) {
            let m = w.leg.moves.iter().find(|m| **m != Move::Post).cloned().unwrap_or(Move::Post);
            stop(w, (m, e.said()));
        }
    }
    for w in on.iter_mut().take(begun).filter(|w| w.stopped.is_none()) {
        if let Err(e) = take_down(r, &c, &wire, w) {
            stop(w, e);
            break;
        }
    }
}

fn put_up(r: &Run<'_, '_>, c: &Ctx<'_>, on: &crate::shared::Wire, w: &mut Went) -> Result<(), Stop> {
    if !w.leg.moves.contains(&Move::Post) {
        return Ok(());
    }
    let id = w.leg.id.clone();
    let bad = |e: g1::Fault| (Move::Post, e.said());
    let p = g1::post(c, &id, &mut Through { chains: r.chains, chain: w.leg.chain, w: on, last: None }).map_err(bad)?;
    w.posted = Some(p.tx);
    w.link = Some(p.link);
    w.max = g1::load(r.data, r.me, &id).ok().and_then(|d| d.max_count);
    relist::after_post(c, &id).map_err(bad)?;
    Ok(())
}

fn take_down(r: &Run<'_, '_>, c: &Ctx<'_>, on: &crate::shared::Wire, w: &mut Went) -> Result<(), Stop> {
    let id = w.leg.id.clone();
    let watching = eravon_watch::Wire { t: &on.t, table: &on.table, chain_id: on.chain_id, logic: &on.logic, registries: &on.registries };
    let waits = |h: &str| (r.held)(h) || eravon_watch::limit::paid_on(&watching, r.data, r.me, h);
    for m in w.leg.moves.clone() {
        let mut send = Through { chains: r.chains, chain: w.leg.chain, w: on, last: None };
        let bad = |e: g1::Fault| (m.clone(), e.said());
        match &m {
            Move::Post => {}
            Move::Old { tid, terms_hash } => {
                if waits(terms_hash) {
                    w.held.push(terms_hash.clone());
                    continue;
                }
                w.revoked.extend(g1::revoke_version(c, &id, tid, &mut send).map_err(bad)?);
            }
            Move::Off => {
                let versions = relist::versions(r.data, r.me, &id).map_err(bad)?;
                w.held.extend(versions.iter().filter(|v| !v.revoked && v.posted.is_some() && waits(&v.terms_hash)).map(|v| v.terms_hash.clone()));
                if w.held.is_empty() {
                    let sent = std::cell::RefCell::new(Vec::new());
                    let mut each = Each { inner: &mut send, sent: &sent };
                    let got = g1::revoke(c, &id, &mut each).map_err(bad);
                    w.revoked.extend(sent.into_inner());
                    got?;
                }
            }
        }
    }
    w.done = w.held.is_empty();
    if w.done {
        let kept = if w.leg.draft.is_some() { origin::swapped(c, &id) } else { origin::dropped(c, &id) };
        kept.map_err(|e| (w.leg.moves.last().cloned().unwrap_or(Move::Post), e.said()))?;
    }
    Ok(())
}

struct Each<'a, 'b> {
    inner: &'a mut Through<'b>,
    sent: &'a std::cell::RefCell<Vec<String>>,
}

impl g1::Sender for Each<'_, '_> {
    fn send(&mut self, call: &eravon_standard::call::Call) -> Result<String, (String, String)> {
        let tx = self.inner.send(call)?;
        self.sent.borrow_mut().push(tx.clone());
        Ok(tx)
    }

    fn sent(&self) -> Option<String> {
        self.inner.sent()
    }
}

#[cfg(test)]
mod chains_apart_tests {
    use super::*;

    struct Shut(std::cell::RefCell<Vec<u64>>);

    impl Chains for Shut {
        fn wire(&self, chain: u64) -> Result<crate::shared::Wire, (String, String)> {
            self.0.borrow_mut().push(chain);
            Err(("E_UNREACHABLE".into(), String::new()))
        }

        fn send(&self, _: u64, _: &crate::shared::Wire, _: &eravon_standard::call::Call) -> Result<String, (String, String)> {
            Err(("E_NONE".into(), String::new()))
        }

        fn ready(&self) -> Result<(), (String, String)> {
            Ok(())
        }
    }

    fn leg(chain: u64, id: &str) -> Leg {
        Leg { draft: Some(0), name: id.into(), stage: 0, chain, id: id.into(), moves: vec![Move::Post] }
    }

    #[test]
    fn a_chain_that_does_not_answer_stops_its_own_products_and_no_other_chains() {
        let chains = Shut(Default::default());
        let signer = eravon_goods::sign::Signer::locked();
        let make = |chain: u64| Ctx { data: "", me: "0x00", writer: "t", now: 1, chain, route: Err(("E_X".to_string(), String::new())), registries: &[], signer: &signer, mark: None };
        let went = run(&Run { data: "", me: "0x00", make: &make, chains: &chains, held: &|_| false }, &[leg(10, "a"), leg(10, "b"), leg(8453, "c")]);
        assert_eq!(*chains.0.borrow(), [10, 8453], "victim: a seller whose products stay off Base because OP did not answer");
        assert_eq!(went.iter().map(|w| w.stopped.is_some()).collect::<Vec<_>>(), [true, false, true], "the second one on the chain that stopped waits for the next press");
    }

    #[test]
    fn a_product_that_could_not_be_signed_holds_back_its_chain_alone() {
        let bad = |chain: u64| Signed { draft: 0, stage: 0, chain, id: "a".into(), got: Err(("E_X".into(), String::new())) };
        assert_eq!(shut(&[bad(10), bad(10)]), [10]);
        assert_eq!(open_legs(vec![leg(1, "a"), leg(10, "b"), leg(8453, "c")], &[10]).iter().map(|l| l.chain).collect::<Vec<_>>(), [1, 8453]);
        assert!(open_legs(vec![leg(1, "a")], &shut(&[bad(1)])).is_empty(), "on one chain nothing goes up in part, as before");
    }
}
