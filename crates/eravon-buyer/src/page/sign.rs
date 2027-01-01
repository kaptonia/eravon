use eravon_link::listing::Listing;
use eravon_link::pack::Pack;
use eravon_standard::chain::{CaseOf, Trade};
use eravon_terms::u256::U256;
use eravon_watch::poll::Budget;

use super::check::{sw, On};
use super::eravon_vault::session::Session;
use super::{holding, Orders};
use crate::buyer::{self, Gate, Money};
use crate::fault::{Fault, R};
use crate::shared;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub name: String,
    pub why: String,
    pub gate: String,
}

impl Said {
    fn of(f: Fault) -> Said {
        match f {
            Fault::Down { token, why, .. } => Said { name: token, why, gate: String::new() },
            Fault::Precheck { gate, why } => Said { name: "E_A1_PRECHECK".into(), why, gate },
            f => Said { name: f.name().to_string(), why: f.detail(), gate: String::new() },
        }
    }

    fn refused(r: &eravon_cands::act::Refused) -> Said {
        Said { name: r.name.clone(), why: r.why.clone(), gate: r.gate.to_string() }
    }

    pub fn unread(&self) -> bool {
        eravon_watch::act::unread(&self.name) || self.name == "E_A1_READ" && self.why.split(':').next().is_some_and(eravon_watch::act::unread)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub open_by: u64,
    pub prev: String,
    pub begun: bool,
    pub seq: Option<u64>,
    pub instance: String,
    pub bumped: bool,
    pub short: Option<Said>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Revoked(Said),
    Stale(Said),
    Refused(Said),
}

impl Stop {
    pub fn said(&self) -> &Said {
        let (Stop::Revoked(s) | Stop::Stale(s) | Stop::Refused(s)) = self;
        s
    }
}

pub struct Asked<'a> {
    pub on: &'a On,
    pub listing: &'a [u8],
    pub p: &'a Listing,
    pub buyer: &'a str,
    pub payout: &'a str,
    pub candidate: usize,
    pub now: u64,
}

pub fn ready(a: &Asked<'_>, orders: &Orders) -> Result<Ready, Stop> {
    holding(orders, || readies(a))
}

fn readies(a: &Asked<'_>) -> Result<Ready, Stop> {
    let no = |f: Fault| Stop::Refused(Said::of(f));
    let (p, me, n) = (a.p, a.buyer, a.candidate);
    let w = a.on.wire().listed(&p.logic);
    let open_by = shared::open_by_at(p.order.expiry, p.order.open_window, a.now).map_err(no)?;
    let (trade, prev) = buyer::signing(&w, "", me, p, buyer::series_prev("", me, me, p, &buyer::live_on(&w, a.now))).map_err(no)?;
    let pick = buyer::key_pick(&Session, me, &w, p, n, a.payout, open_by, Some(a.now), &prev).map_err(no)?;
    if pick.stuck {
        return Err(no(Fault::Down { layer: "P3", token: E_PINNED.into(), why: String::new() }));
    }
    buyer::sign_gate(&w, a.listing, p, &pick.address, n as u64).map_err(no)?;
    let o = shared::order_of(p.terms_text.as_bytes(), n as u64, &pick.address, a.payout, pick.open_by, &prev).map_err(no)?;
    let gate = buyer::pay_gate(&sw(&w), &o);
    let short = match &gate {
        Gate::Revoked(r) => return Err(Stop::Revoked(Said::refused(r))),
        Gate::Stale(r) => return Err(Stop::Stale(Said::refused(r))),
        g if !g.signs() => return Err(Stop::Refused(g.refusal().map(Said::refused).unwrap_or_else(|| Said { name: String::new(), why: String::new(), gate: String::new() }))),
        g if !g.pays() => g.refusal().map(Said::refused),
        _ => None,
    };
    let seq = buyer::pool_seq_on(&w, p, n as u64).map_err(no)?;
    Ok(Ready { open_by: pick.open_by, prev, begun: trade == Trade::Begun, seq, instance: pick.instance, bumped: pick.bumped, short })
}

