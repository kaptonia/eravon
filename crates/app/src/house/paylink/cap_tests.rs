
#[cfg(test)]
mod tests {
    use super::super::by_link::{ByLink, Till};
    use super::super::*;
    use eravon_cli::deskops::launch::E_COUNT_FORM;
    use eravon_cli::deskport::{E_PAY_COUNT_MAX, E_PAY_COUNT_STAGED};
    use eravon_literals::json::Out;

    const MOST: u64 = eravon_literals::literals::COUNT_MAX;

    fn opened(text: &str) -> PayLink {
        let mut p = PayLink::default();
        p.open_link(text, "", "", &[], 0);
        p
    }

    fn placed(k: u64) -> PaidView {
        PaidView { buyer_key: String::new(), bumped: false, instance: format!("0x{k:040x}"), case_id: String::new(), id: String::new(), stop: "opened", pay_tx: format!("0xa{k}"), open_tx: String::new(), short_address: String::new(), gap: String::new(), decimals: None, stale: None, chain: 1, receipt: String::new(), funded: true }
    }

    #[test]
    fn a_page_opened_from_a_link_with_no_limit_is_as_it_was() {
        for text in ["eravon://open?e=AAAA", "eravon://launch?e=AAAA", "eravon://launch?e=AAAA&n=4"] {
            let mut p = opened(text);
            assert_eq!((p.cap, p.count_top(), p.count_bad), (None, MOST, false), "{text}");
            assert_eq!(p.set_count(MOST, 0), Ok(MOST), "{text}");
            assert_eq!(p.set_count(MOST + 1, 0), Err(E_COUNT_FORM), "{text}");
        }
    }

    #[test]
    fn the_quantity_stops_at_the_limit_the_link_carries() {
        let mut p = opened("eravon://launch?e=AAAA&max=2");
        assert_eq!((p.link.as_str(), p.count_now(), p.count_top()), ("eravon://open?e=AAAA", 1, 2), "the payment link inside is the plain one");
        assert_eq!(p.set_count(2, 0), Ok(2));
        assert_eq!((p.set_count(3, 0), p.count_now()), (Err(E_PAY_COUNT_MAX), 2), "victim: a buyer who pays for a second seat the shop never opens");
        p.open_link("eravon://open?e=AAAA", "", "", &[], 0);
        assert_eq!((p.cap, p.count_now()), (Some(2), 2), "the page read again keeps its limit");
        p.open_link("eravon://open?e=BBBB", "", "", &[], 0);
        assert_eq!((p.cap, p.count_now()), (None, 1), "another product does not take it over");
        let p = opened("eravon://launch?e=AAAA&n=2&max=2");
        assert_eq!((p.count_now(), p.count_bad), (2, false));
    }

    #[test]
    fn a_quantity_past_the_limit_and_a_limit_that_does_not_read_are_said_and_one_is_taken() {
        let p = opened("eravon://launch?e=AAAA&n=3&max=2");
        assert_eq!((p.count_now(), p.count_bad, p.count_top()), (1, true, 2), "as a quantity out of range is");
        for bad in ["&max=", "&max=0", "&max=11", "&max=02", "&max=two", "&max=2&max=2"] {
            let p = opened(&format!("eravon://launch?e=AAAA{bad}"));
            assert_eq!((p.count_now(), p.count_bad, p.count_top()), (1, true, 1), "victim: a buyer whose shop meant one each and mistyped it: {bad}");
        }
    }

    #[test]
    fn what_is_placed_and_what_is_left_together_stay_within_the_limit() {
        let mut p = PayLink { cap: Some(3), batch: Some(Batch { n: 3, rows: vec![placed(1), placed(2)], stopped: Some(Said::bad("stopped", "x")), short: None, stopping: false }), ..PayLink::default() };
        assert_eq!((p.count_now(), p.count_top()), (1, 1));
        assert_eq!(p.set_count(2, 0), Err(E_PAY_COUNT_MAX), "victim: one who goes on with a stopped batch and ends past the limit");
        assert_eq!(p.set_count(1, 0), Ok(1));
    }

    fn asked(cap: Option<u64>, count: u64, company: bool) -> Result<Vec<(&'static str, Out)>, eravon_cli::fault::Fault> {
        let x = eravon_terms::u256::U256::from_u64;
        let till = Till {
            open: &|pl| {
                let mut o = super::super::reread_tests::opened();
                let mut c = super::super::cand_why::hidden("", "");
                c.choosable = true;
                o.cands = vec![c];
                pl.link = "eravon://open?e=AAAA".into();
                pl.opened_for = pl.link.clone();
                pl.opened = Some(Ok(o));
                pl.cap = cap;
                pl.company_on = company;
            },
            afford: &|_, n| Ok((eravon_pay::pay::Afford { each: x(5), have: x(50), decimals: Some(6), fee_each: x(1), native: x(9), later_each: k2::u256::U256::ZERO, by_token: n, by_fee: n }, 1, "0xc0".into())),
            pay: &|_| panic!("only a price is asked"),
        };
        let link = super::super::by_link::tests::link();
        let q = ByLink { candidate: None, payout: Some("0x00000000000000000000000000000000000000aa".into()), count, send: false, registries: Vec::new(), now: 0, held_back: None, link };
        match PayLink::default().asked_by_link(&q, &till)? {
            Out::O(m) => Ok(m),
            other => panic!("{other:?}"),
        }
    }

