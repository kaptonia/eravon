use eravon_standard as a1;
use a1::chain::status_col as col;
use eravon_terms::u256::U256;
use eravon_watch::order::Order;
use eravon_watch::pool::Due;
use eravon_watch::send::Post;

use crate::seat_col;
use crate::{Why, Wire, a1w, big, case_of, small, status, why};

#[derive(Clone, Debug)]
pub struct Card {
    pub amount: U256,
    pub accepted: bool,
    pub earns: bool,
    pub judge_fee: U256,
    pub to_buyer: U256,
    pub bond_back: U256,
    pub lf_back: U256,
    pub stray: U256,
    pub phase: u64,
}

pub fn refundable(phase: u64, seat_state: Option<u64>, window_end: u64, now: u64) -> bool {
    crate::open_phase(phase) && !(seat_state == Some(seat_col::STATE_RULING) && now <= window_end)
}


pub const SPLIT_STATE: u8 = 5;

#[allow(clippy::too_many_arguments)]
pub fn split(w: &Wire<'_>, amount: &U256, buyer_bps: u16, premium: &U256, deposit: &U256, lf_held: &U256, p_to_judge: bool, lf_to_judge: bool, bond_to: u8) -> Result<[U256; 5], Why> {
    use a1::abi::Val;
    let f = a1::sol::Fun { name: "split", sig: a1::sol::src_abi::ERAVON_VERIFIER_SPLIT };
    let args = [
        Val::U256(amount.to_be()),
        Val::u64(u64::from(buyer_bps)),
        Val::U256(premium.to_be()),
        Val::U256(deposit.to_be()),
        Val::U256(lf_held.to_be()),
        Val::Bool(p_to_judge),
        Val::Bool(lf_to_judge),
        Val::u64(u64::from(bond_to)),
        Val::u64(u64::from(SPLIT_STATE)),
    ];
    let open = f.sig.find('(').ok_or_else(|| why("E_A1_ABI", "split 的签名不成形"))?;
    a1::abi::fits(&f.sig[open..], &args).map_err(a1w)?;
    let mut data = f.selector().to_vec();
    data.extend(a1::abi::encode(&args));
    let tys = a1::abi::tuple_types(a1::sol::src_abi::ERAVON_VERIFIER_SPLIT_RETURNS).map_err(a1w)?;
    let v = a1::chain::call_read(w.t, w.table, eravon_literals::constants::VERIFIER, &data, &tys).map_err(a1w)?.value;
    let at = |i: usize| big(&v, i);
    Ok([at(0)?, at(1)?, at(2)?, at(3)?, at(4)?])
}

pub fn card(data: &str, me: &str, w: &Wire<'_>, o: &Order) -> Result<Card, Why> {
    let _ = (data, me);
    match refunds(w, o)? {
        Refunds::Yes(c) => Ok(*c),
        Refunds::No(why) => Err(why),
    }
}

pub enum Refunds {
    Yes(Box<Card>),
    No(Why),
}

