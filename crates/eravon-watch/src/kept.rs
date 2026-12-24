use eravon_terms::u256::U256;

use crate::order::{self, Order, State};
use crate::{Why, Wire};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub id: String,
    pub instance: String,
    pub chain: u64,
    pub token: String,
    pub deposit: Result<U256, Why>,
}

pub fn paid_unopened(o: &Order, now: u64) -> bool {
    let until = if o.open_by == 0 { o.expiry } else { o.expiry.min(o.open_by) };
    matches!(o.state, State::Ready | State::PendingConsent | State::PriceStale | State::DepositShort | State::Blocked | State::AwaitPrev) && until >= now
}

pub fn row(o: &Order, chain: u64, deposit: Result<U256, Why>) -> Option<Kept> {
    let kept = |deposit| Kept { id: o.id.clone(), instance: o.instance.to_ascii_lowercase(), chain, token: o.token.to_ascii_lowercase(), deposit };
    match deposit {
        Ok(d) => (!d.is_zero()).then(|| kept(Ok(d))),
        Err(e) => crate::act::unread(&e.0).then(|| kept(Err(e))),
    }
}

pub fn from_key(data: &str, me: &str, fund: &str, chain: u64, now: u64, w: &Wire<'_>) -> Result<Vec<Kept>, Why> {
    let mut out = Vec::new();
    for o in order::all(data, me)?.into_iter().filter(|o| paid_unopened(o, now)) {
        if crate::poll::order_chain(data, me, &o) != chain {
            continue;
        }
        let d = match crate::poll::deal(data, me, &o, w) {
            Ok(d) => d,
            Err(_) => continue,
        };
        if !d.o.offer.seller_fund.eq_ignore_ascii_case(fund) {
            continue;
        }
        let deposit = eravon_chain::recall::outside(|| crate::act::priced(w, &d.o)).map(|p| p.deposit).map_err(|r| crate::act::why_of(&r));
        out.extend(row(&o, chain, deposit));
    }
    Ok(out)
}

pub fn sum(rows: &[Kept], token: &str) -> Result<U256, Why> {
    rows.iter().filter(|r| r.token.eq_ignore_ascii_case(token)).try_fold(U256::ZERO, |a, r| r.deposit.clone().map(|d| a.overflowing_add(&d).0))
}

pub fn sums(rows: &[Kept]) -> Result<Vec<(String, U256)>, Why> {
    let mut out: Vec<(String, U256)> = Vec::new();
    for r in rows {
        if !out.iter().any(|(t, _)| *t == r.token) {
            out.push((r.token.clone(), sum(rows, &r.token)?));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(token: &str, deposit: Result<u64, &str>) -> Kept {
        Kept { id: "o".into(), instance: String::new(), chain: 1, token: token.into(), deposit: deposit.map(U256::from_u64).map_err(|n| (n.to_string(), String::new())) }
    }

    #[test]
    fn what_paid_orders_need_is_added_up_by_coin_and_an_unread_one_is_not_taken_as_nothing() {
        let rows = [row("0xaa", Ok(5)), row("0xbb", Ok(7)), row("0xaa", Ok(6))];
        assert_eq!(sums(&rows), Ok(vec![("0xaa".into(), U256::from_u64(11)), ("0xbb".into(), U256::from_u64(7))]));
        assert_eq!(sum(&rows, "0xCC"), Ok(U256::ZERO));
        let rows = [row("0xaa", Ok(5)), row("0xaa", Err("E_CHAIN_TRANSPORT"))];
        assert!(sum(&rows, "0xaa").is_err(), "victim: a seller who moves the deposit of a paid order away because a node did not answer");
    }

    fn order(id: &str, state: State, open_by: u64) -> Order {
        Order {
            id: id.into(),
            case_id: String::new(),
            instance: String::new(),
            buyer_key: String::new(),
            buyer_payout: String::new(),
            verdict: String::new(),
            token: String::new(),
            need: String::new(),
            open_by,
            candidate: 0,
            expiry: u64::MAX,
            state,
            balance: String::new(),
            gap: String::new(),
            note: String::new(),
            notice: String::new(),
            notice_at: 0,
            deploy_tx: String::new(),
            expire_tx: String::new(),
            source: String::new(),
            opened: 0,
            extra: Vec::new(),
        }
    }

    #[test]
    fn only_an_order_paid_and_not_opened_keeps_its_deposit_on_the_key() {
        let keeps = |state: State| paid_unopened(&order("o", state, 100), 100);
        assert!(keeps(State::Ready) && keeps(State::DepositShort) && keeps(State::PendingConsent), "the deposit leaves the key in the transaction that opens the order, so until its block it is still there");
        assert!(!keeps(State::Deployed), "victim: a seller with a case under way, whose deposit the contract already holds and who is told to leave as much again");
        assert!(!keeps(State::Awaiting) && !keeps(State::Expired) && !keeps(State::Cancelled));
        assert!(!paid_unopened(&order("o", State::Ready, 99), 100), "past its day it can no longer be opened");
        let mut sent = order("o", State::Ready, 100);
        sent.deploy_tx = "0x01".into();
        assert!(paid_unopened(&sent, 100), "an opening sent and not yet in a block still needs its deposit");
        let d = |n: u64| super::row(&sent, 1, Ok(U256::from_u64(n)));
        assert_eq!((d(6).map(|k| k.deposit), d(0)), (Some(Ok(U256::from_u64(6))), None));
        let why = |n: &str| super::row(&sent, 1, Err((n.to_string(), String::new()))).is_some();
        assert!(why("E_CHAIN_TRANSPORT") && !why("E_A1_PRECHECK"), "an unread one is kept as unread, one that can never open is not kept");
    }
}
