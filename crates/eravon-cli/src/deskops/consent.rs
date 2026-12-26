use super::web::{self, ConsentLink, Held};
use crate::fault::{Fault, R};
use crate::shared::{Flags, Wire};
use eravon_literals::json::Out;
use eravon_standard as a1;

pub const E_CONSENT_LINK_FORM: &str = "E_CONSENT_LINK_FORM";
pub const E_CONSENT_CHAIN: &str = "E_CONSENT_CHAIN";
pub const E_CONSENT_NOT_HELD: &str = "E_CONSENT_NOT_HELD";

pub const VERB: &str = "consent-send";
pub const KIND: &str = "consent";

const PUBLISH: a1::sol::Fun = a1::sol::Fun { name: "publish", sig: "publish(bytes)" };

pub fn registry(chain: u64) -> Option<&'static str> {
    eravon_literals::constants::network_of(chain)?.registries.get()?.first().map(|r| r.address)
}

pub fn document(l: &ConsentLink) -> String {
    format!(r#"{{"act":"consent","by":"{}","kind":"galeed.payout/1","replaces":"{}"}}"#, l.by, l.replaces)
}

pub fn word(l: &ConsentLink) -> String {
    eravon::hexfmt::encode(&eravon::cryptox::keccak256(document(l).as_bytes()))
}

pub fn call(l: &ConsentLink) -> R<a1::call::Call> {
    let to = registry(l.chain).ok_or_else(|| Fault::Named { name: E_CONSENT_CHAIN, why: l.chain.to_string() })?;
    let args = a1::abi::encode(&[a1::abi::Val::Bytes(document(l).into_bytes())]);
    Ok(a1::call::Call { to: to.to_string(), data: [&PUBLISH.selector()[..], &args].concat() })
}

pub fn holder(s: &eravon_vault::session::Session, l: &ConsentLink) -> R<Held> {
    web::held(s).into_iter().find(|h| h.address == l.address).ok_or_else(|| Fault::Named { name: E_CONSENT_NOT_HELD, why: l.address.clone() })
}

pub fn closed_here(data: &str, h: &Held, chain: u64) -> R<Option<eravon_vault::chains::Closed>> {
    Ok(eravon_vault::store::home_settings(data, &h.owner)?.and_then(|home| eravon_vault::chains::open_on(&home, chain).err()))
}

pub fn send(data: &str, key_of: &dyn Fn() -> R<[u8; 32]>, w: &Wire, l: &ConsentLink, h: &Held, o: &crate::send::Opts) -> R<crate::send::Delivered> {
    if w.chain_id != l.chain {
        return Err(Fault::Named { name: E_CONSENT_CHAIN, why: l.chain.to_string() });
    }
    let about = super::underway::About { owner: h.owner.clone(), kind: KIND.to_string(), once: true, ..Default::default() };
    let o = crate::send::Opts { about: Some(about), ..o.clone() };
    let ours = crate::send::ours_in_flight(data, &h.address, w.chain_id);
    crate::send::direct_ours(key_of, &o, w, &h.address, &call(l)?, "0", &ours)
}

pub fn run(c: &crate::home::Ctx, f: &Flags) -> R<Out> {
    let l = web::link_of(f, web::consent_of, E_CONSENT_LINK_FORM)?;
    call(&l)?;
    let s = c.session(None)?;
    eravon_vault::session::need_open(&s).map_err(crate::home::down)?;
    let h = holder(&s, &l)?;
    drop(s);
    if let Some(a) = c.asked.filter(|a| *a != l.chain) {
        return Err(Fault::Down { layer: "desk", token: crate::shared::E_CHAIN_PICK.into(), why: format!("这条链接在链 {},--chain 给的是 {a}", l.chain) });
    }
    if let Some(x) = closed_here(&c.data, &h, l.chain)? {
        return Err(crate::shared::link_closed(l.chain, x));
    }
    let mut on = c.beside(l.chain).ok_or_else(|| crate::home::down(eravon_vault::vfault::Fault::Locked))?;
    on.settle_chain(Some(l.chain), false, Some(&h.owner));
    let w = crate::shared::wire(f, &on, Some(&h.owner))?;
    let d = send(&c.data, &|| c.key(&h.address, None), &w, &l, &h, &crate::send::Opts::of(f)?)?;
    if let crate::send::Verdict::Reverted = d.verdict() {
        return Err(Fault::Reverted { tx_hash: d.tx_hash });
    }
    if let Err(e) = d.receipt {
        return Err(e);
    }
    let s = |x: &str| Out::S(x.to_string());
    let mut rows = vec![("back", Out::S(web::consent_back(&l, &d.tx_hash))), ("by", s(&l.by)), ("chain", Out::N(l.chain)), ("document", Out::S(document(&l))), ("from", s(&l.address)), ("replaces", s(&l.replaces)), ("tx", s(&d.tx_hash)), ("word", Out::S(word(&l)))];
    rows.sort_by(|a, b| a.0.cmp(b.0));
    Ok(crate::answer::ok(rows))
}
