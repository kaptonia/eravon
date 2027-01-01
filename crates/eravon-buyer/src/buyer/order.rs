use super::*;

pub const E_LINK_UNPOSTED: &str = "E_LINK_UNPOSTED";

pub fn posted(w: &shared::Wire, link: &[u8]) -> R<Vec<u8>> {
    posted_at(w, link).map(|(d, _)| d)
}

pub fn posted_at(w: &shared::Wire, link: &[u8]) -> R<(Vec<u8>, u64)> {
    let l = k3::link::link(link).map_err(Fault::from)?;
    let refuse = |why: String| Fault::Down { layer: "V2", token: E_LINK_UNPOSTED.into(), why };
    let hash = a1::order::b32_of("链接的 hash", &l.hash)?;
    let posts = eravon_scan::board::by_tx(&w.t, &w.table, &l.tx, &hash).map_err(Fault::from)?;
    for p in &posts {
        if let Ok(s) = k3::listing::listing(&p.document)
            && hex(&p.key).eq_ignore_ascii_case(&s.terms_hash)
        {
            return Ok((p.document.clone(), p.block));
        }
        if k3::listing::listing(&p.document).is_err() {
            return Ok((p.document.clone(), p.block));
        }
    }
    Err(refuse(format!("交易 {} 的回执里没有这份文书的公告板记录(公告板地址、hash 与 key 三样)", l.tx)))
}

pub fn deposit_gate(r: &eravon_cands::act::Refused) -> bool {
    deposit_short_gate(&r.gate)
}

pub fn deposit_short_gate(gate: &str) -> bool {
    [a1::precheck::GATE_BOND, a1::precheck::GATE_FUNDS, a1::precheck::GATE_ALLOWANCE].contains(&gate)
}

pub fn stage_gate(r: &eravon_cands::act::Refused) -> bool {
    r.gate == a1::precheck::GATE_STAGE
}

pub const E_SERIES_PREV: &str = "E_P3_SERIES_PREV";

pub const E_SERIES_SAME: &str = "E_P3_SERIES_SAME";

pub fn series_prev(data: &str, owner: &str, buyer: &str, p: &k3::listing::Listing, live: &Live<'_>) -> R<String> {
    let Some(sr) = p.terms.series.as_ref() else { return Ok(a1::order::NO_PREV.to_string()) };
    let refuse = |why: String| Fault::Down { layer: "P3", token: E_SERIES_PREV.into(), why };
    let (held, before) = series_orders(data, owner, p, live)?;
    if let Some(instance) = held {
        return Err(Fault::Down { layer: "P3", token: E_SERIES_SAME.into(), why: format!("这个系列的第 {} 段已有订单 {instance}:接着办那一单,不另付一单", sr.stage) });
    }
    if sr.first() {
        return Ok(a1::order::NO_PREV.to_string());
    }
    match before {
        Some((key, _)) if !key.eq_ignore_ascii_case(buyer) => Err(refuse(format!("第 {} 段的订单是另一把钥 {key} 签的:一个系列只用一把买家钥", sr.stage - 1))),
        Some((_, instance)) => Ok(instance),
        None => Err(refuse(format!("先签付这个系列的第 {} 段:后段的 prev 是前段订单的实例", sr.stage - 1))),
    }
}

pub fn series_held_order(data: &str, owner: &str, p: &k3::listing::Listing, live: &Live<'_>) -> Option<String> {
    p.terms.series.as_ref()?;
    series_orders(data, owner, p, live).ok()?.0
}

pub type Live<'a> = dyn Fn(&k3::pack::Pack) -> bool + 'a;

pub fn live_on(w: &shared::Wire, now: u64) -> impl Fn(&k3::pack::Pack) -> bool + '_ {
    move |pk: &k3::pack::Pack| {
        let ww = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
        let l = &pk.listing;
        let until = l.order.expiry.min(pk.receipt.open_by);
        !eravon_watch::poll::lapsed(&ww, &pk.instance, &pk.case_id, &l.logic, &l.order.seller_key, &l.terms_hash, until, now).unwrap_or(false)
    }
}

