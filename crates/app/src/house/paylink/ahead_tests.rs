
#[cfg(test)]
pub(crate) mod tests {
    use super::super::*;
    use crate::house::ahead::{Fuel, Swaps, STAGE_SWAPPED};
    use eravon_terms::u256::U256;
    use std::cell::{Cell, RefCell};
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

    const WHO: &str = "0x00000000000000000000000000000000000000d1";

    struct Till {
        looks: RefCell<Vec<Result<bool, Said>>>,
        held: Cell<bool>,
        log: RefCell<Vec<String>>,
    }

    impl Till {
        fn new(looks: Vec<Result<bool, Said>>) -> Till {
            Till { looks: RefCell::new(looks), held: Cell::new(false), log: RefCell::new(Vec::new()) }
        }

        fn wrote(&self, x: &str) {
            self.log.borrow_mut().push(x.to_string());
        }
    }

    impl Swaps for Till {
        fn begin(&self, _: &Fuel, kind: &str, body: Out) -> Result<String, Said> {
            self.wrote(&format!("swap {kind}"));
            assert!(String::from_utf8_lossy(&eravon_literals::json::write(&body)).contains(WHO), "the record names who was picked");
            Ok("f1".into())
        }

        fn turn(&self, _: &str) -> Result<bool, Said> {
            self.looks.borrow_mut().remove(0)
        }

        fn nap(&self) {
            self.wrote("nap");
        }

        fn hand(&self, _: &str) -> Result<bool, Said> {
            Ok(!self.held.replace(true))
        }

        fn done(&self, _: &str) {
            self.wrote("done");
        }
    }

    pub(crate) fn page() -> PayLink {
        let mut o = super::super::reread_tests::opened();
        let mut c = super::super::cand_why::hidden("", "");
        c.choosable = true;
        c.address = WHO.into();
        o.cands = vec![c];
        let u = U256::from_u64;
        let offer = eravon_wallet::gasless::Offer { chain: 8453, sell: u(1_000_000), buy: u(9), least: u(8), fee: u(1), cap: u(3), valid_to: 9 };
        let fuel = Fuel { chain: 8453, on: true, typed: None, need: u(5), have: u(0), path: u(8), want: u(8), goods: u(10), usdc: u(2_000_000), deposit: None, got: Ok(offer) };
        PayLink { link: "eravon://open?e=AAAA".into(), opened_for: "eravon://open?e=AAAA".into(), opened: Some(Ok(o)), pick: Some(0), payout: "0x00000000000000000000000000000000000000c1".into(), count: 1, fuel: Some(fuel), ..PayLink::default() }
    }

    fn view(stop: &'static str) -> PaidView {
        PaidView { buyer_key: String::new(), bumped: false, instance: "0xb1".into(), case_id: String::new(), id: String::new(), stop, pay_tx: String::new(), open_tx: String::new(), short_address: String::new(), gap: String::new(), decimals: None, stale: None, chain: 8453, receipt: String::new(), funded: stop == "opened" }
    }

