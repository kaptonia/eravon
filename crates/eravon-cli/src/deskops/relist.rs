use eravon_goods::goods::{self as g1, relist, Ctx};
use eravon_terms::u256::U256;

pub const E_RELIST_GAS: &str = "E_RELIST_GAS";
pub const E_RELIST_FEES_UNSEEN: &str = "E_RELIST_FEES_UNSEEN";
pub const E_RELIST_PREV_STAGE: &str = "E_RELIST_PREV_STAGE";
pub const E_RELIST_NONE: &str = "E_RELIST_NONE";

pub const REASONS: [&str; 5] = ["standard", "candidate", "expiry", "payout", "fund"];
pub const SINCE_SWEEP: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unsigned,
    Fees,
    Ready,
    Next,
    Revoke,
    Company,
    Rekeyed,
    Changed,
    Done,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Unsigned => "unsigned",
            State::Fees => "fees",
            State::Ready => "ready",
            State::Next => "next",
            State::Revoke => "revoke",
            State::Company => "company",
            State::Rekeyed => "rekeyed",
            State::Changed => "changed",
            State::Done => "done",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub chain: u64,
    pub group: String,
    pub name: String,
    pub version: u64,
    pub reasons: Vec<String>,
    pub state: State,
    pub fees_old: Vec<eravon_goods::resolve::Fee>,
    pub fees_new: Vec<eravon_goods::resolve::Fee>,
    pub auto: bool,
    pub stage: Option<(String, u64)>,
    pub done_at: Option<u64>,
    pub fault: Option<(String, String)>,
    pub take_down_failed: bool,
}

impl Item {
    pub fn fees_moved(&self) -> bool {
        self.state == State::Fees
    }

    pub fn owes(&self) -> bool {
        !matches!(self.state, State::Done | State::Company | State::Rekeyed | State::Changed)
    }

    pub fn goes(&self, named: &[String]) -> bool {
        self.owes() && (!self.take_down_failed || self.named_in(named))
    }

    pub fn unrenewed(&self) -> Option<&(String, String)> {
        self.fault.as_ref().filter(|_| self.goes(&[]) && !self.fees_moved())
    }

    fn named_in(&self, ids: &[String]) -> bool {
        ids.iter().any(|x| *x == self.id || *x == self.group)
    }

    pub fn cands(&self) -> Vec<String> {
        self.reasons.iter().filter_map(|r| r.strip_prefix("candidate:")).map(str::to_string).collect()
    }

    pub fn has(&self, reason: &str) -> bool {
        self.reasons.iter().any(|r| r == reason || r.split_once(':').is_some_and(|(w, _)| w == reason))
    }
}

pub fn reason_word(r: &str) -> &str {
    r.split_once(':').map_or(r, |(w, _)| w)
}

pub fn tail(a: &str) -> String {
    a.rsplit(':').next().unwrap_or(a).to_ascii_lowercase()
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub candidate: Option<String>,
    pub reason: Option<String>,
    pub ids: Vec<String>,
}

impl Filter {
    pub fn takes(&self, i: &Item) -> bool {
        self.candidate.as_ref().is_none_or(|c| i.cands().iter().any(|x| tail(x) == tail(c)))
            && self.reason.as_ref().is_none_or(|r| i.has(r))
            && (self.ids.is_empty() || i.named_in(&self.ids))
    }
}

