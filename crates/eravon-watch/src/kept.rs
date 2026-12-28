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

pub type Needed = Result<(eravon_standard::precheck::Priced, Option<&'static str>), eravon_cands::act::Refused>;

fn for_now(r: &eravon_cands::act::Refused) -> bool {
    r.gate == crate::act::GATE_READ || crate::act::unread(&r.name) || r.gate == eravon_standard::precheck::GATE_PRICE || r.name == eravon_cands::act::E_JUDGE_PAUSED || r.name == eravon_cands::judge::E_LEDGER_UNDECIDED
}

pub fn row(o: &Order, chain: u64, needed: &Needed) -> Option<Kept> {
    let kept = |deposit| Kept { id: o.id.clone(), instance: o.instance.to_ascii_lowercase(), chain, token: o.token.to_ascii_lowercase(), deposit };
    match needed {
        Ok((p, None | Some(eravon_standard::precheck::STAGE_OPEN))) => (!p.deposit.is_zero()).then(|| kept(Ok(p.deposit))),
        Ok(_) => None,
        Err(r) => for_now(r).then(|| kept(Err(crate::act::why_of(r)))),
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
        out.extend(row(&o, chain, &eravon_chain::recall::outside(|| crate::act::needed(&w.under(&d.logic), &d.o))));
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
        let zero = U256::ZERO;
        let needs = |n: u64, stage: Option<&'static str>| super::row(&sent, 1, &Ok((eravon_standard::precheck::Priced { premium: zero, lf: zero, deposit: U256::from_u64(n), fund_unbound: false }, stage)));
        assert_eq!((needs(6, None).map(|k| k.deposit), needs(0, None)), (Some(Ok(U256::from_u64(6))), None));
        assert_eq!(needs(6, Some("StageOpen")).map(|k| k.deposit), Some(Ok(U256::from_u64(6))), "victim: a seller in installments who moves away the deposit of the next one, paid and waiting for the one before");
        assert_eq!(needs(6, Some("BadPrev")), None, "one that can never open is not kept");
        let why = |gate: &'static str, name: &str| super::row(&sent, 1, &Err(eravon_cands::act::Refused { gate, name: name.to_string(), why: String::new() })).map(|k| k.deposit.is_err());
        for (gate, name) in [("chain", "E_CHAIN_TRANSPORT"), ("chain", "E_CANDS_UNREACHABLE"), ("chain", "E_CANDS_UNVERIFIED"), ("chain", "E_A1_ABI"), ("chain", "E_CHAIN_EXECUTION"), ("standard", "E_CHAIN_ENDPOINT"), ("ledger", "E_CHAIN_LOG_INDEX"), ("guild", "E_POOL_BOOK_UNREAD")] {
            assert_eq!(why(gate, name), Some(true), "victim: a seller whose node leaves a question unanswered and whose paid order is then taken to need no deposit: {gate} {name}");
        }
        for (gate, name) in [("price", "E_A1_PRECHECK"), ("judge", "E_ACT_JUDGE_PAUSED"), ("ledger", "E_ACT_LEDGER_UNDECIDED")] {
            assert_eq!(why(gate, name), Some(true), "victim: a seller whose paid order waits for a price or a judge and whose deposit is moved away meanwhile: {name}");
        }
        for (gate, name) in [("terms", "E_A1_PRECHECK"), ("judge", "E_ACT_JUDGE_AMANAH"), ("standard", "E_ACT_STANDARD_LOGIC")] {
            assert_eq!(why(gate, name), None, "one that can never open is not kept: {name}");
        }
    }
}
