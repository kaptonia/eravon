use eravon_standard as a1;
use eravon_terms as k2;

use crate::fault::{Fault, R};
use crate::shared;

pub fn s4((token, why): eravon_watch::Why) -> Fault {
    Fault::Down { layer: "S4", token, why }
}

pub fn expire_calls(w: &shared::Wire, o: &a1::order::Order, logic: &str, now: u64) -> R<(k2::derive::Order, Option<a1::call::Call>, a1::call::Call)> {
    let d = o.derive(w.chain_id, logic)?;
    let (code, _) = eravon_chain::read::code(&w.t, &w.table, &d.instance, eravon_chain::seam::TAG_LATEST)?;
    if !code.is_empty() {
        never_opened(w, logic, &d.instance, &d.salt, |phase| format!("{} 开过案(阶段 {phase}):过期退回只用在没开过案的单。开过案、期满要收款或推进的,用 seller-advance(买家用 buyer-advance)", d.instance))?;
    }
    let until = o.offer.expiry.min(o.open_by);
    let revoked = a1::chain::revoked(&w.t, &w.table, logic, &o.offer.seller_key, &o.offer.terms_hash)?.value;
    if !revoked && a1::precheck::in_window(until, now).is_ok() {
        return Err(Fault::Precheck {
            gate: a1::precheck::GATE_WINDOW.to_string(),
            why: format!("这一单到 {until} 前还能开案(min(expiry, openBy)),也没下架;现在是 {now}"),
        });
    }
    let deploy_call = if code.is_empty() { Some(a1::call::deploy_instance(&d.salt, logic)?) } else { None };
    let init_call = a1::call::expire_init_at(o, &d.instance, logic)?;
    Ok((d, deploy_call, init_call))
}

pub fn never_opened(w: &shared::Wire, logic: &str, instance: &str, salt: &[u8; 32], said: impl FnOnce(u64) -> String) -> R<()> {
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic, registries: &w.registries };
    let (phase, _) = eravon_watch::poll::phase(&sw, instance, a1::chain::CaseOf::Id(salt)).map_err(|(token, why)| Fault::Down { layer: "S4", token, why })?;
    if phase == 0 { Ok(()) } else { Err(Fault::Down { layer: "S4", token: E_OPEN_OPENED.into(), why: said(phase) }) }
}

pub struct OpenIn<'a> {
    pub w: &'a shared::Wire,
    pub logic: &'a str,
    pub o: &'a a1::order::Order,
    pub sig_seller: &'a [u8],
    pub sig_buyer: &'a [u8],
    pub from: &'a str,
    pub guild: Option<(&'a str, u64)>,
    pub now: u64,
}

pub struct Opened {
    pub case_id: [u8; 32],
    pub instance: String,
    pub deploy: Option<a1::call::Call>,
    pub init: a1::call::Call,
    pub passed: eravon_cands::act::Passed,
}

pub fn open_calls(i: &OpenIn<'_>) -> R<Opened> {
    let w = &i.w.listed(i.logic);
    let d = i.o.derive(w.chain_id, &w.logic)?;
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let (code, _) = eravon_chain::read::code(&w.t, &w.table, &d.instance, eravon_chain::seam::TAG_LATEST)?;
    if !code.is_empty() {
        never_opened(w, &w.logic, &d.instance, &d.salt, |phase| format!("{} 的案已开(阶段 {phase}),不必再开", d.instance))?;
    }
    let (sig_seller, sig_buyer) = eravon_watch::act::opening_slots(&sw, i.o, i.sig_seller, i.sig_buyer)?;
    let (sig_seller, sig_buyer) = (sig_seller.as_slice(), sig_buyer.as_slice());
    gates(w, i.o, &d.instance, sig_seller, sig_buyer, i.now, i.from)?;
    a1::precheck::verifier_there(&w.t, &w.table)?;
    let passed = eravon_watch::act::check(&sw, i.o).map_err(act_refused)?;
    let (members, hashes) = match i.guild {
        None => (Vec::new(), Vec::new()),
        Some((g, _)) => {
            let p = eravon_watch::pool::panel(&sw, g, i.o).map_err(s4)?;
            (p.members, p.amanah_hashes)
        }
    };
    let init = a1::call::init(i.o, &d.instance, &passed.quote, sig_buyer, sig_seller, &members, &hashes)?;
    let deploy = if code.is_empty() { Some(a1::call::deploy_instance(&d.salt, &w.logic)?) } else { None };
    Ok(Opened { case_id: d.salt, instance: d.instance.clone(), deploy, init, passed })
}

pub fn act_refused(r: eravon_cands::act::Refused) -> Fault {
    Fault::Down { layer: "S4", token: r.name, why: format!("{}:{}", r.gate, r.why) }
}

pub fn act_gate_of(f: &Fault) -> Option<&str> {
    match f {
        Fault::Down { layer: "S4", why, .. } => why.split_once(':').map(|(g, _)| g),
        _ => None,
    }
}

pub const E_OPEN_OPENED: &str = eravon_watch::poll::E_OPEN_OPENED;

#[allow(clippy::too_many_arguments)]
pub fn gates(w: &shared::Wire, o: &a1::order::Order, instance: &str, sig_seller: &[u8], sig_buyer: &[u8], now: u64, from: &str) -> R<()> {
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    Ok(eravon_watch::act::opening(&sw, o, instance, sig_seller, sig_buyer, now, from)?)
}