pub fn items(data: &str, me: &str) -> Result<Vec<Item>, super::No> {
    let goods = |e: g1::Fault| super::No::new(e.name(), vec![e.detail()]);
    let rows = g1::list(data, me, "").map_err(goods)?;
    let shelf = relist::Shelf::of(data, me).map_err(goods)?;
    let mut out = Vec::new();
    for r in rows.iter().filter(|r| g1::row_on_sale(r)) {
        let Some(rec) = shelf.record(&r.id) else { continue };
        let standard = eravon_goods::resign::Reason::Standard.word();
        let done_at = relist::done_at(rec).filter(|_| !r.past);
        let mut reasons = if r.past && relist::done_at(rec).is_some() { Vec::new() } else { relist::reasons_of(rec) };
        if r.past && !reasons.iter().any(|x| x == standard) {
            reasons.push(standard.to_string());
        }
        if reasons.is_empty() {
            continue;
        }
        let fault = relist::fault_of(rec);
        let Some(stands) = shelf.standing(&r.id) else { continue };
        let fees = |k: &str| rec.field(k).and_then(eravon_goods::resolve::fees_of_text).unwrap_or_default();
        let owed = !eravon_goods::next::rows_of_text(rec.field(relist::NEXT_OWED).unwrap_or_default()).is_empty();
        let stale = stands.has_superseded();
        let pending = |w: &str| r.pending.iter().any(|p| p == w);
        let resigning = r.past || r.pending.iter().any(|p| eravon_goods::resign::Reason::of(p).is_some() || p == g1::PRESIGN || p == g1::FEES_DUE);
        let state = if g1::of_company(rec) {
            State::Company
        } else if !stands.signed_by_me() {
            State::Rekeyed
        } else if !resigning && !stands.content_kept() {
            State::Changed
        } else if pending(g1::FEES_DUE) {
            State::Fees
        } else if r.past {
            State::Unsigned
        } else if pending(g1::POST) {
            State::Ready
        } else if r.pending.iter().any(|p| eravon_goods::resign::Reason::of(p).is_some() || p == g1::PRESIGN) {
            State::Unsigned
        } else if owed {
            State::Next
        } else if stale {
            State::Revoke
        } else if fault.is_some() {
            State::Unsigned
        } else {
            State::Done
        };
        out.push(Item {
            id: r.id.clone(),
            chain: r.chain,
            group: r.group.clone(),
            name: r.name.clone(),
            version: r.version,
            reasons,
            state,
            fees_old: fees("feesSigned"),
            fees_new: fees("feesNew"),
            auto: eravon_goods::opening::auto_relist_for(data, me, &r.id),
            stage: r.series.as_ref().map(|s| (s.id.clone(), s.stage)),
            done_at,
            fault,
            take_down_failed: r.take_down_failed(),
        });
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Old {
    pub chain: u64,
    pub id: String,
    pub name: String,
    pub version: u64,
    pub tid: String,
    pub terms_hash: String,
    pub amount: String,
    pub decimals: Option<u64>,
    pub token: String,
    pub until: u64,
    pub bundle: Option<String>,
}

impl Old {
    pub fn take_down(&self) -> Option<String> {
        self.bundle.as_ref().map(|fp| format!("seller-product-publish --bundle {fp} --send true"))
    }
}

pub fn old_on_sale(data: &str, me: &str, only: Option<&[&str]>, now: u64) -> Result<Vec<Old>, super::No> {
    let goods = |e: g1::Fault| super::No::new(e.name(), vec![e.detail()]);
    let recs = g1::records(data, me).map_err(goods)?;
    let mut out = Vec::new();
    for r in g1::list(data, me, "").map_err(goods)?.into_iter().map(|r| r.as_of(now)).filter(|r| !r.draft && !r.revoked && only.is_none_or(|ids| ids.contains(&r.id.as_str()))) {
        let rec = recs.iter().map(|(_, x)| x).find(|x| x.id == r.id);
        if rec.is_some_and(g1::of_company) {
            continue;
        }
        let bundle = rec.and_then(eravon_goods::goods::origin::swap_bundle).map(str::to_string);
        let all = relist::versions(data, me, &r.id).map_err(goods)?;
        let selling = relist::selling(&all, r.version);
        for v in all.into_iter().filter(|v| v.version < r.version && selling.contains(&v.version) && v.outside.is_some_and(|until| until >= now)) {
            let Ok(t) = eravon_terms::doc::terms(&v.terms) else { continue };
            if !t.seller_key.eq_ignore_ascii_case(me) {
                continue;
            }
            out.push(Old { chain: r.chain, id: r.id.clone(), name: r.name.clone(), version: v.version, tid: v.tid, terms_hash: v.terms_hash, amount: t.amount.to_dec(), decimals: v.decimals, token: t.token, until: v.outside.unwrap_or(0), bundle: bundle.clone() });
        }
    }
    Ok(out)
}

pub fn fee_line(i: &Item) -> String {
    format!("{}|{}", i.id, eravon_goods::resolve::fees_text(&i.fees_new))
}

pub fn fees_shown(items: &[&Item]) -> Vec<String> {
    let mut lines: Vec<String> = items.iter().filter(|i| i.fees_moved()).map(|i| fee_line(i)).collect();
    lines.sort();
    lines
}

pub fn fees_digest(items: &[&Item]) -> String {
    eravon_galeed::hash::hex_encode(&eravon_galeed::hash::sha256(fees_shown(items).join("\n").as_bytes()))
}

pub trait Chains {
    fn wire(&self, chain: u64) -> Result<crate::shared::Wire, (String, String)>;
    fn send(&self, chain: u64, w: &crate::shared::Wire, call: &eravon_standard::call::Call) -> Result<String, (String, String)>;
    fn ready(&self) -> Result<(), (String, String)>;
}

pub(super) struct Through<'a> {
    pub chains: &'a dyn Chains,
    pub chain: u64,
    pub w: &'a crate::shared::Wire,
    pub last: Option<String>,
}

#[cfg(test)]
mod through_tests {
    use super::*;

    struct Voids(std::cell::RefCell<Vec<Result<String, (String, String)>>>);

    impl Chains for Voids {
        fn wire(&self, _chain: u64) -> Result<crate::shared::Wire, (String, String)> {
            Err(("E_NONE".into(), String::new()))
        }

        fn send(&self, _chain: u64, _w: &crate::shared::Wire, _call: &eravon_standard::call::Call) -> Result<String, (String, String)> {
            self.0.borrow_mut().remove(0)
        }

        fn ready(&self) -> Result<(), (String, String)> {
            Ok(())
        }
    }

    #[test]
    fn a_renewal_whose_earlier_transaction_is_void_goes_out_in_the_same_round() {
        use g1::Sender;
        let void = || Err((crate::fault::E_SENT_VOID.to_string(), "0xdead".to_string()));
        let table = eravon_chain::endpoints::Table::new(1, vec!["http://127.0.0.1:9".into()]).expect("a table");
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
        let w = crate::shared::Wire { t, table, source: crate::home::Source::Inline, chain_id: 1, logic: String::new(), registries: Vec::new() };
        let call = eravon_standard::call::Call { to: "0x00000000000000000000000000000000000000a1".into(), data: vec![1, 2, 3, 4] };
        let sent = |answers: Vec<Result<String, (String, String)>>| {
            let chains = Voids(std::cell::RefCell::new(answers));
            let got = Through { chains: &chains, chain: 1, w: &w, last: None }.send(&call);
            (got, chains.0.borrow().len())
        };
        assert_eq!(sent(vec![void(), Ok("0x2".into())]), (Ok("0x2".to_string()), 0), "victim: a seller whose product runs out while each round only marks the lost transaction");
        assert_eq!(sent(vec![void(), void(), Ok("0x3".into())]), (void(), 1), "once: a second loss is told");
        let other = || Err(("E_V_DOWN".to_string(), "x".to_string()));
        assert_eq!(sent(vec![other(), Ok("0x2".into())]), (other(), 1), "anything else is told as it is");
    }
}

impl g1::Sender for Through<'_> {
    fn send(&mut self, call: &eravon_standard::call::Call) -> Result<String, (String, String)> {
        let got = match self.chains.send(self.chain, self.w, call) {
            Err((n, _)) if n == crate::fault::E_SENT_VOID => self.chains.send(self.chain, self.w, call),
            other => other,
        };
        if let Ok(tx) = &got {
            self.last = Some(tx.clone());
        }
        got
    }

    fn sent(&self) -> Option<String> {
        self.last.clone()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gas {
    pub chain: u64,
    pub posts: u64,
    pub revokes: u64,
    pub next: bool,
    pub need: String,
    pub have: String,
    pub enough: bool,
    pub unread: Option<(String, String)>,
}

impl Gas {
    pub fn sends(&self) -> u64 {
        self.posts + self.revokes + u64::from(self.next)
    }
}

fn longer(a: Option<eravon_standard::call::Call>, b: Option<eravon_standard::call::Call>) -> Option<eravon_standard::call::Call> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.data.len() > a.data.len() { b } else { a }),
        (a, b) => a.or(b),
    }
}

