use std::sync::Arc;

use eravon_dispute::view;
use eravon_link::pack::Pack;
use eravon_scan::scan::{self as a3, Side};
use eravon_watch::order::State;

use super::{chain_time, deadline_of, group, open_until, shown, Row, Table};
use crate::status::{self, Word};
use crate::{a3w, why, Why, Wire};

pub struct Held {
    pub pack: Arc<Pack>,
    pub at: u64,
    pub handed_by: Option<String>,
}

struct Pair<'a> {
    held: Option<&'a Held>,
    case: Option<a3::Case>,
}

impl Pair<'_> {
    fn instance(&self) -> String {
        self.case.as_ref().map(|c| c.instance.clone()).or_else(|| self.held.map(|h| h.pack.instance.clone())).unwrap_or_default().to_ascii_lowercase()
    }

    fn case_id(&self) -> String {
        self.case.as_ref().map(|c| c.case_id.clone()).or_else(|| self.held.map(|h| h.pack.case_id.clone())).unwrap_or_default()
    }

    fn opened(&self) -> u64 {
        self.case.as_ref().map_or(0, |c| c.block)
    }
}

pub fn rows(w: &Wire<'_>, me: &str, held: &[Held], only: Option<&str>) -> Result<Table, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let scanned = a3::by_keys(w.t, w.table, w.logic, Side::Buyer, &[me.to_string()], 0, eravon_chain::seam::Upto::Latest, &[]).map_err(a3w);
    let (sweep, unscanned) = match scanned {
        Ok(s) => (s, None),
        Err(e) => (a3::Sweep { cases: Vec::new(), foreign: 0, agreement: "" }, Some(e)),
    };
    let here: Vec<&Held> = held.iter().filter(|h| h.pack.chain_id == w.table.on).collect();
    let is = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let mut pairs: Vec<Pair<'_>> = here.iter().map(|h| Pair { held: Some(h), case: sweep.cases.iter().find(|c| is(&c.instance, &h.pack.instance)).cloned() }).collect();
    pairs.extend(sweep.cases.iter().filter(|c| !here.iter().any(|h| is(&c.instance, &h.pack.instance))).map(|c| Pair { held: None, case: Some(c.clone()) }));
    if let Some(one) = only {
        pairs.retain(|p| is(&p.instance(), one));
    }
    let blocks: Vec<u64> = pairs.iter().filter_map(|p| p.case.as_ref().map(|c| c.block)).collect();
    a3::ahead_stamps(w.t, w.table, &blocks);
    let stamp = |b: u64| a3::block_stamp(w.t, w.table, b).map_err(a3w);
    let clock: Result<u64, Why> = if pairs.is_empty() { Ok(0) } else { chain_time(w) };
    let wanted: Vec<view::Sought> = pairs.iter().map(|p| view::Sought::of(&p.instance(), Some(p.opened()))).collect();
    let mut events: Vec<Option<Vec<view::Ev>>> = match view::events_of_many(w, &wanted) {
        Ok(evs) => evs.into_iter().map(Some).collect(),
        Err(_) => vec![None; pairs.len()],
    };
    view::ahead_cases(w, &pairs.iter().map(|p| (p.instance(), p.case_id())).collect::<Vec<_>>());
    let mut out = Vec::new();
    for (p, evs) in pairs.iter().zip(events.iter_mut()) {
        let read = view::case_if_deployed_with(w, &p.instance(), &p.case_id(), p.opened(), evs.take());
        out.push(row(w, p, read, &clock, match &p.case {
            Some(c) => stamp(c.block)?,
            None => p.held.map_or(0, |h| h.at),
        }));
    }
    out.retain(|r| shown(r.trial(), eravon_literals::constants::past_switch()));
    out.sort_by(|a, b| b.placed.cmp(&a.placed).then(b.case_id.cmp(&a.case_id)));
    Ok(Table { rows: group(out), foreign: sweep.foreign, agreement: sweep.agreement.to_string(), unscanned })
}

fn row(w: &Wire<'_>, p: &Pair<'_>, read: Result<Option<view::CaseView>, Why>, clock: &Result<u64, Why>, placed: u64) -> Row {
    let pack = p.held.map(|h| h.pack.as_ref());
    let instance = p.instance();
    let chain = read.as_ref().ok().cloned().flatten();
    let local = pack.map(|_| State::Ready);
    let handed = p.held.and_then(|h| h.handed_by.as_deref()).is_some_and(|by| super::hand_holds(w, by, &instance, &p.case_id()).unwrap_or(true));
    let status = match &read {
        Err(e) => Err(e.clone()),
        Ok(None) if pack.is_none() => Err(why("E_ORDERS_STATE", "本机与链上都找不到该订单")),
        Ok(_) => status::judge_seen(local, chain.as_ref(), handed, "", status::Seen::default(), clock),
    };
    let until = pack.filter(|_| status.as_ref().is_ok_and(|s| Word::unopened(s.word))).map_or(0, open_until);
    let listed = pack.and_then(|p| eravon_watch::poll::past_logic(p.listing.chain_id, &p.listing.logic));
    let seated = chain.as_ref().filter(|v| v.seats > 0);
    Row {
        chain_id: w.table.on,
        number: eravon_literals::constants::order_number(w.chain_id, &instance),
        case_id: p.case_id(),
        record: pack.map(|p| p.case_id.clone()).unwrap_or_default(),
        buyer: p.case.as_ref().map(|c| c.buyer.clone()).or_else(|| pack.map(|p| p.receipt.buyer_key.clone())).unwrap_or_default().to_ascii_lowercase(),
        party: pack.map(|p| p.listing.order.seller_key.clone()).or_else(|| p.case.as_ref().map(|c| c.seller.clone())).unwrap_or_default().to_ascii_lowercase(),
        label: String::new(),
        product: String::new(),
        amount: seated.map(|v| v.amount.to_dec()).or_else(|| pack.map(|p| p.listing.order.amount.to_dec())).unwrap_or_default(),
        token: seated.map(|v| v.token.clone()).or_else(|| pack.map(|p| p.listing.token.clone())).unwrap_or_default().to_ascii_lowercase(),
        deadline: deadline_of(status.as_ref().ok(), chain.as_ref(), None).max(until),
        placed,
        block: p.case.as_ref().map(|c| c.block),
        past: chain.as_ref().is_some_and(|v| v.past) || listed.is_some(),
        logic: chain.as_ref().map(|v| v.logic.clone()).or(listed).unwrap_or_else(|| w.logic.to_string()),
        terms_hash: pack.map(|p| p.listing.terms_hash.clone()).unwrap_or_default(),
        series: pack.and_then(|p| p.listing.terms.series.clone()).map(|x| eravon_terms::doc::Series { id: x.id.to_ascii_lowercase(), ..x }),
        status,
        chain,
        local,
        handed,
        note: String::new(),
        seen: status::Seen::default(),
        decimals: None,
        unread: None,
        instance,
    }
}