    fn picked(candidate: Option<&str>, held: Option<OldOrder>) -> Result<(Vec<(&'static str, Out)>, Option<usize>), eravon_cli::fault::Fault> {
        picked_from(candidate, held, None)
    }

    fn picked_from(candidate: Option<&str>, held: Option<OldOrder>, back: Option<super::super::Back>) -> Result<(Vec<(&'static str, Out)>, Option<usize>), eravon_cli::fault::Fault> {
        let x = eravon_terms::u256::U256::from_u64;
        let till = Till {
            open: &|pl| {
                let mut o = super::super::reread_tests::opened();
                let (mut a, mut b) = (super::super::cand_why::hidden("", ""), super::super::cand_why::hidden("", ""));
                (a.n, a.choosable, b.n) = (0, true, 1);
                o.cands = vec![a, b];
                pl.link = "eravon://open?e=AAAA".into();
                pl.opened_for = pl.link.clone();
                pl.opened = Some(Ok(o));
                pl.old_held = held.clone();
                pl.back = back.clone().map(|to| super::super::BackSlot { link: pl.link.clone(), to: Ok(to) });
                pl.pick_alone();
            },
            afford: &|_, n| Ok((eravon_pay::pay::Afford { each: x(5), have: x(50), decimals: Some(6), fee_each: x(1), native: x(9), later_each: k2::u256::U256::ZERO, by_token: n, by_fee: n }, 1, "0xc0".into())),
            pay: &|_| panic!("only a price is asked"),
        };
        let q = ByLink { candidate: candidate.map(str::to_string), payout: None, count: 1, send: false, registries: Vec::new(), now: 0, held_back: None, link: super::super::by_link::tests::link() };
        let mut pl = PayLink::default();
        match pl.asked_by_link(&q, &till)? {
            Out::O(m) => Ok((m, pl.pick)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_candidate_named_and_not_to_be_chosen_is_refused_and_no_other_takes_its_place() {
        assert_eq!(picked(None, None).expect("the one that can be chosen").1, Some(0));
        assert_eq!(picked(Some("0"), None).expect("named").1, Some(0));
        for n in ["1", "7"] {
            match picked(Some(n), None) {
                Err(eravon_cli::fault::Fault::Down { layer: "P3", token, .. }) => assert_eq!(token, "E_P3_NO_CANDIDATE"),
                other => panic!("victim: a buyer who names one judge and has the order signed under another: {other:?}"),
            }
        }
    }

    #[test]
    fn a_link_that_asks_for_the_receipt_back_is_answered_that_the_command_line_sends_none() {
        let said = |back: Option<super::super::Back>| picked_from(None, None, back).expect("a price").0.iter().any(|(k, _)| *k == "backNotFollowed");
        assert!(!said(None));
        assert!(said(Some(super::super::Back { url: "https://shop.example/r".into(), shown: "shop.example".into() })), "victim: a shop's script that waits at its return address for a receipt nobody sends");
    }

    #[test]
    fn an_order_of_the_same_link_paid_and_not_opened_is_named_before_another_is_paid() {
        let held = OldOrder { number: "ETH-1".into(), instance: "0x00000000000000000000000000000000000000b1".into(), full: true, former_link: false };
        let named = |m: &[(&'static str, Out)]| m.iter().find(|(k, _)| *k == "unopened").map(|(_, v)| v.clone());
        assert!(named(&picked(None, None).expect("a price").0).is_none());
        match named(&picked(None, Some(held.clone())).expect("a price").0) {
            Some(Out::O(m)) => assert!(m.iter().any(|(k, v)| *k == "instance" && matches!(v, Out::S(i) if *i == held.instance)), "{m:?}"),
            other => panic!("victim: a script that runs a payment again after its case did not open, and pays twice: {other:?}"),
        }
    }

    fn number(m: &[(&'static str, Out)], k: &str) -> u64 {
        m.iter().find_map(|(x, v)| if let (true, Out::N(n)) = (*x == k, v) { Some(*n) } else { None }).expect("a number")
    }

    #[test]
    fn the_command_refuses_a_count_past_the_limit_by_its_own_name_and_says_the_limit() {
        let ok = asked(Some(2), 2, false).expect("two are allowed");
        assert_eq!((number(&ok, "count"), number(&ok, "countMax")), (2, 2));
        assert_eq!(number(&asked(None, 3, false).expect("no limit given"), "countMax"), MOST);
        match asked(Some(2), 3, false) {
            Err(eravon_cli::fault::Fault::Down { layer: "P3", token, why }) => assert!(token == E_PAY_COUNT_MAX && why.contains("at most 2"), "{token} {why}"),
            other => panic!("victim: a script that pays for more than the seller takes at once: {other:?}"),
        }
        assert_eq!(number(&asked(Some(5), 1, true).expect("one"), "countMax"), 1, "one at a time is the smaller");
        assert!(matches!(asked(Some(5), 2, true), Err(eravon_cli::fault::Fault::Down { token, .. }) if token == E_PAY_COUNT_STAGED));
    }
}