pub const E_PINNED: &str = "E_P3_OPEN_BY_PINNED";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stands {
    Owes { owe: String, have: String },
    Paid { have: String },
    Opened(u64),
    Ended(u64),
    Late { have: String },
    Stopped { have: String, short: bool, said: Said },
}

pub fn stands(on: &On, pk: &Pack, now: u64, orders: &Orders) -> Result<Stands, Said> {
    holding(orders, || standing(on, pk, now).map_err(Said::of))
}

pub fn arrived(on: &On, pk: &Pack) -> Result<Stands, Said> {
    let w = on.wire().listed(&pk.listing.logic);
    budget(&w, pk).map_err(Said::of)
}

fn budget(w: &shared::Wire, pk: &Pack) -> R<Stands> {
    use eravon_standard::precheck::PHASE_FIRST_TERMINAL;
    let need = pk.listing.order.amount;
    Ok(match buyer::budget_at(&sw(w), &pk.instance, &pk.listing.token, CaseOf::Text(&pk.case_id), &need)? {
        Budget::Opened(phase) if phase >= PHASE_FIRST_TERMINAL => Stands::Ended(phase),
        Budget::Opened(phase) => Stands::Opened(phase),
        Budget::Holds(have) => Stands::Paid { have: have.to_dec() },
        Budget::Lacks { have, .. } => Stands::Owes { owe: need.overflowing_sub(&have).0.to_dec(), have: have.to_dec() },
    })
}

fn standing(on: &On, pk: &Pack, now: u64) -> R<Stands> {
    let (p, rc) = (&pk.listing, &pk.receipt);
    let w = on.wire().listed(&p.logic);
    let at = budget(&w, pk)?;
    let have = match &at {
        Stands::Owes { have, .. } | Stands::Paid { have } => have.clone(),
        _ => return Ok(at),
    };
    let o = shared::order_of(p.terms_text.as_bytes(), rc.candidate, &rc.buyer_key, &rc.buyer_payout, rc.open_by, &rc.prev)?;
    if eravon_watch::poll::open_passed(&o, now).is_some() {
        return Ok(Stands::Late { have });
    }
    let stopped = |short: bool, said: Said| Stands::Stopped { have: have.clone(), short, said };
    let asked = buyer::order_payable(&w, "", &rc.buyer_key, p, &pk.instance, &rc.prev).and_then(|()| buyer::stands(&sw(&w), &p.bytes, p, &rc.buyer_key, rc.candidate, &Money::Held));
    if let Err(f) = asked {
        let said = Said::of(f);
        return if said.unread() { Err(Fault::Down { layer: "P3", token: said.name, why: said.why }) } else { Ok(stopped(false, said)) };
    }
    let gate = buyer::pay_gate(&sw(&w), &o);
    match gate.refusal() {
        Some(r) if !gate.pays() && eravon_watch::act::unread(&r.name) => Err(Fault::Down { layer: "V2", token: r.name.clone(), why: r.why.clone() }),
        Some(r) if !gate.pays() => Ok(stopped(matches!(gate, Gate::DepositShort(..)), Said::refused(r))),
        _ => Ok(at),
    }
}

pub fn decimals(on: &On, pk: &Pack) -> Option<u64> {
    let (w, token) = (on.wire(), &pk.listing.token);
    match eravon_standard::tokens::find(&eravon_standard::tokens::current(), w.table.on, token) {
        Some(t) => t.decimals.map(u64::from),
        None => eravon_standard::chain::side_decimals(&w.t, &w.table, token),
    }
}

pub fn uri(pk: &Pack, owe: &str) -> R<String> {
    let owe = U256::from_dec(owe).ok_or_else(|| Fault::Arg(owe.to_string()))?;
    let call = eravon_standard::call::erc20_transfer(&pk.listing.token, &pk.instance, &owe.to_be())?;
    Ok(crate::deskops::buyerpage::wallet_uri(pk.chain_id, &call.to, &call.data, "0"))
}
