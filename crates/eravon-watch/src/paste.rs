use eravon_link as k3;
use eravon_standard as a1;
use eravon_terms as k2;

use eravon_store::record::Kind;
use eravon_store::seam::Box_;

use crate::order::{self, Order, State};
use crate::{Why, why};

pub fn order_of(
    terms: &[u8],
    candidate: u64,
    buyer_key: &str,
    buyer_payout: &str,
    open_by: u64,
    prev: &str,
) -> Result<a1::order::Order, Why> {
    let t = k2::doc::terms(terms).map_err(|f| why(f.token.name(), "无法读取条款"))?;
    let offer = k2::derive::offer(&t, candidate)
        .map_err(|f| why(f.token.name(), "无法生成订单要约"))?;
    let a =
        |what: &str, s: &str| a1::order::addr_norm(what, s).map_err(|e| why(&e.name(), e.detail()));
    Ok(a1::order::Order {
        offer,
        buyer_key: a("买家签名钥", buyer_key)?,
        buyer_payout: a("买家退款地址", buyer_payout)?,
        open_by,
        prev: a("前段实例", prev)?,
    })
}

fn terms_ok(p: &k3::listing::Listing, terms: &[u8], derived: &str, bound: &str) -> Result<(), Why> {
    let got = a1::order::hex_of(&k2::doc::terms_hash(terms));
    if !got.eq_ignore_ascii_case(&p.terms_hash) {
        return Err(why("E_WATCH_TERMS", format!("条款文档的 sha256 是 {got},清单所指的是 {}", p.terms_hash)));
    }
    if !derived.eq_ignore_ascii_case(bound) {
        return Err(why("E_WATCH_BIND", format!("条款装出的实例 {derived} 与 K3 绑定的预算地址 {bound} 不同")));
    }
    Ok(())
}


pub const E_SERIES: &str = "E_WATCH_SERIES";

pub(crate) enum Joined {
    Alone,
    After(Box<(Order, k3::listing::Listing)>),
    Unread(String),
}

fn joined(data: &str, me: &str, p: &k3::listing::Listing, r: &k3::receipt::Receipt) -> Result<Joined, Why> {
    let zero = r.prev.eq_ignore_ascii_case(a1::order::NO_PREV);
    let Some(sr) = p.terms.series.as_ref().filter(|s| !s.first()) else {
        return if zero { Ok(Joined::Alone) } else { Err(why(E_SERIES, "prev 非零的回执只收作系列的后段:这份清单不是系列后段")) };
    };
    if zero {
        return Err(why(E_SERIES, format!("系列第 {} 段的回执要以 prev 指向第 {} 段的实例", sr.stage, sr.stage - 1)));
    }
    let before = order::all(data, me)?.into_iter().find(|o| o.instance.eq_ignore_ascii_case(&r.prev));
    let Some(before) = before else {
        return Err(why(E_SERIES, format!("prev {} 不是本机所持的前段订单:先收第 {} 段的回执", r.prev, sr.stage - 1)));
    };
    let bl = order::part(data, me, &before.id, &order::part_listing()).ok().and_then(|b| k3::listing::listing(&b).ok());
    let Some(bl) = bl else { return Ok(Joined::Unread(before.id)) };
    let agrees = bl.terms.series.as_ref().is_some_and(|b| b.id.eq_ignore_ascii_case(&sr.id) && b.leads_into(sr) && b.stages == sr.stages)
        && bl.chain_id == p.chain_id
        && bl.logic.eq_ignore_ascii_case(&p.logic)
        && bl.order.seller_key.eq_ignore_ascii_case(&p.order.seller_key);
    if !agrees {
        return Err(why(E_SERIES, format!("prev 所指的订单 {} 不是同一系列的第 {} 段(系列号、段数、链、逻辑与卖家钥要都相同)", before.id, sr.stage - 1)));
    }
    if !before.buyer_key.eq_ignore_ascii_case(&r.buyer_key) {
        return Err(why(E_SERIES, format!("系列各段要同一把买家钥:前段是 {},这一段是 {}", before.buyer_key, r.buyer_key)));
    }
    Ok(Joined::After(Box::new((before, bl))))
}