fn times(each: &U256, n: u64) -> U256 {
    (0..n).fold(U256::ZERO, |s, _| s.overflowing_add(each).0)
}

fn dec(s: &str) -> U256 {
    U256::from_dec(s).unwrap_or(U256::ZERO)
}

pub fn gas(data: &str, me: &str, chain: u64, on: &[&Item], ch: &dyn Chains) -> Gas {
    let todo: Vec<&&Item> = on.iter().filter(|i| i.owes() && i.chain == chain).collect();
    let posts = todo.iter().filter(|i| matches!(i.state, State::Unsigned | State::Fees | State::Ready)).count() as u64;
    let revokes = todo.iter().map(|i| match i.state {
        State::Revoke => relist::superseded(data, me, &i.id).map_or(0, |v| v.len() as u64),
        _ => relist::versions(data, me, &i.id).map_or(0, |v| v.iter().any(|x| x.posted.is_some() && !x.revoked) as u64),
    }).sum::<u64>();
    let next = todo.iter().any(|i| matches!(i.state, State::Unsigned | State::Fees | State::Ready | State::Next));
    let ids: Vec<&str> = todo.iter().map(|i| i.id.as_str()).collect();
    gas_of(data, me, chain, (posts, revokes, next), &ids, ch)
}

pub(super) fn gas_of(data: &str, me: &str, chain: u64, (posts, revokes, next): (u64, u64, bool), ids: &[&str], ch: &dyn Chains) -> Gas {
    let mut g = Gas { chain, posts, revokes, next, need: "0".into(), have: "0".into(), enough: true, unread: None };
    if g.sends() == 0 {
        return g;
    }
    let w = match ch.wire(chain) {
        Ok(w) => w,
        Err(e) => {
            g.enough = false;
            g.unread = Some(e);
            return g;
        }
    };
    let (mut post, mut revoke) = (None, None);
    for id in ids {
        let (p, r) = relist::estimate_calls(data, me, id);
        post = longer(post, p);
        revoke = revoke.or(r);
    }
    let rows: Vec<eravon_goods::next::Row> = (0..posts.max(1)).map(|k| eravon_goods::next::Row { from: format!("0x{:064x}", k), to: format!("0x{:064x}", k + 1), nonce: k + 2, tx: format!("0x{:064x}", k), hash: format!("0x{:064x}", k) }).collect();
    let next_call = if next { relist::next_call(chain, me, &rows, |_| Ok(format!("0x{}", "1b".repeat(65)))).ok().map(|(c, _)| c) } else { None };
    let cost = |call: Option<eravon_standard::call::Call>| -> Result<(U256, String), (String, String)> {
        match call {
            None => Ok((U256::ZERO, String::new())),
            Some(c) => crate::send::cost(&w, me, &c, "0", &crate::send::Opts::default()).map(|x| (dec(&x.need), x.balance)).map_err(|e| (e.name().to_string(), e.detail())),
        }
    };
    let got = (|| -> Result<(U256, String), (String, String)> {
        let (p, b1) = cost(if posts > 0 { post } else { None })?;
        let (r, b2) = cost(if revokes > 0 { revoke } else { None })?;
        let (n, b3) = cost(next_call)?;
        let have = [b1, b2, b3].into_iter().find(|b| !b.is_empty()).unwrap_or_else(|| "0".into());
        Ok((times(&p, posts).overflowing_add(&times(&r, revokes)).0.overflowing_add(&n).0, have))
    })();
    match got {
        Ok((need, have)) => {
            g.enough = need.cmp_u(&dec(&have)) != std::cmp::Ordering::Greater;
            g.need = need.to_dec();
            g.have = have;
        }
        Err(e) => {
            g.enough = false;
            g.unread = Some(e);
        }
    }
    g
}

