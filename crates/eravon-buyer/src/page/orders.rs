use std::sync::Arc;

use eravon_dispute::view::CaseView;
use eravon_link::pack::Pack;
use eravon_orders::table::rows::{rows as read, Held as Bought};
use eravon_standard as a1;

use super::check::{sw, On};
use super::{holding, Orders};
use crate::deskops::buyerpage::{self as bp, Access, BRow, Offers};
use crate::deskops::said::Said;
use crate::shared::Wire;

#[derive(Clone, Debug)]
pub struct Kept {
    pub pack: Arc<Pack>,
    pub bytes: Vec<u8>,
    pub at: u64,
    pub handed_by: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Listed {
    pub rows: Vec<BRow>,
    pub unscanned: Option<Said>,
    pub now: Option<u64>,
}

pub fn rows(on: &On, me: &str, kept: &[Kept], orders: &Orders, only: Option<&str>) -> Result<Listed, Said> {
    holding(orders, || listed(on, me, kept, only))
}

fn listed(on: &On, me: &str, kept: &[Kept], only: Option<&str>) -> Result<Listed, Said> {
    let w = on.wire();
    let bought: Vec<Bought> = kept.iter().map(|k| Bought { pack: k.pack.clone(), at: k.at, handed_by: k.handed_by.clone() }).collect();
    let t = read(&sw(&w), me, &bought, only).map_err(|(n, d)| Said::bad(&n, d))?;
    let unscanned = t.unscanned.as_ref().map(|(n, d)| Said::bad(n, d.clone()));
    let tokens = eravon_standard::tokens::current();
    let mut rows: Vec<BRow> = t
        .rows
        .into_iter()
        .map(|mut row| {
            let pack = kept.iter().find(|k| k.pack.instance.eq_ignore_ascii_case(&row.instance) && k.pack.chain_id == row.chain_id).map(|k| k.bytes.clone());
            if eravon_standard::tokens::find(&tokens, w.table.on, &row.token).is_none() && !row.token.is_empty() {
                row.decimals = a1::chain::side_decimals(&w.t, &w.table, &row.token);
            }
            let (product, seller) = bp::facts(pack.as_deref(), "");
            let receipt = bp::receipt_of(pack.as_deref());
            BRow { owner: me.to_string(), record: row.record.clone(), access: Access::Key, seller: if seller.is_empty() { row.party.clone() } else { seller }, pack, product, lf_gap: None, budget: None, receipt, offers: Offers::default(), row }
        })
        .collect();
    let now = if rows.is_empty() { None } else { a1::precheck::chain_now(&w.t, &w.table).ok() };
    ahead(&w, &rows, now);
    for r in &mut rows {
        r.budget = bp::budget_of(&w, "", r, now);
        bp::worded(r);
    }
    offers(&w, &mut rows, now);
    Ok(Listed { rows, unscanned, now })
}

fn ahead(w: &Wire, rows: &[BRow], now: Option<u64>) {
    let pre: Vec<&BRow> = rows.iter().filter(|r| bp::pre_open(r)).collect();
    a1::chain::ahead_erc20_balances(&w.t, &w.table, &pre.iter().map(|r| (r.row.token.clone(), r.row.instance.clone())).collect::<Vec<_>>());
    let Some(now) = now else { return };
    let views: Vec<(String, Vec<u8>)> = pre
        .iter()
        .filter_map(|r| {
            let c = r.case();
            let o = bp::unopened(&c).filter(|o| a1::precheck::in_window(o.offer.expiry.min(o.open_by), now).is_ok())?;
            let logic = c.pack.as_ref().and_then(|b| eravon_orders::table::pack_of(b)).map_or_else(|| w.logic.clone(), |p| p.listing.logic.clone());
            let k = a1::order::addr_of("卖家钥", &o.offer.seller_key).ok()?;
            Some((logic, a1::call::revoked(&k, &o.offer.terms_hash).ok()?))
        })
        .collect();
    a1::chain::ahead_views(&w.t, &w.table, &views);
}

fn offers(w: &Wire, rows: &mut [BRow], now: Option<u64>) {
    let mut open: Vec<(&mut BRow, eravon_scan::board::OfCase, u64)> = rows.iter_mut().filter_map(|r| crate::deskops::settle::case_of(&r.row).map(|(of, at)| (r, of, at))).collect();
    let Some(from) = open.iter().map(|x| x.2).min() else { return };
    let cases: Vec<eravon_scan::board::OfCase> = open.iter().map(|x| eravon_scan::board::OfCase { case_id: x.1.case_id, instance: x.1.instance.clone(), seller: x.1.seller.clone() }).collect();
    match (eravon_scan::board::settles_by_cases(&w.t, &w.table, &cases, w.chain_id, from), now) {
        (Ok(got), Some(now)) => open.iter_mut().zip(got).for_each(|((r, ..), v)| r.offers = Offers::read(v.into_iter().map(|(p, st)| (p.tx, st.expiry)).collect(), now)),
        (Ok(_), None) => {}
        (Err(f), _) => open.iter_mut().for_each(|(r, ..)| r.offers.unread = Some(Said::bad(&f.name(), f.detail()))),
    }
}

pub fn case(on: &On, pk: &Pack) -> Result<Option<CaseView>, Said> {
    let w = on.wire();
    eravon_dispute::view::case_if_deployed_with(&sw(&w), &pk.instance, &pk.case_id, 0, None).map_err(|(n, d)| Said::bad(&n, d))
}

#[derive(Clone, Debug, Default)]
pub struct JudgeCard {
    pub address: String,
    pub name: String,
    pub home: Option<String>,
    pub note: Option<String>,
    pub text: Option<String>,
    pub version: Option<u64>,
    pub word: String,
    pub guild: Option<String>,
}

pub fn judge(on: &On, judge: &str, guild: Option<&str>, word: &str) -> Result<JudgeCard, Said> {
    let w = on.wire();
    let registries = eravon_cands::wire::registries(&on.registries).unwrap_or_default();
    let cw = eravon_cands::wire::Wire { t: w.t, table: w.table.clone(), registries, now: 0 };
    let bad = |a: eravon_cands::fault::Absent| Said::bad(a.name(), a.detail());
    let of = |a: &str| eravon_cands::registry::logs_of(&cw, &[a.to_ascii_lowercase()]).map_err(bad);
    if let Some(g) = guild {
        let logs = of(g)?;
        let v = eravon_cands::guild::open(&cw, &logs, g).map_err(bad)?;
        let law = eravon_cands::guild::covenant_by_word(&logs, g, word).or(v.terms);
        let name = if judge.is_empty() { String::new() } else { eravon_cands::judge::name_of(&of(judge)?, judge).unwrap_or_default() };
        let (text, version) = law.map_or((None, None), |t| (t.text.ok(), t.version));
        return Ok(JudgeCard { address: judge.to_ascii_lowercase(), name, home: v.home, note: v.words, text, version, word: word.to_ascii_lowercase(), guild: Some(v.name.unwrap_or_else(|| g.to_ascii_lowercase())) });
    }
    let logs = of(judge)?;
    let c = eravon_cands::judge::in_case(&cw, &logs, judge, word).map_err(bad)?;
    Ok(JudgeCard { address: judge.to_ascii_lowercase(), name: c.view.name.unwrap_or_default(), home: c.view.home, note: c.view.note_md, text: c.frozen_text, version: c.frozen_version, word: c.frozen, guild: None })
}

pub fn native(on: &On, who: &str) -> Result<String, Said> {
    let w = on.wire();
    eravon_chain::read::balance(&w.t, &w.table, who, eravon_chain::seam::TAG_LATEST).map(|(raw, _)| raw).map_err(|f| Said::bad(f.name(), f.detail()))
}

type Amount = Result<String, Said>;

#[derive(Clone, Debug)]
pub struct Purse {
    pub native: Amount,
    pub coins: Vec<(String, Amount)>,
}

pub fn purse(on: &On, who: &str) -> Purse {
    let w = on.wire();
    let native = eravon_chain::read::balance(&w.t, &w.table, who, eravon_chain::seam::TAG_LATEST).map(|(raw, _)| raw).map_err(|f| Said::bad(f.name(), f.detail()));
    let tokens = eravon_literals::constants::network_of(on.table.on).map_or(&[][..], |n| n.tokens);
    let coins = tokens
        .iter()
        .map(|t| {
            let have = a1::chain::erc20_balance(&w.t, &w.table, t.address, who).map(|r| eravon_terms::u256::U256::from_be(&r.value).to_dec());
            (t.address.to_string(), have.map_err(|f| Said::bad(&f.name(), f.detail())))
        })
        .collect();
    Purse { native, coins }
}

pub fn rebuilt(on: &On, receipt: &[u8]) -> Result<Option<Vec<u8>>, Said> {
    crate::agent::rebuilt(&on.wire(), receipt)
}