pub const UNJOINED_NOTE: &str = "这一期没有接上同一系列的前一期";

pub(crate) fn unjoined(data: &str, me: &str, p: &k3::listing::Listing, r: &k3::receipt::Receipt) -> bool {
    matches!(joined(data, me, p, r), Err((name, _)) if name == E_SERIES)
}


fn series_ok(data: &str, me: &str, p: &k3::listing::Listing, r: &k3::receipt::Receipt, w: Option<&crate::Wire<'_>>) -> Result<(), Why> {
    let (before, bl) = match joined(data, me, p, r)? {
        Joined::Alone => return Ok(()),
        Joined::Unread(id) => return Err(why(E_SERIES, format!("前段订单 {id} 的清单读不成"))),
        Joined::After(x) => *x,
    };
    let w = w.ok_or_else(|| why(E_SERIES, "核后段的 openBy 要读链取前段候选的报价"))?;
    let d = crate::poll::deal(data, me, &before, w)?;
    let q = crate::act::quote(&w.under(&d.logic), &eravon_cands::act::Candidate::of(&d.o), &a1::order::hex_of(&d.o.offer.quote_hash))?;
    let span = eravon_goods::series::span(bl.terms.delivery_window, bl.terms.confirm_window, q.offer_window, q.ruling_window, d.guild);
    let latest = before.open_by.saturating_add(span);
    if r.open_by <= latest {
        return Err(why(E_SERIES, format!("这一段的 openBy {} 不晚于前段最晚可结束之秒 {latest}:前段还在途时这一段就可能过期退款", r.open_by)));
    }
    Ok(())
}


#[derive(Clone)]
pub struct Weighed {
    pub order: Order,
    pub listing: k3::listing::Listing,
    pub kept: bool,
    receipt: k3::receipt::Receipt,
    payload: Vec<u8>,
    terms: Vec<u8>,
}

impl Weighed {
    pub fn deal(&self, data: &str, me: &str, w: &crate::Wire<'_>) -> Result<crate::poll::Deal, Why> {
        crate::poll::deal_of(data, me, &self.order, &self.listing, &self.receipt, &self.terms, w)
    }

    pub fn terms_hash(&self) -> &str {
        &self.receipt.terms_hash
    }

    pub fn keep(&self, data: &str, writer: &str, now: u64, me: &str) -> Result<(), Why> {
        order::save(
            data,
            writer,
            now,
            me,
            &self.order,
            &[
                (order::part_receipt(), self.receipt.current_form()),
                (order::part_listing(), self.payload.clone()),
                (order::part_terms(), self.terms.clone()),
            ],
        )
    }
}