#[derive(Clone, Debug)]
pub struct Done {
    pub id: String,
    pub chain: u64,
    pub got: Result<Moved, (String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub link: Option<String>,
    pub next_tx: Option<String>,
    pub revoked: Vec<String>,
    pub max: Option<u64>,
    pub held: Vec<String>,
    pub done: bool,
    pub vault: Option<Option<bool>>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub done: Vec<Done>,
    pub gas: Vec<Gas>,
}

impl Report {
    pub fn vaults(&self) -> Vec<(u64, Option<bool>)> {
        self.done.iter().filter_map(|d| d.got.as_ref().ok().and_then(|m| m.vault).map(|held| (d.chain, held))).collect()
    }

    pub fn all_done(&self) -> bool {
        self.done.iter().all(|d| d.got.as_ref().is_ok_and(|m| m.done)) && self.gas.iter().all(|g| g.enough)
    }
}

pub struct Run<'a> {
    pub data: &'a str,
    pub me: &'a str,
    pub make: &'a dyn Fn(u64) -> Ctx<'a>,
    pub chains: &'a dyn Chains,
    pub fees_seen: &'a [String],
    pub held: &'a dyn Fn(&str) -> bool,
    pub named: &'a [String],
}

pub fn run(r: &Run<'_>, picked: &[&Item]) -> Report {
    let mut rep = Report::default();
    let mut chains: Vec<u64> = picked.iter().filter(|i| i.goes(r.named)).map(|i| i.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    for chain in chains {
        let on: Vec<&Item> = picked.iter().copied().filter(|i| i.chain == chain && i.goes(r.named)).collect();
        let gas = gas(r.data, r.me, chain, &on, r.chains);
        let mut done: Vec<Done> = if gas.enough {
            on_chain(r, chain, &on)
        } else {
            let why = gas.unread.clone().unwrap_or_else(|| (E_RELIST_GAS.into(), format!("chain {chain}: {} sends need {} and the key holds {}", gas.sends(), gas.need, gas.have)));
            on.iter().map(|i| Done { id: i.id.clone(), chain, got: Err(why.clone()) }).collect()
        };
        rep.gas.push(gas);
        let posted = |d: &Done| d.got.as_ref().is_ok_and(|m| m.link.is_some());
        if done.iter().any(posted) && let Some(fund) = eravon_goods::fund::elsewhere(r.data, r.me) {
            let held = r.chains.wire(chain).ok().and_then(|w| eravon_goods::fund::registered(&w.t, &w.table, &w.logic, r.me, &fund));
            for m in done.iter_mut().filter(|d| posted(d)).filter_map(|d| d.got.as_mut().ok()) {
                m.vault = Some(held);
            }
        }
        let c = (r.make)(chain);
        for d in &done {
            let _ = relist::keep_fault(&c, &d.id, d.got.as_ref().err());
        }
        rep.done.extend(done);
    }
    rep
}

fn said(e: g1::Fault) -> (String, String) {
    e.said()
}

fn on_chain(r: &Run<'_>, chain: u64, on: &[&Item]) -> Vec<Done> {
    let c = (r.make)(chain);
    let w = match r.chains.ready().and_then(|()| r.chains.wire(chain)) {
        Ok(w) => w,
        Err(why) => return on.iter().map(|i| Done { id: i.id.clone(), chain, got: Err(why.clone()) }).collect(),
    };
    let mut send = Through { chains: r.chains, chain, w: &w, last: None };
    let signed = match on.iter().any(|i| i.state == State::Unsigned) {
        true => g1::sweep_by_hand(&c, &on.iter().filter(|i| i.named_in(r.named)).map(|i| i.id.as_str()).collect::<Vec<_>>()),
        false => Ok(Vec::new()),
    };
    let mut order: Vec<&Item> = on.to_vec();
    order.sort_by_key(|i| i.stage.as_ref().map_or(0, |(_, s)| *s));
    let mut got: Vec<(String, Result<Moved, (String, String)>)> = Vec::new();
    let mut broke: Vec<String> = Vec::new();
    for i in &order {
        if let Some((series, stage)) = &i.stage
            && *stage > 1
            && broke.contains(series)
        {
            got.push((i.id.clone(), Err((E_RELIST_PREV_STAGE.into(), format!("an earlier stage of {} did not go on the board", i.name)))));
            continue;
        }
        let step = post_one(r, &c, i, &signed, &mut send);
        if step.is_err()
            && let Some((series, _)) = &i.stage
        {
            broke.push(series.clone());
        }
        got.push((i.id.clone(), step));
    }
    let next = relist::post_next(&c, &mut send).map_err(said);
    let watching = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    for (id, step) in got.iter_mut() {
        let Ok(m) = step else { continue };
        let owed = relist::owed(r.data, r.me, chain);
        match (&next, owes(&owed, id)) {
            (Err(e), true) => {
                *step = Err(e.clone());
                continue;
            }
            (_, true) => {
                if let Err(e) = owed {
                    *step = Err(said(e));
                }
                continue;
            }
            (Ok(Some(tx)), _) => m.next_tx = Some(tx.clone()),
            _ => {}
        }
        for v in relist::superseded(r.data, r.me, id).unwrap_or_default() {
            if (r.held)(&v.terms_hash) || eravon_watch::limit::paid_on(&watching, r.data, r.me, &v.terms_hash) {
                m.held.push(v.terms_hash.clone());
                continue;
            }
            match g1::revoke_version(&c, id, &v.tid, &mut send) {
                Ok(tx) => m.revoked.push(tx.unwrap_or_else(|| "chain".into())),
                Err(e) => {
                    *step = Err(said(e));
                    break;
                }
            }
        }
        if let Ok(m) = step {
            m.done = m.held.is_empty();
            if m.done {
                let _ = relist::mark_done(&c, id);
            }
        }
    }
    got.into_iter().map(|(id, got)| Done { id, chain, got }).collect()
}

pub(super) fn owes(owed: &Result<Vec<(String, Vec<eravon_goods::next::Row>)>, g1::Fault>, id: &str) -> bool {
    owed.as_ref().map_or(true, |o| o.iter().any(|(x, _)| x == id))
}

fn row_now(r: &Run<'_>, i: &Item) -> Result<g1::Row, (String, String)> {
    let rows = g1::list(r.data, r.me, "").map_err(said)?;
    rows.into_iter().find(|x| x.id == i.id).ok_or_else(|| said(g1::Fault::Missing(i.id.clone())))
}

fn not_signed(i: &Item, signed: &Result<Vec<g1::Swept>, g1::Fault>) -> (String, String) {
    let (name, why) = match signed {
        Err(e) => said(e.clone()),
        Ok(rows) => match rows.iter().find(|x| x.id == i.id).map(|x| &x.got) {
            Some(Err(w)) => w.clone(),
            Some(Ok(())) => return (E_RELIST_NONE.into(), format!("{}: its new terms are the ones already on sale", i.name)),
            None => said(g1::Fault::Nothing("an update came due while this run was under way; run it again".into())),
        },
    };
    (name, kept(i, &why))
}

fn kept(i: &Item, why: &str) -> String {
    let stands = if i.has(eravon_goods::resign::Reason::Standard.word()) { "; the version on sale is on the replaced contract and takes no new order" } else { ", the version on sale is kept" };
    format!("{}: not signed again{stands}; {why}", i.name)
}

fn post_one(r: &Run<'_>, c: &Ctx<'_>, i: &Item, signed: &Result<Vec<g1::Swept>, g1::Fault>, send: &mut dyn g1::Sender) -> Result<Moved, (String, String)> {
    let now = row_now(r, i)?;
    if now.pending.iter().any(|p| p == g1::FEES_DUE) {
        let fresh = items(r.data, r.me).map_err(|e| (e.name.clone(), e.detail()))?.into_iter().find(|x| x.id == i.id);
        if !fresh.is_some_and(|x| r.fees_seen.contains(&fee_line(&x))) {
            return Err((E_RELIST_FEES_UNSEEN.into(), format!("{}: the fees to sign are not the ones shown", i.name)));
        }
        if let Some((name, why)) = g1::confirm_fees(c, &i.id).map_err(said)?.unsigned() {
            return Err((name, kept(i, &why)));
        }
    }
    let now = row_now(r, i)?;
    if now.revoked {
        return Err(said(g1::Fault::Revoked(i.id.clone())));
    }
    let mut m = Moved::default();
    if now.past {
        return Err(not_signed(i, signed));
    }
    if now.pending.iter().any(|p| p == g1::POST) {
        if g1::noted_down(c, &i.id).map_err(said)? {
            return Err(said(g1::Fault::Revoked(i.id.clone())));
        }
        let p = g1::post(c, &i.id, send).map_err(said)?;
        m.link = Some(p.link);
        m.max = g1::load(r.data, r.me, &i.id).ok().and_then(|d| d.max_count);
    } else if now.pending.iter().any(|p| p != g1::POST) {
        return Err(not_signed(i, signed));
    }
    relist::after_post(c, &i.id).map_err(said)?;
    Ok(m)
}

pub fn auto_picked(items: &[Item]) -> Vec<&Item> {
    items.iter().filter(|i| i.auto && i.goes(&[]) && !i.fees_moved()).collect()
}


pub fn clear_of_orders<'a>(data: &str, me: &str, picked: Vec<&'a Item>) -> Vec<&'a Item> {
    let mut busy: std::collections::BTreeMap<u64, bool> = std::collections::BTreeMap::new();
    picked.into_iter().filter(|i| !*busy.entry(i.chain).or_insert_with(|| !crate::send::ours_in_flight(data, me, i.chain).is_empty())).collect()
}

