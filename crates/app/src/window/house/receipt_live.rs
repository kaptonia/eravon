#[cfg(test)]
mod tests {
    use crate::window::house::web_live::tests::{home_with, on_a_chain, painted, st, standing, Keys};
    use crate::house::action::Action;
    use crate::house::i18n::{filln, t, Key};
    use crate::house::orders::{self, Orders};
    use crate::house::post::bench_chain::stub::Stub;
    use crate::house::receipt_link::stand::STAND;
    use crate::house::receipt_link::{self as r, End};
    use crate::house::shell::Seat;
    use crate::shell::Shell;
    use crate::window::house::windrive::WinDrive;
    use eravon_store::record::Kind;
    use eravon_watch::look::{Look, Opening};
    use eravon_watch::order::{self, State};

    const NOW: u64 = 1_765_000_000;

    fn alone(name: &str) -> bool {
        let flag = "ERAVON_RECEIPT_LIVE";
        if std::env::var(flag).is_ok_and(|v| v == name) {
            return true;
        }
        let me = std::env::current_exe().expect("this test binary");
        let out = std::process::Command::new(me).args([format!("window::house::receipt_live::tests::{name}"), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, name).output().expect("the child runs");
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        false
    }

    struct Bench {
        root: std::path::PathBuf,
        data: String,
        me: String,
        k: Keys,
        chain: Stub,
    }

    impl Bench {
        fn new(tag: &str, sellers: usize) -> (Bench, Shell) {
            let (root, mut sh, k) = home_with(&format!("receipt-{tag}"), sellers);
            let data = standing(&mut sh, &k.seller);
            let chain = on_a_chain(&root, &k);
            let me = crate::house::shell::current_key(&data, Seat::Seller).expect("a seller");
            (Bench { root, data, me, k, chain }, sh)
        }

        fn goods(&self, seller: &str, nonce: u64) -> String {
            self.goods_in(seller, seller, nonce)
        }

        fn goods_in(&self, owner: &str, seller: &str, nonce: u64) -> String {
            let ladder = vec![("驳回".to_string(), 0), ("全额退款".to_string(), 10_000)];
            let judges = vec![eravon_goods::resolve::JudgeEl { judge: "0x00000000000000000000000000000000000000b1".into(), amanah_hash: format!("0x{}", "11".repeat(32)), quote: "0x0102".into(), source: None }];
            let g = eravon_goods::terms::generate(&eravon_goods::terms::Parts {
                chain_id: 1,
                name: &format!("海报 {nonce}"),
                description: "一张 A2 海报",
                delivery_note: "PNG 一份",
                goods_private: false,
                delivery_private: false,
                seller_key: seller,
                seller_payout: seller,
                seller_fund: seller,
                token: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
                amount: "25000000",
                t1_secs: 86_400,
                t2_secs: 3_600,
                open_window: 7_200,
                buyer_may_open: false,
                ladder: &ladder,
                judges: &judges,
                guilds: &[],
                nonce,
                expiry: NOW + 900_000,
                series: None,
            });
            let listing = eravon_goods::link::listing(&g.bytes, &[String::new()], &[]).expect("a listing");
            let hash = eravon_link::listing::listing(&listing).expect("it reads").terms_hash;
            let s = eravon_vault::store::open_write(&self.data, "t", NOW).expect("writable");
            let f = |k: &str, v: &str| (k.to_string(), v.to_string());
            let id = format!("p{nonce}");
            s.put(owner, Kind::TermsDocument, &format!("terms-{id}-v1"), &[f("termsHash", &hash)], &[(eravon_goods::goods::PART_TERMS.into(), g.bytes)], NOW).expect("the terms");
            s.put(owner, Kind::Payload, &eravon_goods::goods::listing_id(&id, 1), &[f("decimals", "6"), f("expiry", &(NOW + 900_000).to_string()), f("version", "1")], &[(eravon_goods::goods::PART_LISTING.into(), listing)], NOW).expect("the listing");
            hash
        }

        fn receipt(&self, hash: &str, open_by: u64) -> Vec<u8> {
            let (b, p) = (&self.k.buyer, &self.k.other);
            let text = format!(r#"{{"buyerKey":"{b}","buyerPayout":"{p}","candidate":0,"openBy":{open_by},"prev":"0x{}","sig":"","termsHash":"{hash}","v":"eravon.receipt/1"}}"#, "0".repeat(40));
            eravon_galeed::canon::canonical(&eravon_galeed::canon::read_open(text.as_bytes()).expect("json")).expect("canonical")
        }

        fn weighed(&self, receipt: &[u8]) -> eravon_watch::paste::Weighed {
            eravon_watch::paste::weigh_receipt(&self.data, &self.me, receipt, &|_| None).expect("weighed")
        }

        fn records(&self) -> Vec<order::Order> {
            order::all(&self.data, &self.me).expect("the orders")
        }

        fn period(&self, sh: &Shell) {
            let key = orders::Key::of(&sh.desk.session, &self.me);
            assert!(key.is_open());
            let _ = orders::period_round(&self.data, &self.me, NOW, &key, &Orders::default());
        }

        fn can(&self, instance: &str) {
            let look = Look { state: State::Ready, gap: String::new(), note: String::new(), flying: false, paid: true, opening: Some(opening(instance)) };
            STAND.lock().unwrap().looks.push((instance.to_string(), look));
        }

        fn opens(&self, instance: &str, got: Result<(), (&str, &str)>) {
            STAND.lock().unwrap().opens.push((instance.to_string(), got.map_err(|(n, d)| (n.to_string(), d.to_string()))));
        }
    }

    fn asked() -> Vec<String> {
        STAND.lock().unwrap().asked.clone()
    }

    fn opening(instance: &str) -> Opening {
        let call = |to: &str| eravon_standard::call::Call { to: to.to_string(), data: vec![1, 2, 3, 4] };
        Opening { deposit: eravon_terms::u256::U256::from_u64(3_000_000), deploy: Some(call(eravon_literals::constants::PUBLIC_DEPLOYER)), init: call(instance), work: 1_000_000 }
    }

    fn link(all: &[Vec<u8>]) -> String {
        let r = match all {
            [one] => eravon_link::transport::encode_receipt(one),
            all => eravon_cli::deskops::batch::encode(all).expect("a batch"),
        };
        format!("eravon://receipt?r={r}")
    }

    fn until(d: &mut WinDrive, what: &str, done: impl Fn(&Shell) -> bool) -> String {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !done(d.shell_mut()) {
            if std::time::Instant::now() >= end {
                let sh = d.shell_mut();
                let at = format!("covered {} card {:?} seller {:?} waiting {} flying {:?} toast {:?}", sh.covered(), sh.desk.receipt.as_ref().map(|c| (c.me.clone(), c.rows.as_ref().map(Vec::len), c.others.len(), c.read_at)), crate::house::shell::current_key(&sh.desk.data, Seat::Seller), sh.desk.pending_url.len(), sh.tasks.flying(), sh.desk.sh.toasts.last());
                panic!("{what}: {at}: {}", d.texts());
            }
            d.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        painted(d)
    }

    fn read(sh: &Shell) -> bool {
        sh.desk.receipt.as_ref().is_some_and(|c| c.rows.as_ref().is_some_and(|r| r.iter().all(|r| r.x.is_err() || r.seen.is_some())))
    }

    fn over(sh: &Shell) -> bool {
        sh.desk.receipt.as_ref().is_some_and(|c| c.done)
    }

    fn press(d: &mut WinDrive, v: &str) {
        d.step(Action::OpenAsk, &st(&[("v", v)])).expect("pressed");
    }

    fn window(sh: Shell) -> WinDrive {
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.size = eravon_ui::egui::vec2(1100.0, 1900.0);
        d.frames(20);
        d
    }

    #[test]
    fn a_link_writes_nothing_and_sends_nothing_until_open_is_pressed_however_many_rounds_go_by() {
        if !alone("a_link_writes_nothing_and_sends_nothing_until_open_is_pressed_however_many_rounds_go_by") {
            return;
        }
        let (b, sh) = Bench::new("not-pressed", 0);
        let hash = b.goods(&b.me, 1);
        let one = b.receipt(&hash, NOW + 7_200);
        let at = b.weighed(&one).order.instance;
        b.chain.on(|t| t.paid = vec![(at.clone(), 25_000_000)]);
        assert!(eravon_goods::opening::auto_open_for(&b.data, &b.me, &hash).unwrap_or(eravon_payways::ways::AUTO_OPEN_DEFAULT), "open on payment is on");
        let mut d = window(sh);
        let asks = |b: &Bench| b.chain.on(|t| t.balances.iter().filter(|x| x.contains(&at[2..])).count());
        for leave in ["stays", "cancel"] {
            if leave == "stays" {
                d.shell_mut().take_url(&link(std::slice::from_ref(&one)));
            }
            let said = until(&mut d, "the card is read", read);
            for x in [t(Key::WlKindOpen), "海报 1".into(), "25".into(), t(Key::BoArrived), b.k.buyer.clone(), b.k.other.clone(), at.clone(), "以太坊主网".into()] {
                assert!(said.contains(&x), "the card says {x}: {said}");
            }
            if leave == "cancel" {
                press(&mut d, "cancel");
                assert!(d.shell_mut().desk.receipt.is_none());
            }
            let before = asks(&b);
            for _ in 0..4 {
                b.period(d.shell_mut());
                let at = {
                    let sh = d.shell_mut();
                    (sh.desk.pace_now() + sh.desk.sh.refresh_every + 1).to_string()
                };
                d.step(Action::Input, &st(&[("at", &at)])).expect("somebody is here");
                d.step(Action::Tick, &st(&[("at", &at)])).expect("the clock goes on");
                d.frames(5);
            }
            assert!(b.records().is_empty(), "victim: a seller whose case opens by itself because a website's link was clicked ({leave})");
            assert!(leave != "cancel" || asks(&b) == before, "the rounds do not know of the order");
            assert_eq!((b.chain.sent(), asked().len()), (0, 0), "{leave}");
        }
        let mut o = Orders::default();
        let key = orders::Key::of(&d.shell_mut().desk.session, &b.me);
        let ask = orders::PasteAsk { text: link(std::slice::from_ref(&one)), docs: None, id: None, opts: Default::default(), shown: true };
        o.paste(&b.data, &b.me, NOW, &ask, &key, &|_| ());
        assert_eq!(b.records().len(), 1, "pasted, the same receipt is kept: {:?}", o.said);
        let before = asks(&b);
        b.period(d.shell_mut());
        assert!(asks(&b) > before, "and the round then goes through it: the rounds above would have");
        let _ = std::fs::remove_dir_all(&b.root);
    }

    #[test]
    fn pressed_it_writes_the_order_and_opens_it_with_open_on_payment_off() {
        if !alone("pressed_it_writes_the_order_and_opens_it_with_open_on_payment_off") {
            return;
        }
        let (b, sh) = Bench::new("pressed", 0);
        eravon_payways::ways::save(&b.data, "t", NOW, &b.me, &eravon_payways::ways::Edit { auto_open: Some(false), ..Default::default() }).expect("off");
        let hash = b.goods(&b.me, 1);
        let one = b.receipt(&hash, NOW + 7_200);
        let at = b.weighed(&one).order.instance;
        b.can(&at);
        b.opens(&at, Ok(()));
        let mut d = window(sh);
        d.shell_mut().take_url(&link(std::slice::from_ref(&one)));
        let said = until(&mut d, "the card is read", read);
        let shown = r::sums(d.shell_mut().desk.receipt.as_ref().expect("a card")).expect("what it takes");
        assert!(said.contains(&shown.deposit) && shown.deposit.contains('3') && said.contains(&shown.fee) && shown.fee != t(Key::SetNotRead), "{said}");
        until(&mut d, "nothing is being read", |sh| sh.tasks.flying().is_empty());
        let (done, wait) = std::sync::mpsc::channel::<()>();
        let sh = d.shell_mut();
        let card = sh.desk.receipt.clone().expect("a card");
        sh.desk.acting = Some(Action::OpenAsk);
        assert!(sh.house_spawn(crate::task::Kind::Orders, crate::house::desk::Site::Page, crate::house::flow::Ask::Asked, move |_| {
            let _ = wait.recv();
            crate::house::landed::Landed::Receipt(Box::new(r::Got::Seen(card.turn, card.rows.clone().expect("rows"))))
        }));
        sh.desk.acting = None;
        press(&mut d, "go");
        d.frames(5);
        assert!(asked().is_empty() && b.records().is_empty(), "it waits for the reading under way");
        let _ = done.send(());
        let said = until(&mut d, "victim: a seller who presses while the card reads again and is turned away", over);
        assert!(said.contains(&t(Key::OrdersSentDeploy)) && said.contains(&t(Key::HomeGoOrder)), "{said}");
        let kept = b.records();
        assert_eq!((kept.len(), kept[0].instance.clone(), kept[0].state), (1, at.clone(), State::Deployed));
        assert_eq!(asked(), vec![at.clone()]);
        press(&mut d, "view");
        until(&mut d, "the order is gone to", |sh| sh.desk.receipt.is_none() && sh.desk.seat() == Seat::Seller && sh.desk.sh.seller.page() == Some(crate::house::seller::Page::Orders));

        let two = b.receipt(&b.goods(&b.me, 2), NOW + 7_200);
        let x = b.weighed(&two);
        b.chain.on(|t| t.paid = vec![(x.order.instance.clone(), 25_000_000)]);
        x.keep(&b.data, "t", NOW, &b.me).expect("kept");
        let key = orders::Key::of(&d.shell_mut().desk.session, &b.me);
        let got = orders::open_kept(&b.data, &b.me, NOW, &key, 1, &x.order.id).expect("gone through");
        assert!(got.order.note != eravon_watch::send::OPEN_OFF_NOTE && got.order.state != State::Awaiting, "the way it takes does not ask whether open on payment is on: {:?}", got.order.note);
        let _ = std::fs::remove_dir_all(&b.root);
    }

    #[test]
    fn of_several_the_ones_that_cannot_open_say_why_and_one_that_fails_holds_up_no_other() {
        if !alone("of_several_the_ones_that_cannot_open_say_why_and_one_that_fails_holds_up_no_other") {
            return;
        }
        let (b, sh) = Bench::new("several", 0);
        let all: Vec<Vec<u8>> = (1..=8).map(|n| b.receipt(&b.goods(&b.me, n), if n == 4 { NOW - 60 } else { NOW + 7_200 })).collect();
        let at: Vec<String> = all.iter().map(|r| b.weighed(r).order.instance).collect();
        let stands = |i: usize, state: State, note: &str| STAND.lock().unwrap().looks.push((at[i].clone(), Look { state, gap: String::new(), note: note.into(), flying: false, paid: true, opening: None }));
        b.can(&at[0]);
        b.can(&at[1]);
        stands(4, State::DepositShort, "卖家押金不足");
        stands(5, State::Ready, eravon_watch::limit::LIMIT_FULL_SAYS);
        stands(6, State::Deployed, "");
        b.can(&at[7]);
        b.opens(&at[0], Err(("E_A1_PRECHECK", "window:x")));
        b.opens(&at[1], Ok(()));
        b.opens(&at[7], Ok(()));
        let mut d = window(sh);
        d.size = eravon_ui::egui::vec2(1100.0, 6000.0);
        d.shell_mut().take_url(&link(&all));
        until(&mut d, "the card is read", read);
        let sh = d.shell_mut();
        let card = sh.desk.receipt.clone().expect("a card");
        let rows = card.rows.clone().expect("rows");
        let shown: Vec<r::Shown> = rows.iter().map(|x| r::shown(sh, &card, x, &[]).expect("shown")).collect();
        assert_eq!(rows.iter().map(r::ready).collect::<Vec<_>>(), [true, true, false, false, false, false, false, true]);
        assert_eq!((shown[2].paid, shown[2].why.clone()), (Some(false), None), "not paid: said beside the amount");
        assert_eq!(shown[3].open_by, t(Key::OrdersStateExpired));
        assert_eq!((shown[4].why.clone(), shown[5].why.clone()), (Some(t(Key::OrdersWhyDeposit)), Some(t(Key::OrdersLimitFull))));
        assert_eq!(shown[6].mark, r::Mark::Opened);
        assert!(r::sums(&card).expect("sums").deposit.contains('9'), "three orders' deposits, not eight");
        press(&mut d, "go");
        let said = until(&mut d, "it is over", over);
        let ends: Vec<Option<End>> = d.shell_mut().desk.receipt.as_ref().expect("the card stays").rows.iter().flatten().map(|r| r.end.clone()).collect();
        assert!(matches!(ends[0], Some(End::Not(_))) && ends[1] == Some(End::Opened) && ends[7] == Some(End::Opened), "victim: a buyer whose order waits because another could not be opened: {ends:?}");
        assert_eq!(ends[2..7], [None, None, None, None, None]);
        assert!(said.contains(&t(Key::ErrGateWindow)), "the one that failed says why: {said}");
        assert_eq!(asked(), vec![at[0].clone(), at[1].clone(), at[7].clone()]);
        let mut kept: Vec<String> = b.records().into_iter().map(|o| o.instance).collect();
        kept.sort();
        let mut want = asked();
        want.sort();
        assert_eq!(kept, want, "only those that were opened are written");
        let _ = std::fs::remove_dir_all(&b.root);
    }

    #[test]
    fn an_order_already_here_is_not_written_twice_and_one_on_its_way_is_not_sent_again() {
        if !alone("an_order_already_here_is_not_written_twice_and_one_on_its_way_is_not_sent_again") {
            return;
        }
        let (b, sh) = Bench::new("here", 0);
        let one = b.receipt(&b.goods(&b.me, 1), NOW + 7_200);
        let x = b.weighed(&one);
        x.keep(&b.data, "t", NOW, &b.me).expect("pasted before");
        let id = b.records()[0].id.clone();
        let at = x.order.instance.clone();
        b.can(&at);
        b.opens(&at, Ok(()));
        let mut d = window(sh);
        d.shell_mut().take_url(&link(std::slice::from_ref(&one)));
        until(&mut d, "the card is read", read);
        press(&mut d, "go");
        until(&mut d, "it is over", over);
        let kept = b.records();
        assert_eq!((kept.len(), kept[0].id.clone(), kept[0].state), (1, id, State::Deployed), "victim: a seller with two records of one order");
        press(&mut d, "cancel");

        STAND.lock().unwrap().looks.clear();
        d.shell_mut().take_url(&link(std::slice::from_ref(&one)));
        let said = until(&mut d, "the card is read", read);
        assert!(said.contains(&t(Key::OrdersSentDeploy)) && said.contains(&t(Key::HomeGoOrder)), "already opened: {said}");
        press(&mut d, "cancel");

        let two = b.receipt(&b.goods(&b.me, 2), NOW + 7_200);
        let mut y = b.weighed(&two);
        let tx = format!("0x{}", "cd".repeat(32));
        y.order.set_pending(eravon_watch::send::PENDING_INIT, &tx, &order::Broadcast { nonce: 9, max_fee: "1".into(), priority_fee: "1".into(), gas_limit: 21_000 });
        y.keep(&b.data, "t", NOW, &b.me).expect("its opening went out");
        d.shell_mut().take_url(&link(std::slice::from_ref(&two)));
        let said = until(&mut d, "the card is read", read);
        let row = d.shell_mut().desk.receipt.as_ref().and_then(|c| c.rows.clone()).expect("rows");
        assert!(!r::ready(&row[0]) && said.contains(&filln(Key::OrdersSentWaiting, &[&eravon_orders::table::short(&tx)])), "victim: a seller who opens the same case twice: {said}");
        let _ = std::fs::remove_dir_all(&b.root);
    }

    #[test]
    fn an_order_of_another_identity_or_of_none_here_is_told_apart_and_the_lock_only_delays_it() {
        if !alone("an_order_of_another_identity_or_of_none_here_is_told_apart_and_the_lock_only_delays_it") {
            return;
        }
        let (b, mut sh) = Bench::new("whose", 1);
        let other = std::iter::once(&b.k.seller).chain(&b.k.sellers).find(|a| **a != b.me).cloned().expect("another seller");
        let (mine, theirs) = (b.receipt(&b.goods(&b.me, 1), NOW + 7_200), b.receipt(&b.goods(&other, 2), NOW + 7_200));
        let u = link(std::slice::from_ref(&mine));
        sh.desk.wizard_up = Some("unlock");
        sh.take_url(&u);
        assert!(sh.desk.receipt.is_none() && sh.desk.pending_url.contains(&u), "behind the lock it waits");
        sh.desk.wizard_up = None;
        let mut d = window(sh);
        until(&mut d, "victim: a seller whose link is lost because the vault was locked", read);
        d.shell_mut().take_url(&link(std::slice::from_ref(&theirs)));
        assert_eq!(d.shell_mut().desk.pending_url.len(), 1, "a card that asks is not pushed aside");
        d.shell_mut().desk.pending_url.clear();
        press(&mut d, "cancel");

        d.shell_mut().take_url(&link(&[mine.clone(), theirs.clone()]));
        let said = until(&mut d, "the card is read", read);
        let name = d.shell_mut().desk.receipt.as_ref().expect("a card").others[0].name.clone();
        assert!(said.contains(&filln(Key::RlOthers, &["1", &name])) && said.contains("海报 1") && !said.contains("海报 2"), "{said}");
        press(&mut d, "cancel");

        d.shell_mut().take_url(&link(std::slice::from_ref(&theirs)));
        let said = until(&mut d, "it is sorted", |sh| sh.desk.receipt.as_ref().is_some_and(|c| c.rows.is_some()));
        assert!(said.contains(&filln(Key::RlOther, &[&name])) && said.contains(&t(Key::RlSwitch)), "{said}");
        assert_eq!(crate::house::shell::current_key(&b.data, Seat::Seller), Ok(b.me.clone()), "it switches nothing by itself");
        let id = d.shell_mut().desk.receipt.as_ref().expect("a card").others[0].id.clone();
        r::answer(d.shell_mut(), "switch", None).expect("the change of identity is asked for");
        let sh = d.shell_mut();
        assert!(sh.desk.receipt.is_none() && sh.desk.pending_url.len() == 1 && sh.tasks.in_flight(crate::task::Kind::Seat), "the link waits for the change to end");
        until(&mut d, "victim: a seller whose identity could not be changed and whose link is gone", |sh| sh.desk.receipt.as_ref().is_some_and(|c| c.rows.is_some()));
        eravon_vault::register::change(|reg| eravon_vault::identity::switch(reg, &id, eravon_vault::roles::Role::Author)).expect("changed");
        assert!(r::answer(d.shell_mut(), "go", None).is_err(), "victim: a seller whose identity changed under an open card");
        let said = until(&mut d, "the card comes back under the other identity", |sh| sh.desk.receipt.as_ref().is_some_and(|c| c.me == other) && read(sh));
        assert!(said.contains("海报 2"), "{said}");
        press(&mut d, "cancel");

        let me = other;
        let stranger = "0x00000000000000000000000000000000000000ab";
        let hash = b.goods_in(&me, stranger, 3);
        d.shell_mut().take_url(&link(&[b.receipt(&hash, NOW + 7_200)]));
        until(&mut d, "it is told", |sh| sh.desk.receipt.is_none());
        let toast = d.shell_mut().desk.sh.toasts.last().cloned().expect("said");
        assert_eq!((toast.head, toast.next), (t(Key::RlNoKey), format!("{stranger}\n{}", t(Key::CsNoKeyNext))));

        d.shell_mut().take_url(&link(&[b.receipt(&format!("0x{}", "77".repeat(32)), NOW + 7_200)]));
        until(&mut d, "it is told", |sh| sh.desk.receipt.is_none());
        let toast = d.shell_mut().desk.sh.toasts.last().cloned().expect("said");
        assert_eq!(toast.head, t(Key::ErrEWATCHARCHIVE), "as when it is pasted");

        d.shell_mut().take_url("eravon://receipt?r=x");
        let toast = d.shell_mut().desk.sh.toasts.last().cloned().expect("said");
        assert_eq!((toast.head, d.shell_mut().desk.receipt.is_none()), (t(Key::RlBad), true));

        let former = b.k.old.clone();
        let hash = b.goods_in(&me, &former, 4);
        eravon_vault::store::change_identity(&b.data, &me, |t| t.former = vec![former.clone()]).expect("a key changed before");
        d.shell_mut().take_url(&link(&[b.receipt(&hash, NOW + 7_200)]));
        let said = until(&mut d, "the card is read", read);
        assert!(said.contains("海报 4"), "victim: a seller who changed keys and whose older listing sold: {said}");
        let _ = std::fs::remove_dir_all(&b.root);
    }

    #[test]
    fn a_receipt_given_on_the_command_line_reads_its_own_order_and_not_the_seats_other_ones() {
        if !alone("a_receipt_given_on_the_command_line_reads_its_own_order_and_not_the_seats_other_ones") {
            return;
        }
        let (b, sh) = Bench::new("own-order", 0);
        let key = orders::Key::of(&sh.desk.session, &b.me);
        let paste = |nonce: u64, shown: bool| {
            let one = b.receipt(&b.goods(&b.me, nonce), NOW + 7_200);
            let at = b.weighed(&one).order.instance;
            let ask = orders::PasteAsk { text: link(std::slice::from_ref(&one)), docs: None, id: None, opts: Default::default(), shown };
            let mut o = Orders::default();
            let before = b.chain.on(|t| t.asked);
            o.paste(&b.data, &b.me, NOW, &ask, &key, &|_| ());
            let p = o.pasted.as_ref().unwrap_or_else(|| panic!("taken in: {:?}", o.said));
            assert_eq!((p.order.instance.clone(), p.opens, o.table.is_some()), (at, true, shown));
            b.chain.on(|t| t.asked) - before
        };
        paste(1, false);
        let alone = paste(2, false);
        for nonce in 11..=22 {
            b.weighed(&b.receipt(&b.goods(&b.me, nonce), NOW + 7_200)).keep(&b.data, "t", NOW, &b.me).expect("another order of this seat");
        }
        let among = paste(3, false);
        assert_eq!(among, alone, "victim: a seller on the command line whose receipt takes longer with every other order the seat holds");
        let page = paste(4, true);
        assert!(page > among, "the window reads its list again, for it shows it: {page} against {among}");
        let _ = std::fs::remove_dir_all(&b.root);
    }
}
