use std::cmp::Ordering;

use eravon_standard as a1;
use eravon_terms::u256::U256;

use crate::fault::{Fault, R};
use crate::send::Opts;
use crate::shared::Wire;

pub const AMOUNT: &str = "E_P7_AMOUNT";
pub const FEE: &str = "E_P7_FORMER_FEE";
pub const STALE: &str = "E_P7_STALE";

pub fn p7(token: &str, why: impl Into<String>) -> Fault {
    Fault::Down { layer: "P7", token: token.to_string(), why: why.into() }
}

fn p7_of(f: &Fault) -> Option<&str> {
    match f {
        Fault::Down { layer: "P7", token, .. } => Some(token.as_str()),
        _ => None,
    }
}

pub struct Post<'a> {
    pub from: &'a str,
    pub opts: &'a Opts,
    pub call: &'a a1::call::Call,
    pub value: &'a str,
    pub token: &'a str,
    pub amount: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leg {
    pub token: String,
    pub amount: String,
    pub tx: String,
}

#[derive(Clone, Debug)]
pub enum Stop {
    Token(Fault),
    Eth(Fault),
}

#[derive(Clone, Debug, Default)]
pub struct Moved {
    pub moved: Vec<Leg>,
    pub paid: Vec<Leg>,
    pub sent: Vec<String>,
    pub stop: Option<Stop>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Take {
    pub token: String,
    pub keep: U256,
}

impl Take {
    pub fn all(token: &str) -> Take {
        Take { token: token.to_string(), keep: U256::ZERO }
    }

    fn of(&self, have: &U256) -> U256 {
        let (left, under) = have.overflowing_sub(&self.keep);
        if under { U256::ZERO } else { left }
    }
}

pub fn takes(tokens: &[String], kept: &[eravon_watch::kept::Kept]) -> R<Vec<Take>> {
    let take = |t: &String| match eravon_watch::kept::sum(kept, t) {
        Ok(keep) => Ok(Take { token: t.clone(), keep }),
        Err((name, _)) if !eravon_watch::act::unread(&name) => Ok(Take { token: t.clone(), keep: U256([u64::MAX; 4]) }),
        Err((token, why)) => Err(Fault::Down { layer: "S4", token, why }),
    };
    tokens.iter().map(take).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    pub legs: Vec<(String, String)>,
    pub fee: String,
}

pub fn quote(w: &Wire, from: &str, to: &str, tokens: &[Take], base: &Opts) -> R<Quote> {
    let dest = accept(to)?;
    let mut eth = U256::from_dec(&eravon_chain::read::balance(&w.t, &w.table, from, "latest")?.0).unwrap_or(U256::ZERO);
    let (mut legs, mut fee) = (Vec::new(), U256::ZERO);
    for t in tokens {
        let token = accept(&t.token)?;
        let amount = t.of(&U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, &token, from)?.value));
        if amount.is_zero() {
            continue;
        }
        let (_, most) = crate::send::pinned(base, w, from, &a1::call::erc20_transfer(&token, &dest, &amount.to_be())?)?;
        let need = U256::from_dec(&most).ok_or_else(|| p7(AMOUNT, format!("最多要花的费 {most} 读不成整数")))?;
        fee = fee.overflowing_add(&need).0;
        eth = if need.cmp_u(&eth) == Ordering::Greater { U256::ZERO } else { eth.overflowing_sub(&need).0 };
        legs.push((token, amount.to_dec()));
    }
    if !eth.is_zero() {
        let call = a1::call::Call { to: dest, data: Vec::new() };
        let gas = match base.gas_limit {
            Some(g) => g,
            None => crate::send::limit(w, from, &call, &eth.to_dec())?,
        };
        let room = eth_room(w, &call, gas, &eth, base.fees.as_ref())?;
        let amount = room.all(0);
        if !amount.is_zero() {
            fee = fee.overflowing_add(&eth.overflowing_sub(&amount).0).0;
            legs.push((String::new(), amount.to_dec()));
        }
    }
    if legs.is_empty() {
        return Err(p7(FEE, "留足手续费与已付款订单的押金之后没有可转的"));
    }
    Ok(Quote { legs, fee: fee.to_dec() })
}

pub struct Room {
    pub cap: String,
    pub tip: String,
    pub avail: U256,
    pub source: &'static str,
    pub l1: String,
}