pub fn weigh(
    data: &str,
    me: &str,
    payload: &[u8],
    receipt: &[u8],
    terms: &[u8],
    id: Option<&str>,
    wire_on: &dyn Fn(u64) -> Option<crate::Held>,
) -> Result<Weighed, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let p = k3::listing::listing(payload).map_err(|f| why(f.token.name(), "清单无效"))?;
    let held = wire_on(p.chain_id);
    let w = held.as_ref().map(crate::Held::wire);
    let w = w.as_ref();
    let r = k3::receipt::receipt_under(&p.logic, receipt).map_err(|f| why(f.token.name(), "回执无效"))?;
    let bound = k3::receipt::bind_receipt(&p, &r).map_err(|v| why(v.name, "回执与订单不匹配"))?;
    let parties = crate::scan::party_keys(data, me)?;
    if !parties.iter().any(|k| p.order.seller_key.eq_ignore_ascii_case(k)) {
        return Err(why(
            "E_WATCH_SELLER",
            format!("清单的卖家是 {},当前身份认的是 {}", p.order.seller_key, parties.join("、")),
        ));
    }
    let o = order_of(terms, r.candidate, &r.buyer_key, &r.buyer_payout, r.open_by, &r.prev)?;
    let d = o.derive(p.chain_id, &p.logic).map_err(|e| why(&e.name(), e.detail()))?;
    terms_ok(&p, terms, &d.instance, &bound.instance)?;
    series_ok(data, me, &p, &r, w)?;
    let case_id = a1::order::hex_of(&bound.salt);
    let id = id
        .map(str::to_string)
        .unwrap_or_else(|| order::record_id(data, me, &case_id, p.chain_id));
    let old = order::load(data, me, &id)
        .ok()
        .filter(|x| x.case_id.eq_ignore_ascii_case(&case_id) && crate::poll::order_chain(data, me, x) == p.chain_id);
    let mut out = Order {
        opened: 0,
        id: id.clone(),
        case_id,
        instance: bound.instance.clone(),
        buyer_key: r.buyer_key.to_ascii_lowercase(),
        buyer_payout: r.buyer_payout.to_ascii_lowercase(),
        verdict: bound.verdict().to_string(),
        token: o.offer.token.to_ascii_lowercase(),
        need: o.offer.amount.to_dec(),
        open_by: r.open_by,
        candidate: r.candidate,
        expiry: o.offer.expiry,
        state: State::Awaiting,
        balance: String::new(),
        gap: String::new(),
        note: String::new(),
        notice: String::new(),
        notice_at: 0,
        deploy_tx: String::new(),
        expire_tx: String::new(),
        source: "paste".into(),
        extra: Vec::new(),
    };
    let kept = old.is_some();
    if let Some(old) = old {
        out.state = old.state;
        out.balance = old.balance;
        out.gap = old.gap;
        out.note = old.note;
        out.notice = old.notice;
        out.notice_at = old.notice_at;
        out.deploy_tx = old.deploy_tx;
        out.expire_tx = old.expire_tx;
        out.extra = old.extra;
    }
    out.set_chain(p.chain_id);
    crate::units::fill(data, me, None, &mut out, &r.terms_hash);
    Ok(Weighed { order: out, listing: p, kept, receipt: r, payload: payload.to_vec(), terms: terms.to_vec() })
}

#[allow(clippy::too_many_arguments)]
pub fn paste(
    data: &str,
    writer: &str,
    now: u64,
    me: &str,
    payload: &[u8],
    receipt: &[u8],
    terms: &[u8],
    id: Option<&str>,
    wire_on: &dyn Fn(u64) -> Option<crate::Held>,
) -> Result<Order, Why> {
    let x = weigh(data, me, payload, receipt, terms, id, wire_on)?;
    x.keep(data, writer, now, me)?;
    Ok(x.order)
}