fn series_orders(data: &str, owner: &str, p: &k3::listing::Listing, live: &Live<'_>) -> R<(Option<String>, Option<(String, String)>)> {
    let Some(sr) = p.terms.series.as_ref() else { return Ok((None, None)) };
    let s = eravon_vault::store::open_read(data)?;
    let mut rows = Vec::new();
    for me in eravon_vault::store::archive_of(data, owner).map_err(|e| Fault::State(e.detail()))? {
        match s.list(&me, Box_::Packs) {
            Ok(r) => rows.extend(r.into_iter().map(|r| (me.clone(), r))),
            Err(eravon_store::fault::Fault::Missing(_)) => {}
            Err(e) => return Err(e.into()),
        }
    }
    let mut before: Option<(String, String)> = None;
    for (me, r) in rows.into_iter().filter(|(_, r)| r.kind == Kind::OrderFile) {
        let Ok(b) = s.part(&me, Box_::Packs, &r.id, "pack.json") else { continue };
        let Ok(pk) = k3::pack::pack(&b) else { continue };
        let (l, rc) = (&pk.listing, &pk.receipt);
        let Some(held) = l.terms.series.as_ref() else { continue };
        let same = held.id.eq_ignore_ascii_case(&sr.id)
            && held.stages == sr.stages
            && l.chain_id == p.chain_id
            && l.logic.eq_ignore_ascii_case(&p.logic)
            && l.order.seller_key.eq_ignore_ascii_case(&p.order.seller_key);
        if !same || (held.past_lead_of(sr) && !live(&pk)) {
            continue;
        }
        if held.stage == sr.stage {
            return Ok((Some(pk.instance.to_ascii_lowercase()), before));
        }
        if held.leads_into(sr) && before.is_none() {
            before = Some((rc.buyer_key.clone(), pk.instance.to_ascii_lowercase()));
        }
    }
    Ok((None, before))
}

pub const GATE_SERIES: &str = "series";

pub fn series_held(f: &Fault) -> Option<String> {
    match f {
        Fault::Down { token, why, .. } if token == E_SERIES_SAME => Some(why.clone()),
        _ => None,
    }
}

pub fn pool_seq_on(w: &shared::Wire, p: &k3::listing::Listing, candidate: u64) -> R<Option<u64>> {
    let n = candidate as usize;
    let Some(g) = n.checked_sub(p.judges.len()).and_then(|i| p.guilds.get(i)) else {
        return Ok(None);
    };
    let cw = eravon_cands::wire::Wire { t: w.t.clone(), table: w.table.clone(), registries: Vec::new(), now: 0 };
    let book = eravon_goods::pool::LiveBook { w: &cw };
    let unread = |e: String| Fault::Down { layer: "K5", token: "E_POOL_BOOK_UNREAD".into(), why: format!("行会 {} 的名单簿读不成:{e}", g.address) };
    let root = eravon_roster::book::PanelBook::root_of(&book, &g.address).map_err(unread)?;
    let (head, _) = eravon_chain::read::height(&w.t, &w.table)?;
    let now = eravon_scan::scan::block_stamp(&w.t, &w.table, head).map_err(|e| Fault::Down { layer: "A3", token: e.name(), why: e.detail() })?;
    let rec = eravon_roster::pool::frozen(&book, &root, &hex(&k2::derive::proxy_code_hash(&p.logic)), now, head.saturating_add(1))
        .map_err(unread)?
        .ok_or_else(|| Fault::Down {
            layer: "K5",
            token: "E_POOL_NO_PANEL".into(),
            why: format!("行会 {} 的名单簿上没有已登记、未过期的记录,池回执写不出序号", g.address),
        })?;
    Ok(Some(rec.index))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub address: String,
    pub open_by: u64,
    pub bumped: bool,
    pub stuck: bool,
    pub instance: String,
}

pub const RESIGN_SECONDS: u64 = 60;