    fn press(pl: &mut PayLink, till: &Till, flow: Option<&str>, stops: &[&'static str]) -> u64 {
        let stage = AtomicU64::new(0);
        let n = Cell::new(0);
        pl.pay_ahead(till, flow.map(str::to_string), &stage, 0, &mut |pl| {
            let stop = stops[n.get()];
            n.set(n.get() + 1);
            till.wrote(&format!("pay {stop}"));
            pl.paid = Some(Ok(view(stop)));
        });
        stage.load(SeqCst)
    }

    #[test]
    fn one_press_swaps_once_and_pays_once() {
        let (mut pl, till) = (page(), Till::new(vec![Ok(false), Ok(true)]));
        let stage = press(&mut pl, &till, None, &["feeShort", "opened"]);
        assert_eq!(*till.log.borrow(), ["pay feeShort", "swap pay", "nap", "pay opened", "done"]);
        assert_eq!(stage, STAGE_SWAPPED);
        assert!(matches!(&pl.paid, Some(Ok(p)) if p.stop == "opened"));
    }

    #[test]
    fn a_key_with_enough_eth_never_swaps_and_one_whose_order_is_refused_for_another_reason_neither() {
        for stop in ["opened", "stale", "revoked", "short", "depositShort"] {
            let (mut pl, till) = (page(), Till::new(vec![]));
            press(&mut pl, &till, None, &[stop]);
            assert_eq!(*till.log.borrow(), [format!("pay {stop}")], "victim: a buyer whose USDC is swapped for an order that cannot be paid");
        }
    }

    #[test]
    fn a_card_that_is_switched_off_or_does_not_add_up_signs_no_swap() {
        for change in [|f: &mut Fuel| f.on = false, |f: &mut Fuel| f.usdc = U256::from_u64(1_000_005), |f: &mut Fuel| f.got = Err(Said::bad("E_GL_LOW", ""))] {
            let (mut pl, till) = (page(), Till::new(vec![]));
            change(pl.fuel.as_mut().expect("a card"));
            press(&mut pl, &till, None, &["feeShort"]);
            assert_eq!(*till.log.borrow(), ["pay feeShort"]);
        }
    }

    #[test]
    fn a_swap_that_lapses_is_refused_or_is_cut_short_by_the_lock_pays_nothing() {
        use eravon_wallet::ahead::{E_AHEAD_EXPIRED, E_AHEAD_STOPPED};
        for name in [E_AHEAD_EXPIRED, E_AHEAD_STOPPED, eravon_wallet::gasless::E_GL_REFUSED] {
            let (mut pl, till) = (page(), Till::new(vec![Ok(false), Err(Said::bad(name, ""))]));
            press(&mut pl, &till, None, &["feeShort"]);
            assert_eq!(*till.log.borrow(), ["pay feeShort", "swap pay", "nap"], "{name}");
            assert!(matches!(&pl.paid, Some(Err(e)) if e.name == name), "the page says why");
        }
    }

    #[test]
    fn a_page_opened_again_after_the_fill_goes_on_from_the_record_and_only_once() {
        let (mut pl, till) = (page(), Till::new(vec![Ok(true), Ok(true)]));
        press(&mut pl, &till, Some("f1"), &["opened"]);
        assert_eq!(*till.log.borrow(), ["pay opened", "done"], "victim: a buyer whose app was closed after the fill and who swaps a second time");
        press(&mut pl, &till, Some("f1"), &["opened"]);
        assert_eq!(till.log.borrow().len(), 2, "victim: a buyer who pays twice for one press");
    }

    #[test]
    fn a_payment_gone_on_with_keeps_what_the_link_and_the_switch_said_when_it_was_pressed() {
        use eravon_cli::deskops::buyerpage::Ship;
        for said in [None, Some(Ship { wanted: true, auto: true }), Some(Ship { wanted: true, auto: false }), Some(Ship { wanted: false, auto: false })] {
            let pl = PayLink { ship: said.map(|s| s.wanted), ship_now: said, ..page() };
            let body = String::from_utf8(eravon_literals::json::write(&pl.errand(0).expect("a record"))).expect("text");
            let mut later = page();
            assert!(later.takes_errand(&body, 0));
            assert_eq!((later.ship, later.ship_now), (said.map(|s| s.wanted), said), "victim: a buyer told at payment that the address goes by itself, whose order after the swap no longer knows it");
        }
    }

    #[test]
    fn the_record_goes_on_only_for_the_same_goods_at_the_same_price() {
        let mut pl = page();
        let body = String::from_utf8(eravon_literals::json::write(&pl.errand(0).expect("a record"))).expect("text");
        pl.pick = None;
        assert!(pl.takes_errand(&body, 0) && pl.pick == Some(0));
        let mut dearer = page();
        if let Some(Ok(o)) = dearer.opened.as_mut() {
            o.amount = "99".into();
        }
        assert!(!dearer.takes_errand(&body, 0), "victim: a buyer who comes back to a dearer version and pays it unasked");
        let mut gone = page();
        if let Some(Ok(o)) = gone.opened.as_mut() {
            o.cands[0].choosable = false;
        }
        assert!(!gone.takes_errand(&body, 0), "the judge can no longer be picked");
        let mut with = page();
        with.held = vec![("goods", "x".into())];
        let body = String::from_utf8(eravon_literals::json::write(&with.errand(0).expect("a record"))).expect("text");
        assert!(!page().takes_errand(&body, 0), "an attachment read into the page is not kept: the buyer confirms again");
    }
}