impl Room {
    pub fn all(&self, attempt: u32) -> U256 {
        let slack = slack(&self.l1, attempt);
        if self.avail.cmp_u(&slack) == Ordering::Greater { self.avail.overflowing_sub(&slack).0 } else { U256::ZERO }
    }
}

pub fn eth_room(w: &Wire, call: &a1::call::Call, gas: u64, have: &U256, given: Option<&(String, String)>) -> R<Room> {
    let (cap, tip, source) = match given {
        Some((m, p)) => (U256::from_be(&crate::send::word(m)?).to_dec(), U256::from_be(&crate::send::word(p)?).to_dec(), "given"),
        None => {
            let f = eravon_chain::gas::suggested_fees(&w.t, &w.table)?;
            (f.cap, f.tip, f.tip_from.word())
        }
    };
    let price = U256::from_dec(&cap).unwrap_or(U256::ZERO);
    let wide = price.mul_wide(&U256::from_u64(gas));
    let draft = crate::send::l1_draft(w.chain_id, &U256::from_dec(&tip).unwrap_or(U256::ZERO).to_be(), &price.to_be(), gas, &call.to, &have.to_be(), &call.data)?;
    let l1 = U256::from_be(&crate::send::l1_fee(w, eravon_chain::seam::TAG_LATEST, &draft)?);
    let (fee, over) = U256([wide.0[0], wide.0[1], wide.0[2], wide.0[3]]).overflowing_add(&l1);
    let avail = if !over && have.cmp_u(&fee) == Ordering::Greater { have.overflowing_sub(&fee).0 } else { U256::ZERO };
    Ok(Room { cap, tip, avail, source, l1: l1.to_dec() })
}

pub fn run(w: &Wire, from: &str, to: &str, tokens: &[Take], eth: bool, base: &Opts, post: &mut dyn FnMut(&Post<'_>) -> R<String>, still: &dyn Fn() -> bool) -> Moved {
    let mut m = Moved::default();
    for t in tokens {
        match token(w, from, t, to, base, &mut m, post, still) {
            Ok(leg) => m.moved.extend(leg),
            Err(e) => {
                m.stop = Some(Stop::Token(e));
                return m;
            }
        }
    }
    if eth {
        match ether(w, from, to, base, &mut m, post, still) {
            Ok(leg) => m.moved.push(leg),
            Err(e) if !m.moved.is_empty() && matches!(p7_of(&e), Some(AMOUNT | FEE)) => {}
            Err(e) => m.stop = Some(Stop::Eth(e)),
        }
    }
    m
}

fn stale() -> Fault {
    p7(STALE, "状态已变化,操作未执行")
}

fn accept(a: &str) -> R<String> {
    eravon_vault::payout::accept(a.trim()).map_err(crate::home::down)
}

#[allow(clippy::too_many_arguments)]
fn token(w: &Wire, from: &str, take: &Take, to: &str, base: &Opts, m: &mut Moved, post: &mut dyn FnMut(&Post<'_>) -> R<String>, still: &dyn Fn() -> bool) -> R<Option<Leg>> {
    let token = accept(&take.token)?;
    let dest = accept(to)?;
    let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, &token, from)?.value);
    if have.is_zero() {
        return Err(p7(AMOUNT, "余额为零,没有可转的"));
    }
    let have = take.of(&have);
    if have.is_zero() {
        return Ok(None);
    }
    let call = a1::call::erc20_transfer(&token, &dest, &have.to_be())?;
    let (terms, most) = crate::send::pinned(base, w, from, &call)?;
    let need = U256::from_dec(&most).ok_or_else(|| p7(AMOUNT, format!("最多要花的费 {most} 读不成整数")))?;
    let eth = U256::from_dec(&eravon_chain::read::balance(&w.t, &w.table, from, "latest")?.0).unwrap_or(U256::ZERO);
    if need.cmp_u(&eth) == Ordering::Greater {
        let lack = need.overflowing_sub(&eth).0.to_dec();
        if !still() {
            return Err(stale());
        }
        let fee = a1::call::Call { to: from.to_ascii_lowercase(), data: Vec::new() };
        let o = Opts { wait: base.wait, ..Opts::default() };
        let tx = post(&Post { from: to, opts: &o, call: &fee, value: &lack, token: "", amount: &lack })?;
        m.sent.push(tx.clone());
        m.paid.push(Leg { token: String::new(), amount: lack, tx });
    }
    if !still() {
        return Err(stale());
    }
    let amount = have.to_dec();
    let tx = post(&Post { from, opts: &terms, call: &call, value: "0", token: &token, amount: &amount })?;
    m.sent.push(tx.clone());
    Ok(Some(Leg { token, amount, tx }))
}