pub fn occupied(w: &eravon_watch::Wire<'_>, instance: &str, token: &str, paid_before: bool, here: &dyn Fn(&str) -> bool) -> R<bool> {
    let down = |e: a1::fault::Fault| Fault::Down { layer: "A1", token: "E_A1_READ".into(), why: format!("{}:{e:?}", e.name()) };
    if here(instance) {
        return Ok(true);
    }
    let coded = a1::chain::has_code(w.t, w.table, instance).map_err(down)?;
    if coded || token.is_empty() {
        return Ok(coded);
    }
    if paid_before {
        use eravon_watch::poll::Budget;
        let got = super::budget_at(w, instance, token, a1::chain::CaseOf::Itself, &ANY)?;
        return Ok(!matches!(got, Budget::Lacks { made: false, .. }));
    }
    let held = a1::chain::erc20_balance(w.t, w.table, token, instance).map_err(down)?.value;
    Ok(held.iter().any(|b| *b != 0))
}

pub const ANY: k2::u256::U256 = k2::u256::U256([1, 0, 0, 0]);

pub fn ordered_here(data: &str, owner: &str, instance: &str) -> bool {
    let Ok(s) = eravon_vault::store::open_read(data) else { return false };
    let owners = eravon_vault::store::archive_of(data, owner).unwrap_or_else(|_| vec![owner.to_string()]);
    owners.iter().any(|me| s.list(me, Box_::Packs).is_ok_and(|rows| rows.iter().any(|r| r.kind == Kind::OrderFile && r.field("instance").is_some_and(|i| i.eq_ignore_ascii_case(instance)))))
}

#[allow(clippy::too_many_arguments)]
pub fn key_pick(_s: &h2::session::Session, me: &str, w: &shared::Wire, p: &k3::listing::Listing, n: usize, payout: &str, open_by: u64, second: Option<u64>, prev: &str) -> R<Pick> {
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let at = |ob: u64| -> R<(String, bool)> {
        let o = shared::order_of(p.terms_text.as_bytes(), n as u64, me, payout, ob, prev)?;
        let instance = shared::derive_rows(&o, p.chain_id, &p.logic).map(|x| x.1)?;
        let paid_before = !a1::order::address_of_this_second(ob, second, p.order.expiry);
        let taken = occupied(&sw, &instance, &p.token, paid_before, &|i| ordered_here(_s.data(), me, i))?;
        Ok((instance, taken))
    };
    let next = |s: u64| shared::open_by_at(p.order.expiry, p.order.open_window, s).ok();
    let (open_by, instance, bumped, stuck) = resign(open_by, second, &next, &at)?;
    Ok(Pick { address: me.to_string(), open_by, bumped, stuck, instance })
}

fn resign(open_by: u64, second: Option<u64>, next: &dyn Fn(u64) -> Option<u64>, at: &dyn Fn(u64) -> R<(String, bool)>) -> R<(u64, String, bool, bool)> {
    a1::order::bump(open_by, second, RESIGN_SECONDS, next, at)
}


pub struct SignIn<'a> {
    pub key: &'a [u8; 32],
    pub buyer: &'a str,
    pub payout: &'a str,
    pub link: &'a [u8],
    pub listing: &'a [u8],
    pub p: &'a k3::listing::Listing,
    pub candidate: u64,
    pub seq: Option<u64>,
    pub open_by: u64,
    pub prev: &'a str,
    pub trade: a1::chain::Trade,
    pub attachments: &'a [String],
}

pub use eravon_order_form::order::Signed;

pub fn sign_order(i: &SignIn<'_>) -> R<Signed> {
    let p = i.p;
    new_order_under(p.chain_id, &p.logic, i.trade)?;
    Ok(eravon_order_form::order::sealed_order(&eravon_order_form::order::Ask {
        key: i.key,
        buyer: i.buyer,
        payout: i.payout,
        link: i.link,
        listing: i.listing,
        p,
        candidate: i.candidate,
        seq: i.seq,
        open_by: i.open_by,
        prev: i.prev,
        attachments: i.attachments,
    })?)
}

pub fn new_order_under(chain: u64, logic: &str, trade: a1::chain::Trade) -> R<()> {
    Ok(a1::chain::listing_payable(chain, logic, trade)?)
}