pub fn archived(
    data: &str,
    me: &str,
    terms_hash: &str,
) -> Result<Option<(k3::listing::Listing, Vec<u8>, Vec<u8>)>, Why> {
    let s = eravon_vault::store::open_read(data).map_err(|e| why(e.name(), e.detail()))?;
    let mut payload = None;
    let mut terms = None;
    for owner in eravon_vault::store::archive_of(data, me).map_err(|e| why(e.name(), e.detail()))? {
        let rows = match s.list(&owner, Box_::Products) {
            Ok(r) => r,
            Err(eravon_store::fault::Fault::Missing(_)) => continue,
            Err(e) => return Err(why(e.name(), e.detail())),
        };
        for r in rows.iter().filter(|r| !eravon_goods::goods::auto::holds_bytes(&r.id)) {
            for (name, _) in &r.parts {
                let Ok(b) = s.part(&owner, Box_::Products, &r.id, name) else {
                    continue;
                };
                match r.kind {
                    Kind::Payload if payload.is_none() => {
                        if let Ok(p) = k3::listing::listing(&b)
                            && p.terms_hash.eq_ignore_ascii_case(terms_hash)
                        {
                            payload = Some((p, b));
                        }
                    }
                    Kind::TermsDocument
                        if terms.is_none()
                            && a1::order::hex_of(&k2::doc::terms_hash(&b))
                                .eq_ignore_ascii_case(terms_hash) =>
                    {
                        terms = Some(b);
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(match (payload, terms) {
        (Some((p, pb)), Some(t)) => Some((p, pb, t)),
        _ => None,
    })
}

pub const E_ARCHIVE: &str = "E_WATCH_ARCHIVE";

pub fn terms_hash_of(receipt: &[u8]) -> Result<String, Why> {
    k3::receipt::receipt(receipt)
        .or_else(|e| k3::receipt::receipt_trial(receipt).map_err(|_| e))
        .map(|r| r.terms_hash)
        .map_err(|f| why(f.token.name(), "回执无效"))
}

fn from_archive(data: &str, me: &str, receipt: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Why> {
    let hash = terms_hash_of(receipt)?;
    let (_, payload, terms) = archived(data, me, &hash)?.ok_or_else(|| {
        why(E_ARCHIVE, format!("商品归档里没有 termsHash {hash} 那一版的清单与条款;命令行 seller-receipt-paste 可递 --listing 与 --terms"))
    })?;
    Ok((payload, terms))
}

pub fn weigh_receipt(data: &str, me: &str, receipt: &[u8], wire_on: &dyn Fn(u64) -> Option<crate::Held>) -> Result<Weighed, Why> {
    let (payload, terms) = from_archive(data, me, receipt)?;
    weigh(data, me, &payload, receipt, &terms, None, wire_on)
}

pub fn paste_receipt(
    data: &str,
    writer: &str,
    now: u64,
    me: &str,
    receipt: &[u8],
    id: Option<&str>,
    wire_on: &dyn Fn(u64) -> Option<crate::Held>,
) -> Result<Order, Why> {
    let (payload, terms) = from_archive(data, me, receipt)?;
    paste(data, writer, now, me, &payload, receipt, &terms, id, wire_on)
}

#[cfg(test)]
mod joined_tests {
    use super::*;

    #[test]
    fn an_opened_installment_that_follows_no_stage_kept_here_is_marked() {
        let data = eravon_vault::testing::fresh();
        let me = eravon_vault::onboard::land(&data, eravon_vault::onboard::Mode::First, eravon_store::vault::Seat::Seller, "主钥", false, eravon_vault::onboard::Source::Words("test test test test test test test test test test test junk"), "48261537", None, None, 1_790_000_000).expect("a first run").address.to_ascii_lowercase();
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("unlocks");
        let b = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/listings/l001_ok_full.json")).expect("a listing");
        let p = |stage: Option<u64>| {
            let mut p = k3::listing::listing(&b).expect("reads");
            p.terms.series = stage.map(|stage| eravon_terms::doc::Series { id: format!("0x{}", "88".repeat(32)), stage, stages: 2 });
            p
        };
        let r = |prev: &str| k3::receipt::Receipt { terms_hash: String::new(), candidate: 0, buyer_key: String::new(), buyer_payout: String::new(), open_by: 0, prev: prev.into(), sig: eravon_galeed::Value::Null, seq: None, bytes: Vec::new() };
        let none = a1::order::NO_PREV;
        let other = format!("0x{}", "ab".repeat(20));
        assert!(!unjoined(&data, &me, &p(None), &r(none)) && !unjoined(&data, &me, &p(Some(1)), &r(none)));
        assert!(unjoined(&data, &me, &p(Some(2)), &r(none)) && unjoined(&data, &me, &p(Some(2)), &r(&other)), "victim: a seller whose buyer opened the second installment on its own and who is told nothing");
        assert!(unjoined(&data, &me, &p(None), &r(&other)));
    }
}