pub const TRIES: u32 = 3;

pub fn slack(l1: &str, attempt: u32) -> U256 {
    let l1 = l1.parse::<u128>().unwrap_or(0);
    let part = match attempt {
        0 => l1 / 10,
        1 => l1 / 2,
        _ => l1,
    };
    U256::from_dec(&part.to_string()).unwrap_or(U256::ZERO)
}

pub fn lower_next(l1: Option<&str>, attempt: u32, f: &Fault) -> bool {
    let l1 = l1.unwrap_or("0");
    attempt + 1 < TRIES && short_of_fee(f) && slack(l1, attempt + 1).cmp_u(&slack(l1, attempt)) == Ordering::Greater
}

pub fn short_said(chain: u64, f: Fault, ours: Option<(String, String)>) -> Fault {
    if !matches!(f, Fault::Refused { .. }) || !short_of_fee(&f) {
        return f;
    }
    match crate::send::have_want(&f.detail()).or(ours) {
        Some((have, want)) => crate::send::fee_short(chain, &have, &want),
        None => f,
    }
}

pub fn short_of_fee(f: &Fault) -> bool {
    let said = f.detail();
    crate::send::fee_gap(&said).is_some() || crate::send::have_want(&said).is_some() || said.to_ascii_lowercase().contains("insufficient funds")
}

fn ether(w: &Wire, from: &str, to: &str, base: &Opts, m: &mut Moved, post: &mut dyn FnMut(&Post<'_>) -> R<String>, still: &dyn Fn() -> bool) -> R<Leg> {
    let dest = accept(to)?;
    let have = U256::from_dec(&eravon_chain::read::balance(&w.t, &w.table, from, "latest")?.0).unwrap_or(U256::ZERO);
    if have.is_zero() {
        return Err(p7(AMOUNT, "余额为零,没有可转的 ETH"));
    }
    let call = a1::call::Call { to: dest, data: Vec::new() };
    let gas = match base.gas_limit {
        Some(g) => g,
        None => crate::send::limit(w, from, &call, &have.to_dec())?,
    };
    let mut attempt = 0;
    loop {
        let room = eth_room(w, &call, gas, &have, base.fees.as_ref())?;
        let amount = room.all(attempt);
        if amount.is_zero() {
            return Err(p7(FEE, "留足手续费之后没有可转的 ETH"));
        }
        let Room { cap, tip, l1, .. } = room;
        let o = Opts { gas_limit: Some(gas), fees: Some((cap, tip)), wait: base.wait, nonce: None, l1_fee: Some(l1), via: base.via.clone(), about: None };
        if !still() {
            return Err(stale());
        }
        let amount = amount.to_dec();
        match post(&Post { from, opts: &o, call: &call, value: &amount, token: "", amount: &amount }) {
            Ok(tx) => {
                m.sent.push(tx.clone());
                return Ok(Leg { token: String::new(), amount, tx });
            }
            Err(e) if lower_next(o.l1_fee.as_deref(), attempt, &e) => attempt += 1,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_coin_whose_paid_order_could_not_be_read_stops_the_move_and_one_that_waits_only_stays() {
        let kept = |name: &str| [eravon_watch::kept::Kept { id: "o".into(), instance: String::new(), chain: 1, token: "0xaa".into(), deposit: Err((name.into(), String::new())) }];
        let take = |name: &str| takes(&["0xaa".into(), "0xbb".into()], &kept(name));
        for name in ["E_CHAIN_TRANSPORT", "E_CANDS_UNREACHABLE", "E_POOL_BOOK_UNREAD"] {
            assert!(matches!(take(name), Err(Fault::Down { token, .. }) if token == name), "victim: a seller moving a former key's coins while a node does not answer, never told why one of them stays behind: {name}");
        }
        for name in [eravon_cands::act::E_JUDGE_PAUSED, "E_CHAIN_EXECUTION"] {
            let got = take(name).expect("the other coins move");
            assert_eq!((got[0].of(&U256::from_u64(9)), got[1].of(&U256::from_u64(9))), (U256::ZERO, U256::from_u64(9)), "victim: a seller whose paid order waits and whose deposit moves meanwhile: {name}");
        }
    }
}