fn need_of(data: &str, owner: &str, instance: &str) -> Option<k2::u256::U256> {
    let s = eravon_vault::store::open_read(data).ok()?;
    let owners = eravon_vault::store::archive_of(data, owner).unwrap_or_else(|_| vec![owner.to_string()]);
    owners.iter().find_map(|me| {
        let held = s.list(me, Box_::Packs).ok()?.into_iter().find(|r| r.kind == Kind::OrderFile && r.field("instance").is_some_and(|i| i.eq_ignore_ascii_case(instance)))?;
        Some(k3::pack::pack(&s.part(me, Box_::Packs, &held.id, "pack.json").ok()?).ok()?.listing.order.amount)
    })
}

fn stage_paid(w: &shared::Wire, data: &str, owner: &str, p: &k3::listing::Listing, prev: &str) -> R<bool> {
    if prev.eq_ignore_ascii_case(a1::order::NO_PREV) || !a1::chain::runs_out(p.chain_id, &p.logic) {
        return Ok(false);
    }
    Ok(a1::chain::arrived(&w.t, &w.table, &p.logic, prev, &p.token, need_of(data, owner, prev).as_ref())?)
}

pub fn signing(w: &shared::Wire, data: &str, owner: &str, p: &k3::listing::Listing, prev: R<String>) -> R<(a1::chain::Trade, String)> {
    use a1::chain::Trade;
    if new_order_under(p.chain_id, &p.logic, Trade::New).is_ok() {
        return Ok((Trade::New, prev?));
    }
    let later = p.terms.series.as_ref().is_some_and(|s| !s.first());
    new_order_under(p.chain_id, &p.logic, if later { Trade::Begun } else { Trade::New })?;
    let prev = prev?;
    let trade = if stage_paid(w, data, owner, p, &prev)? { Trade::Begun } else { Trade::New };
    new_order_under(p.chain_id, &p.logic, trade)?;
    Ok((trade, prev))
}

pub fn order_payable(w: &shared::Wire, data: &str, owner: &str, p: &k3::listing::Listing, instance: &str, prev: &str) -> R<()> {
    use a1::chain::Trade;
    if new_order_under(p.chain_id, &p.logic, Trade::New).is_ok() {
        return Ok(());
    }
    new_order_under(p.chain_id, &p.logic, Trade::Begun)?;
    let begun = a1::chain::arrived(&w.t, &w.table, &p.logic, instance, &p.token, Some(&p.order.amount))? || stage_paid(w, data, owner, p, prev)?;
    new_order_under(p.chain_id, &p.logic, if begun { Trade::Begun } else { Trade::New })
}

#[cfg(test)]
mod series_held_tests {
    use super::*;

    #[test]
    fn only_the_stage_held_is_said_as_held() {
        let same = Fault::Down { layer: "P3", token: E_SERIES_SAME.into(), why: "这个系列的第 2 段已有订单 0x00000000000000000000000000000000000000b2:接着办那一单,不另付一单".into() };
        assert_eq!(series_held(&same).as_deref(), Some("这个系列的第 2 段已有订单 0x00000000000000000000000000000000000000b2:接着办那一单,不另付一单"));
        for other in [
            Fault::Down { layer: "P3", token: E_SERIES_PREV.into(), why: "先签付这个系列的第 1 段:后段的 prev 是前段订单的实例".into() },
            Fault::Down { layer: "P3", token: E_SERIES_PREV.into(), why: "第 1 段的订单是另一把钥 0xab 签的:一个系列只用一把买家钥".into() },
            Fault::Down { layer: "A5", token: "E_STORE_IO".into(), why: "读不成".into() },
            Fault::Arg(E_SERIES_SAME.into()),
        ] {
            assert_eq!(series_held(&other), None, "{other:?}");
        }
    }
}

pub const PAY_KIND: &str = "pay";

pub fn deposit_short_of(f: &Fault) -> Option<String> {
    match f {
        Fault::Precheck { gate, why } if deposit_short_gate(gate) => Some(format!("{gate}:{why}")),
        Fault::Down { why, .. } if crate::seller::act_gate_of(f).is_some_and(deposit_short_gate) => Some(why.clone()),
        _ => None,
    }
}