pub fn held_by_orders<'a>(data: &'a str, me: &'a str) -> impl Fn(&str) -> bool + 'a {
    move |h: &str| eravon_watch::limit::held_on(data, me, h)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moves {
    pub reason: String,
    pub auto: Vec<String>,
    pub manual: Vec<String>,
}

impl Moves {
    pub fn out(&self) -> eravon_literals::json::Out {
        use eravon_literals::json::Out;
        let ids = |v: &[String]| Out::A(v.iter().map(|x| Out::S(x.clone())).collect());
        Out::O(vec![("auto", ids(&self.auto)), ("manual", ids(&self.manual)), ("products", Out::N((self.auto.len() + self.manual.len()) as u64)), ("reason", Out::S(self.reason.clone()))])
    }
}

pub fn moved_by(data: &str, me: &str, reason: eravon_goods::resign::Reason, now: u64) -> Moves {
    let mut m = Moves { reason: reason.word().to_string(), ..Moves::default() };
    let Ok(rows) = g1::list(data, me, "") else { return m };
    for r in rows.iter().filter(|r| g1::row_on_sale(r)) {
        let Ok(Some(bytes)) = g1::terms_of(data, me, &r.id) else { continue };
        if !eravon_goods::resign::due(data, me, &bytes, now, None).contains(&reason) {
            continue;
        }
        if eravon_goods::opening::auto_relist_for(data, me, &r.id) && !r.take_down_failed() {
            m.auto.push(r.id.clone());
        } else {
            m.manual.push(r.id.clone());
        }
    }
    m
}

pub fn renewed_by_itself(data: &str, me: &str) -> Vec<g1::Row> {
    let rows = g1::list(data, me, "").unwrap_or_default();
    rows.into_iter().filter(|r| g1::row_on_sale(r) && !r.take_down_failed() && eravon_goods::opening::auto_relist_for(data, me, &r.id)).collect()
}

pub fn moved_if(data: &str, me: &str, fund: Option<&str>, payout: Option<&str>) -> Vec<(u64, String)> {
    let other = |to: Option<&str>, signed: &str| to.is_some_and(|x| !x.is_empty() && !x.eq_ignore_ascii_case(signed));
    let moves = |r: &g1::Row| -> bool {
        let Ok(Some(bytes)) = g1::terms_of(data, me, &r.id) else { return false };
        eravon_terms::doc::terms(&bytes).is_ok_and(|t| other(fund, &t.seller_fund) || other(payout, &t.seller_payout))
    };
    renewed_by_itself(data, me).into_iter().filter(moves).map(|r| (r.chain, r.id)).collect()
}

pub fn gas_ahead(data: &str, me: &str, moved: &[(u64, String)], ch: &dyn Chains) -> Vec<Gas> {
    let mut chains: Vec<u64> = moved.iter().map(|(c, _)| *c).collect();
    chains.sort_unstable();
    chains.dedup();
    let on = |c: u64| moved.iter().filter(|(x, _)| *x == c).map(|(_, id)| id.as_str()).collect::<Vec<_>>();
    let standing = |id: &str| relist::versions(data, me, id).is_ok_and(|v| v.iter().any(|x| x.posted.is_some() && !x.revoked));
    chains
        .into_iter()
        .map(|c| {
            let ids = on(c);
            let revokes = ids.iter().filter(|id| standing(id)).count() as u64;
            gas_of(data, me, c, (ids.len() as u64, revokes, true), &ids, ch)
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub reason: String,
    pub cand: Option<String>,
    pub waiting: usize,
    pub done: usize,
    pub at: u64,
}

pub fn lines(items: &[Item]) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for i in items {
        let mut keys: Vec<(String, Option<String>)> = Vec::new();
        for r in &i.reasons {
            let k = match r.split_once(':') {
                Some((w, a)) => (w.to_string(), Some(tail(a))),
                None => (r.clone(), None),
            };
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        for (reason, cand) in keys {
            let slot = match out.iter_mut().position(|l| l.reason == reason && l.cand == cand) {
                Some(p) => &mut out[p],
                None => {
                    out.push(Line { reason, cand, waiting: 0, done: 0, at: 0 });
                    out.last_mut().expect("just pushed")
                }
            };
            if i.state == State::Done {
                slot.done += 1;
                slot.at = slot.at.max(i.done_at.unwrap_or(0));
            } else {
                slot.waiting += 1;
            }
        }
    }
    out.sort_by(|a, b| REASONS.iter().position(|r| *r == a.reason).cmp(&REASONS.iter().position(|r| *r == b.reason)).then(a.cand.cmp(&b.cand)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, reasons: &[&str], state: State) -> Item {
        Item { id: id.into(), chain: 10, group: id.into(), name: id.into(), version: 2, reasons: reasons.iter().map(|x| x.to_string()).collect(), state, fees_old: Vec::new(), fees_new: Vec::new(), auto: true, stage: None, done_at: (state == State::Done).then_some(7), fault: None, take_down_failed: false }
    }
    #[test]
    fn a_product_whose_debts_do_not_read_owes_its_successor_record() {
        let row = |id: &str| (id.to_string(), Vec::new());
        assert!(owes(&Ok(vec![row("a")]), "a") && !owes(&Ok(vec![row("a")]), "b"));
        assert!(owes(&Err(g1::Fault::Form("the record does not read".into())), "a"), "victim: a seller whose old links are taken down while nothing leads from them to the new version");
    }

    #[test]
    fn only_the_fees_a_page_showed_are_the_ones_seen_and_a_product_changed_in_content_is_never_owed() {
        let shown = fees_shown(&[&item("b", &["candidate"], State::Fees), &item("a", &["candidate"], State::Ready), &item("c", &["fund"], State::Fees)]);
        assert_eq!(shown, vec!["b|".to_string(), "c|".to_string()], "victim: a seller whose one press signed fees the page never showed: only fees shown count as seen");
        assert!(!shown.contains(&fee_line(&item("d", &["candidate"], State::Fees))), "a product whose fees came in after the page was read is not among the seen");
        assert!(!item("e", &["payout"], State::Changed).owes(), "victim: a seller whose edited product was posted for him: a product whose content changed is not relisted");
        assert!(auto_picked(&[item("e", &["payout"], State::Changed)]).is_empty());
        assert!(!item("k", &["candidate"], State::Rekeyed).owes() && auto_picked(&[item("k", &["candidate"], State::Rekeyed)]).is_empty(), "victim: a seller whose key changed: a product signed by the former key is published again by hand, not relisted");
    }


    #[test]
    fn one_line_per_reason_and_per_candidate_with_the_products_it_names() {
        let all = vec![
            item("a", &["candidate:0xj1", "expiry"], State::Ready),
            item("b", &["candidate:galeed:guild:10:0xJ1"], State::Done),
            item("c", &["payout"], State::Fees),
            item("d", &["candidate:0xj2"], State::Ready),
        ];
        let l = lines(&all);
        let at = |reason: &str, cand: Option<&str>| l.iter().find(|x| x.reason == reason && x.cand.as_deref() == cand).map(|x| (x.waiting, x.done));
        assert_eq!(at("candidate", Some("0xj1")), Some((1, 1)), "victim: a seller shown one line per product instead of one per judge");
        assert_eq!(at("candidate", Some("0xj2")), Some((1, 0)));
        assert_eq!(at("expiry", None), Some((1, 0)));
        assert_eq!(at("payout", None), Some((1, 0)));
        assert_eq!(l.first().map(|x| x.reason.as_str()), Some("candidate"));
    }

    #[test]
    fn an_update_goes_by_itself_only_where_the_seller_saw_the_fees_and_left_the_switch_on() {
        let mut off = item("off", &["expiry"], State::Ready);
        off.auto = false;
        let all = vec![item("on", &["expiry"], State::Ready), off, item("fees", &["candidate:0xj"], State::Fees), item("co", &["payout"], State::Company), item("done", &["fund"], State::Done)];
        let picked: Vec<&str> = auto_picked(&all).iter().map(|i| i.id.as_str()).collect();
        assert_eq!(picked, vec!["on"], "victim: a seller whose wallet pays for fees never shown, or for a product set to wait");
        let f = Filter { candidate: Some("0xJ".into()), ..Filter::default() };
        assert!(f.takes(&all[2]) && !f.takes(&all[0]));
        assert!(Filter { reason: Some("expiry".into()), ..Filter::default() }.takes(&all[0]));
        assert_ne!(fees_digest(&[&all[2]]), fees_digest(&[&all[0]]), "the digest names the fees to be signed");
    }
}