pub fn refunds(w: &Wire<'_>, o: &Order) -> Result<Refunds, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let st = status(w, &o.instance)?;
    let phase = small(&st, col::PHASE)?;
    if !crate::open_phase(phase) {
        return Ok(Refunds::No(why("E_DISPUTE_CLOSED", format!("当前阶段不能退款(phase {phase})"))));
    }
    let seats = small(&st, col::SEATS)?;
    let seat = if seats == 0 { None } else { Some(a1::chain::seat_of(w.t, w.table, &o.instance, &case_of(o)?, seats - 1).map_err(a1w)?.value) };
    let now = a1::precheck::chain_now(w.t, w.table).map_err(a1w)?;
    let (state, window_end, accepted) = match &seat {
        Some(s) => (Some(small(s, seat_col::STATE)?), small(s, seat_col::WINDOW_END)?, small(s, seat_col::ACCEPTED)? != 0),
        None => (None, 0, false),
    };
    if !refundable(phase, state, window_end, now) {
        return Ok(Refunds::No(why("E_DISPUTE_T3", "争议正在判官的裁决期内:合约此时不收退款;和解或等裁决")));
    }
    let seat = seat.ok_or_else(|| why("E_DISPUTE_READ", "案已开却没有席位"))?;
    let amount = big(&seat, seat_col::AMOUNT)?;
    let token = a1::order::hex_of(&seat.get(seat_col::TOKEN).ok_or_else(|| why("E_DISPUTE_READ", "seatOf 缺 token"))?.addr().map_err(a1w)?);
    let earns = phase == 2 && state == Some(seat_col::STATE_SEATED);
    let (premium, deposit, lf) = (big(&st, col::PREMIUM)?, big(&st, col::DEPOSIT)?, big(&st, col::LF_HELD)?);
    let [buyer_paid, _seller_a, judge_paid, to_fund, _] = split(w, &amount, 10_000, &premium, &deposit, &lf, earns, false, 0)?;
    let stray = eravon_watch::poll::stray(w, &o.instance, &token, &st, &amount)?;
    Ok(Refunds::Yes(Box::new(Card {
        amount,
        accepted,
        earns,
        judge_fee: judge_paid,
        to_buyer: buyer_paid.overflowing_add(&stray).0,
        bond_back: to_fund,
        lf_back: lf,
        stray,
        phase,
    })))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Received {
    pub buyer: U256,
    pub seller: U256,
    pub judge: U256,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settling {
    pub due: Due,
    pub received: Option<Received>,
}

fn received(due: &Due, amount: &U256, deposit: &U256, lf_held: &U256, stray: &U256) -> Option<Received> {
    let zero = U256::ZERO;
    let (to_buyer, to_seller, standby, ruling) = match due {
        Due::Seat(o) => {
            let share = |i: usize| o.shares.get(i).map_or(zero, U256::from_be);
            (share(0), share(1), U256::from_be(&o.standby_fee), U256::from_be(&o.ruling_fee))
        }
        Due::Resigned => (zero, *amount, zero, zero),
        Due::Draw => (*amount, zero, zero, zero),
        Due::No | Due::Past => return None,
    };
    if to_buyer.is_zero() && to_seller.is_zero() {
        return None;
    }
    let sum = |a: &U256, b: &U256| a.overflowing_add(b).0;
    let less = |a: &U256, b: &U256| if a.cmp_u(b) == core::cmp::Ordering::Less { zero } else { a.overflowing_sub(b).0 };
    Some(Received { buyer: sum(&sum(&to_buyer, &less(lf_held, &ruling)), stray), seller: sum(&to_seller, &less(deposit, &standby)), judge: sum(&standby, &ruling) })
}

pub fn settling(w: &Wire<'_>, instance: &str, token: &str, amount: &U256, due: Due) -> Result<Settling, Why> {
    if !due.ran_out() {
        return Ok(Settling { due, received: None });
    }
    let st = status(w, instance)?;
    let stray = eravon_watch::poll::stray(w, instance, token, &st, amount)?;
    let received = received(&due, amount, &big(&st, col::DEPOSIT)?, &big(&st, col::LF_HELD)?, &stray);
    Ok(Settling { due, received })
}

pub const CLAIMED: u64 = 2;

pub fn dispute_open(w: &Wire<'_>, instance: &str, case_id: &str) -> Result<(), Why> {
    let v = crate::view::case_now(w, instance, case_id)?;
    let now = a1::precheck::chain_now(w.t, w.table).map_err(a1w)?;
    if v.phase != CLAIMED || now > v.window_end {
        return Err(why("E_DISPUTE_WINDOW", format!("申请退款只在待确认期内(已申报交付、T2 至 {} 前);现在阶段 {},链上时刻 {now}", v.window_end, v.phase)));
    }
    Ok(())
}

pub fn refund(w: &Wire<'_>, o: &Order, post: &mut dyn Post) -> Result<String, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    a1::chain::code_matches(w.t, w.table, &o.instance, w.logic, a1::chain::CaseOf::Text(&o.case_id)).map_err(a1w)?;
    post.post(&a1::call::Action::Refund.call(&o.instance).map_err(a1w)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_lapsed_deadline_pays_each_side_counts_the_fee_and_deposit_that_come_back() {
        let n = U256::from_u64;
        let seat = |buyer: u64, seller: u64, standby: u64| Due::Seat(a1::chain::Outcome { state: 5, shares: vec![n(buyer).to_be(), n(seller).to_be()], standby_fee: n(standby).to_be(), ruling_fee: n(0).to_be(), ruling_fee_from: Vec::new() });
        let (amount, deposit) = (n(100), n(6));
        let got = |d: &Due, lf_held: u64, stray: u64| received(d, &amount, &deposit, &n(lf_held), &n(stray)).map(|r| (r.buyer.to_dec(), r.seller.to_dec(), r.judge.to_dec()));
        let is = |b: &str, s: &str, j: &str| Some((b.to_string(), s.to_string(), j.to_string()));
        assert_eq!(got(&seat(100, 0, 0), 0, 0), is("100", "6", "0"), "delivery overdue: the whole deposit goes back to the seller");
        assert_eq!(got(&seat(0, 100, 1), 0, 0), is("0", "105", "1"), "confirmation lapsed under a seated judge");
        assert_eq!(got(&seat(0, 100, 0), 5, 2), is("7", "106", "0"), "victim: a seller told 100 and a buyer told 0 where 106 and 7 are paid, the judge having let the ruling lapse");
        assert_eq!(got(&Due::Resigned, 0, 3), is("3", "106", "0"), "the judge resigned: the deposit comes back whole");
        assert_eq!(got(&Due::Draw, 0, 0), is("100", "6", "0"), "nobody drew a judge in time");
        assert_eq!(got(&seat(0, 0, 0), 0, 0), None, "victim: one shown three zeros while the guild is only drawing the next judge and nothing is paid");
        assert_eq!((got(&Due::No, 0, 0), got(&Due::Past, 0, 0)), (None, None));
    }

    #[test]
    fn no_refund_while_a_dispute_is_ruled_inside_t3() {
        assert!(!refundable(3, Some(seat_col::STATE_RULING), 100, 100), "T3 未满不给退款键");
        assert!(refundable(3, Some(seat_col::STATE_RULING), 100, 101), "T3 过后照退");
        assert!(refundable(1, Some(seat_col::STATE_SEATED), 100, 50));
        assert!(refundable(2, None, 0, 50));
        assert!(!refundable(4, None, 0, 50) && !refundable(0, None, 0, 50));
    }
}
