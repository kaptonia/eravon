
#[cfg(test)]
mod tests {
    use crate::house::i18n::{filln, t, Key};
    use crate::house::shell::Seat;
    use crate::window::house::web_live::tests::{home, painted, standing, Keys};
    use crate::window::house::windrive::WinDrive;

    fn alone(name: &str) -> bool {
        let flag = "ERAVON_ASKED_LIVE";
        if std::env::var(flag).is_ok() {
            return true;
        }
        let me = std::env::current_exe().expect("this test binary");
        let out = std::process::Command::new(me).args([format!("window::house::asked_live::tests::{name}"), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, "1").output().expect("the child runs");
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        false
    }

    fn seller(tag: &str, page: crate::house::seller::Page) -> (std::path::PathBuf, WinDrive, Keys) {
        let (root, mut sh, k) = home(tag);
        let _ = standing(&mut sh, &k.seller);
        sh.settings.role = crate::roles::Role::Author;
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.shell_mut().desk.addr = k.seller.clone();
        d.shell_mut().desk.sh.set_seat(Seat::Seller);
        d.shell_mut().go_page_now(Some(page));
        d.size = egui::vec2(1180.0, 1500.0);
        (root, d, k)
    }

    use eravon_ui::egui;

    fn in_step(d: &mut WinDrive) {
        use crate::house::shell::{On, Sync, Table};
        d.past_the_guide();
        let sh = d.shell_mut();
        sh.desk.sh.set_seat(Seat::Seller);
        sh.desk.sh.on = vec![On { chain: 1, sync: Sync { table: Table::Ready, configured: true, endpoints: 1, ..Default::default() }, ..Default::default() }];
    }

    fn still(d: &mut WinDrive, n: usize, since: std::time::Instant) -> bool {
        n < 60 || (d.shell_mut().house_in_flight(crate::task::Kind::Goods) && since.elapsed().as_secs() < 60)
    }

    #[test]
    fn a_seller_reads_what_opening_does_before_the_case_opens() {
        if !alone("a_seller_reads_what_opening_does_before_the_case_opens") {
            return;
        }
        let (root, mut d, k) = seller("asked-open", crate::house::seller::Page::Orders);
        let data = d.shell_mut().desk.data.clone();
        let mut row = crate::house::shown::bo::tests::row(eravon_orders::status::Word::Opening, 1).row;
        (row.decimals, row.chain) = (Some(6), None);
        let wire = crate::house::orders::wire_on(&data, &k.seller, 1).expect("a wire");
        let (detail, _) = eravon_cli::deskops::orderpage::read_detail(&data, &k.seller, &crate::house::orders::sw(&wire), &row);
        let none = String::new;
        let order = eravon_watch::order::Order { id: "o1".into(), case_id: format!("0x{:0>64}", "7"), instance: row.instance.clone(), buyer_key: none(), buyer_payout: none(), verdict: none(), token: none(), need: "1200000".into(), open_by: 0, candidate: 0, expiry: 0, state: eravon_watch::order::State::Ready, balance: "1200000".into(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: "paste".into(), opened: 0, extra: Vec::new() };
        let mut os = crate::house::orders::Orders { me: k.seller.clone(), table: Some(Ok(vec![row.clone()])), sel: Some(row.instance.clone()), sel_chain: Some(1), order: Some(order), ..Default::default() };
        os.open.detail = Some(detail);
        let show = |d: &mut WinDrive, ask: bool| {
            for _ in 0..40 {
                in_step(d);
                d.shell_mut().desk.sh.seller.orders = Some(crate::house::orders::Orders { open_ask: ask, ..os.clone() });
                d.frames(1);
            }
        };
        show(&mut d, false);
        let key = t(Key::OrdersOpenKey);
        assert!(d.press(&key), "the key is there: {}", d.texts());
        let asked = |d: &mut WinDrive| d.shell_mut().desk.sh.seller.orders.as_ref().is_some_and(|o| o.open_ask);
        let deployed = |d: &mut WinDrive| d.shell_mut().desk.tr.steps.iter().any(|s| s.what == crate::house::action::Action::OrderDeploy.name());
        assert!(asked(&mut d) && !deployed(&mut d), "victim: a seller who brushes the key and whose deposit and judge fee are locked into a case");
        show(&mut d, true);
        let said = d.texts();
        assert!(said.contains(&t(Key::OrdersOpenSay)) && said.contains(&t(Key::BoArrived)), "the same card the buyer reads, and what cannot be undone: {said}");
        assert!(d.press(&key), "its own key");
        assert!(!asked(&mut d) && deployed(&mut d), "pressed on the card, it goes");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn taking_back_an_allowance_from_an_outside_vault_shows_the_call_to_sign() {
        if !alone("taking_back_an_allowance_from_an_outside_vault_shows_the_call_to_sign") {
            return;
        }
        use crate::house::wallet::{Setup, Vault, VaultSet, Wallet};
        use eravon_terms::u256::U256;
        let (root, mut d, k) = seller("asked-revoke", crate::house::seller::Page::Wallet);
        let (token, old, fund) = ("0x00000000000000000000000000000000000000a4", eravon_literals::constants::FIRST_MAINNET.logic, format!("0x{}", "f1".repeat(20)));
        let vault = Vault { chain: 1, fund, own: false, bound: Some(true), former: vec![(token.into(), eravon_goods::fund::Former { logic: old.into(), bound: Some(true), allowance: Some(U256::from_u64(500)) })], ..Vault::default() };
        let w = Wallet { me: k.seller.clone(), vault: Some(Ok(vault.clone())), vaults: vec![(1, Ok(vault))], ..Wallet::default() };
        let show = |d: &mut WinDrive, w: &Wallet| {
            for _ in 0..40 {
                in_step(d);
                d.shell_mut().desk.sh.wallet = Some(w.clone());
                d.frames(1);
            }
        };
        show(&mut d, &w);
        assert!(d.press(&t(Key::WlRevoke)), "the row has its key: {}", d.texts());
        let ask = d.shell_mut().desk.vault_adjust.clone().expect("victim: a seller whose vault is an outside wallet, who presses take back and sees nothing happen");
        assert_eq!((ask.chain, ask.token.as_str(), ask.amount.as_str(), ask.former.as_str(), ask.revoke), (1, token, "0", old, true));
        let call = eravon_standard::call::Call { to: token.into(), data: vec![1, 2, 3] };
        let set = |calls| VaultSet { chain: 1, token: token.into(), amount: "0".into(), former: old.into(), calls };
        show(&mut d, &Wallet { vault_set: Some(set(Ok(Setup::Calls(vec![call])))), ..w.clone() });
        let said = d.texts();
        assert!(said.contains(&filln(Key::WlVaultCall, &["1"])) && said.contains(&t(Key::WlOpenVault)), "the call to sign is on the card: {said}");
        show(&mut d, &Wallet { vault_set: Some(set(Err(crate::house::seller::Said::bad("E_V_DOWN", "no node")))), ..w });
        assert!(!d.texts().contains(&t(Key::WlOpenVault)) && d.shell_mut().desk.vault_adjust.is_some(), "a read that failed is said on the same card");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_switch_that_publishes_products_again_says_so_and_what_it_costs_before_it_turns() {
        if !alone("a_switch_that_publishes_products_again_says_so_and_what_it_costs_before_it_turns") {
            return;
        }
        use crate::house::act::Act;
        use crate::house::action::Action as Step;
        use crate::house::wallet::{RelistAhead, Wallet};
        let (root, mut d, k) = seller("asked-relist", crate::house::seller::Page::Wallet);
        let moved = vec![(1, "p1".to_string()), (1, "p2".to_string())];
        let act = Act::with(Step::WlFundOwn, &[("on", "true")]);
        assert!(!crate::house::exec::wallet::relist_first(d.shell_mut(), Key::WlOwnSwitch, act.clone()), "with nothing on sale it turns at once");
        let gas = eravon_cli::deskops::relist::Gas { chain: 1, posts: 2, revokes: 2, next: true, need: "1000000000000000".into(), have: "2000000000000000".into(), enough: true, unread: None };
        let w = Wallet { me: k.seller.clone(), relist_gas: Some((moved.clone(), vec![gas])), ..Wallet::default() };
        d.shell_mut().desk.relist_ahead = Some(RelistAhead { title: Key::WlOwnSwitch, act, moved });
        for _ in 0..40 {
            d.shell_mut().desk.sh.set_seat(Seat::Seller);
            d.shell_mut().desk.sh.wallet = Some(w.clone());
            d.frames(1);
        }
        let said = d.texts();
        assert!(said.contains(&filln(Key::RelistAheadN, &["2"])) && said.contains(&filln(Key::RelistGasN, &["5", "0.001"])), "victim: a seller who turns a switch and pays to publish every product again: {said}");
        let turned = |d: &mut WinDrive| d.shell_mut().desk.tr.steps.iter().any(|s| s.what == Step::WlFundOwn.name());
        assert!(!turned(&mut d));
        assert!(d.press(&t(Key::RelistAheadGo)));
        assert!(turned(&mut d) && d.shell_mut().desk.relist_ahead.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn on_sale(data: &str, me: &str, id: &str, more: &[(&str, &str)]) {
        on_sale_at(data, me, me, id, 1, "1000000000", more);
    }

    fn on_sale_at(data: &str, me: &str, signer: &str, id: &str, v: u64, amount: &str, more: &[(&str, &str)]) {
        on_sale_on(eravon_literals::constants::STANDARD_TABLE.logic, data, me, signer, id, v, amount, more);
    }

    #[allow(clippy::too_many_arguments)]
    fn on_sale_on(logic: &str, data: &str, me: &str, signer: &str, id: &str, v: u64, amount: &str, more: &[(&str, &str)]) {
        use eravon_store::record::Kind;
        let sample = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/terms-corpus/docs/d001_ok_full.md")).expect("terms");
        let terms = sample.replace("\"sellerKey\":\"0x2818235edef9d6156efcdb45467e304effdc70da\"", &format!("\"sellerKey\":\"{}\"", signer.to_ascii_lowercase())).replace("\"amount\":\"1000000000\"", &format!("\"amount\":\"{amount}\"")).replace("\"nonce\":7", &format!("\"nonce\":{}", 6 + v));
        let was = eravon_terms::doc::terms(terms.as_bytes()).expect("the sample reads").logic;
        let terms = terms.replace(&was, &logic.to_ascii_lowercase());
        assert!(terms != sample && eravon_terms::doc::terms(terms.as_bytes()).is_ok());
        let f = |k: &str, v: &str| (k.to_string(), v.to_string());
        let hash = eravon_galeed::hash::hex_encode(&eravon_terms::doc::terms_hash(terms.as_bytes()));
        let s = eravon_vault::store::open_write(data, "t", 1_700_000_000).expect("writable");
        let tid = format!("terms-{id}-v{v}");
        s.put(me, Kind::TermsDocument, &tid, &[f("termsHash", &hash)], &[(eravon_goods::goods::PART_TERMS.into(), terms.into_bytes())], 1_700_000_000).expect("the terms");
        s.put(me, Kind::Payload, &eravon_goods::goods::listing_id(id, v), &[f("expiry", "1800000000"), f("version", &v.to_string()), f("link", "eravon://pay"), f("postedTx", "0x02"), f("postedHash", "0x03"), f("decimals", "6")], &[], 1_700_000_000).expect("the listing");
        let mut fields = vec![f("title", id), f("draft", "false"), f("version", &v.to_string()), f("listed", "true"), f("chainId", "1"), f("termsHash", &hash), f("termsId", &tid)];
        fields.extend(more.iter().map(|(k, v)| f(k, v)));
        let draft = eravon_goods::draft::Draft { name: id.into(), price: "100".into(), ..Default::default() };
        s.put(me, Kind::Product, id, &fields, &[(eravon_goods::goods::PART_DRAFT.into(), draft.seal())], 1_700_000_000).expect("the product");
        drop(s);
        eravon_store::writer::let_go(data);
    }

    #[test]
    fn what_is_shown_is_chosen_on_the_display_page_and_the_old_orders_switch_comes_with_such_an_order() {
        if !alone("what_is_shown_is_chosen_on_the_display_page_and_the_old_orders_switch_comes_with_such_an_order") {
            return;
        }
        use crate::nav::Section;
        let (root, mut d, k) = seller("asked-display", crate::house::seller::Page::Goods);
        let data = d.shell_mut().desk.data.clone();
        eravon_vault::store::change_home(&data, &k.seller, |h| eravon_vault::chains::put(h, eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA), eravon_vault::chains::Measured::default())).expect("Sepolia is added");
        eravon_store::writer::let_go(&data);
        let sepolia = |d: &mut WinDrive| eravon_vault::chains::put(&mut d.shell_mut().settings, eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA), eravon_vault::chains::Measured::default());
        sepolia(&mut d);
        let word = t(Key::SetPastCases);
        d.to_settings(Section::Appearance);
        let said = d.texts();
        assert!(said.contains(&t(Key::SetAppearance)) && said.lines().any(|l| l == t(Key::SetTheme)), "the page and its row: {said}");
        assert!(!said.contains(&word), "victim: one who added Sepolia, holds no order on its first contract, and faces a switch that does nothing: {said}");
        eravon_orders::table::note_trial(&data);
        sepolia(&mut d);
        d.frames(40);
        assert_eq!(d.switch_drawn_on(&word), Some(false), "victim: one whose old order is hidden, with no switch to bring it back: {}", d.texts());
        assert!(d.turn_switch(&word));
        for _ in 0..60 {
            in_step(&mut d);
            sepolia(&mut d);
            d.frames(1);
        }
        assert!(eravon_literals::constants::past_switch(), "it is in effect");
        assert_eq!(d.switch_drawn_on(&word), Some(true));
        sepolia(&mut d);
        d.to_settings(Section::Network);
        assert!(!d.texts().contains(&word) && d.texts().contains(&t(Key::NetRestMode)), "it stands on one page: {}", d.texts());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_wallet_switch_stays_as_it_stands_until_the_card_is_agreed_to() {
        if !alone("a_wallet_switch_stays_as_it_stands_until_the_card_is_agreed_to") {
            return;
        }
        use crate::house::wallet::{Vault, Wallet};
        let (root, mut d, k) = seller("asked-switch", crate::house::seller::Page::Wallet);
        let (data, me) = (d.shell_mut().desk.data.clone(), k.seller.clone());
        on_sale(&data, &me, "poster", &[]);
        eravon_vault::payout::set_own(&data, &me, false).expect("the payout address is not the key");
        eravon_cli::deskops::payways::save(&data, "t", 1_700_000_000, &me, &eravon_payways::ways::Edit { own: Some(false), ..Default::default() }).unwrap_or_else(|e| panic!("the vault is not the key: {}", e.name));
        d.shell_mut().desk.sh.seller.pay = None;
        let vault = Vault { chain: 1, fund: format!("0x{}", "f1".repeat(20)), bound: Some(true), ..Vault::default() };
        let w = Wallet { me: me.clone(), vault: Some(Ok(vault.clone())), vaults: vec![(1, Ok(vault))], ..Wallet::default() };
        let show = |d: &mut WinDrive| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
            let mut n = 0;
            while n < 60 || (d.shell_mut().house_in_flight(crate::task::Kind::Wallet) && std::time::Instant::now() < until) {
                n += 1;
                in_step(d);
                let gas = d.shell_mut().desk.sh.wallet.as_ref().and_then(|x| x.relist_gas.clone());
                d.shell_mut().desk.sh.wallet = Some(Wallet { relist_gas: gas, ..w.clone() });
                d.frames(1);
            }
        };
        let kept = |fund: bool| if fund { eravon_payways::ways::read(&data, &me).expect("read").own } else { eravon_vault::payout::own(&data, &me).expect("read") };
        for (key, fund) in [(Key::WlOwnSwitch, true), (Key::WlPayoutOwn, false)] {
            let word = t(key);
            show(&mut d);
            assert_eq!((d.switch_drawn_on(&word), kept(fund)), (Some(false), false), "{}", d.texts());
            for go in [false, true] {
                assert!(d.turn_switch(&word));
                show(&mut d);
                assert!(d.shell_mut().desk.relist_ahead.is_some() && d.texts().contains(&filln(Key::RelistAheadN, &["1"])), "what it brings is asked first: {}", d.texts());
                assert_eq!((d.switch_drawn_on(&word), kept(fund)), (Some(false), false), "victim: a seller asked whether to turn a switch that already reads as turned");
                let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
                while d.shell_mut().desk.sh.wallet.as_ref().is_none_or(|x| x.relist_gas.is_none()) && std::time::Instant::now() < until {
                    show(&mut d);
                }
                assert!(d.press(&t(if go { Key::RelistAheadGo } else { Key::CfBack })));
                show(&mut d);
                assert!(d.shell_mut().desk.relist_ahead.is_none());
                assert_eq!((d.switch_drawn_on(&word), kept(fund)), (Some(go), go), "taken back, it stands as before; agreed to, it turns");
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_product_that_was_not_updated_says_so_and_why_on_the_list_and_on_its_page_until_it_is() {
        if !alone("a_product_that_was_not_updated_says_so_and_why_on_the_list_and_on_its_page_until_it_is") {
            return;
        }
        use crate::house::seller::{Goods, Page};
        let (root, mut d, k) = seller("asked-behind", Page::Goods);
        let (data, me) = (d.shell_mut().desk.data.clone(), k.seller.clone());
        let fault = ("relistFault", "E_GOODS_CHAIN|poster: not signed again, the version on sale is kept; E_CHAIN_UNREAD:0xab");
        on_sale(&data, &me, "poster", &[("pending", "payout"), ("relist", "payout"), fault]);
        on_sale(&data, &me, "lamp", &[]);
        let show = |d: &mut WinDrive, open: bool| {
            let (mut n, since) = (0, std::time::Instant::now());
            while still(d, n, since) {
                n += 1;
                in_step(d);
                let mut g = Goods::local(&data, &me, 1_700_000_000);
                if open {
                    g.show(&data, &me, "poster", 1_700_000_000);
                }
                d.shell_mut().desk.sh.seller.goods = Some(g);
                d.frames(1);
            }
            d.texts()
        };
        let (word, live) = (t(Key::GoodsNotRenewed), t(Key::GoodsLinkLive));
        let count = |said: &str, w: &str| said.lines().filter(|l| *l == w).count();
        let list = show(&mut d, false);
        assert_eq!((count(&list, &word), count(&list, &live)), (1, 1), "victim: a seller who reads everywhere that something failed and cannot tell which product: {list}");
        let page = show(&mut d, true);
        let why = format!("{word} · {}", t(Key::ErrEGOODSCHAIN));
        assert!(page.contains(&why) && !page.contains("E_") && !page.contains("not signed again"), "the reason in the words of the window, with no code: {page}");
        assert!(d.press(&t(Key::RelistTitle)), "the key to press is beside it: {page}");
        let asked = d.shell_mut().desk.sh.seller.goods.as_ref().and_then(|g| g.updates.as_ref()).map(|u| u.picked().iter().map(|i| i.id.clone()).collect::<Vec<_>>());
        assert_eq!(asked, Some(vec!["poster".to_string()]), "it opens the page of what is to be updated");

        show(&mut d, false);
        on_sale(&data, &me, "lamp", &[]);
        on_sale(&data, &me, "poster", &[("relist", "payout"), fault]);
        let list = show(&mut d, false);
        assert_eq!(count(&list, &word), 1, "victim: a seller whose update failed before it was written down what was due, shown it as on sale and done: {list}");
        on_sale(&data, &me, "poster", &[("relist", "payout")]);
        let (list, page) = (show(&mut d, false), show(&mut d, true));
        assert!(count(&list, &live) == 2 && !list.contains(&word) && !page.contains(&word), "victim: a seller whose product is on sale as it should be and still reads as failed: {list} {page}");
        on_sale(&data, &me, "poster", &[("pending", eravon_goods::goods::FEES_DUE), ("relist", "candidate"), fault]);
        let list = show(&mut d, false);
        assert!(!list.contains(&word) && list.contains(&t(Key::GoodsFeesNewTitle)), "fees to agree to are asked for by their own name: {list}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_product_signed_on_the_replaced_contract_reads_as_such_gives_no_link_and_says_which_judge_stops_its_update() {
        if !alone("a_product_signed_on_the_replaced_contract_reads_as_such_gives_no_link_and_says_which_judge_stops_its_update") {
            return;
        }
        use crate::house::seller::{relist::Updates, Goods, Page};
        use eravon_cli::deskops::relist as rl;
        let (root, mut d, k) = seller("asked-replaced", Page::Goods);
        let (data, me) = (d.shell_mut().desk.data.clone(), k.seller.clone());
        let judge = format!("0x{}", "b1".repeat(20));
        let line = format!("poster: not signed again; the version on sale is on the replaced contract and takes no new order; {judge} E_GOODS_QUOTE_FORMER: {judge} \u{5c1a}\u{672a}");
        let owed = [("pending", "standard"), ("relist", "standard")];
        let old = eravon_literals::constants::FIRST_MAINNET.logic;
        on_sale(&data, &me, "lamp", &[]);
        let show = |d: &mut WinDrive, open: Option<&str>, report: Option<rl::Report>| {
            let (mut n, since) = (0, std::time::Instant::now());
            while still(d, n, since) {
                n += 1;
                in_step(d);
                let mut g = Goods::local(&data, &me, 1_700_000_000);
                if let Some(id) = open {
                    g.show(&data, &me, id, 1_700_000_000);
                }
                if let Some(r) = &report {
                    g.updates = Some(Updates { items: rl::items(&data, &me).expect("the list"), report: Some(r.clone()), ..Updates::default() });
                }
                d.shell_mut().desk.sh.seller.goods = Some(g);
                d.frames(1);
            }
            d.texts()
        };
        let (word, live, copy, why) = (t(Key::GoodsPast), t(Key::GoodsLinkLive), t(Key::GoodsCopyLink), t(Key::ErrEA1PASTLISTING));
        let count = |said: &str, w: &str| said.lines().filter(|l| *l == w).count();
        for swept in [false, true] {
            let fault = format!("E_GOODS_NO_CANDIDATE|{line}");
            let mut more = if swept { owed.to_vec() } else { Vec::new() };
            if swept {
                more.push(("relistFault", fault.as_str()));
            }
            on_sale_on(old, &data, &me, &me, "poster", 1, "1000000000", &more);
            let list = show(&mut d, None, None);
            assert_eq!((count(&list, &word), count(&list, &live)), (1, 1), "victim: a seller who believes a product still sells after the contract was replaced (swept {swept}): {list}");
            let page = show(&mut d, Some("poster"), None);
            assert_eq!(page.matches(&why).count(), 1, "victim: a seller told the same thing twice on one page (swept {swept}): {page}");
            assert!(count(&page, &copy) == 0 && count(&page, &t(Key::GoodsQr)) == 0 && page.contains(&t(Key::RelistTitle)), "victim: a seller handing out a link that takes no order (swept {swept}): {page}");
        }
        assert_eq!(crate::house::home::goods_of(&data, &me).0.map_err(|e| e.name), Ok(1), "victim: a seller told on the home page that both still sell");
        let page = show(&mut d, Some("lamp"), None);
        assert!(count(&page, &copy) == 1 && !page.contains(&why), "one on the contract in force gives its link: {page}");

        let opened = show(&mut d, None, Some(rl::Report::default()));
        assert!(opened.contains(&t(Key::GoodsNotRenewed)) && opened.contains(&t(Key::CandsNotDeclared)) && !opened.contains(&live), "victim: a seller who opens the page of what is to be updated and reads what failed as listed: {opened}");
        let done = vec![rl::Done { id: "poster".into(), chain: 1, got: Err(("E_GOODS_NO_CANDIDATE".into(), line.clone())) }];
        let said = show(&mut d, None, Some(rl::Report { done, gas: Vec::new() }));
        assert!(said.contains(&t(Key::CandsNotDeclared)) && said.contains(&eravon_orders::table::short(&judge)) && said.contains(&why), "victim: a seller who cannot read why the update did not go through: {said}");
        assert!(!said.contains("not signed") && !said.contains("E_") && !said.contains(&judge) && !said.contains('\u{2026}'.to_string().repeat(2).as_str()), "in the words of the window, with no code: {said}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn several_products_are_chosen_on_the_list_and_one_sheet_names_them_all_before_any_goes() {
        if !alone("several_products_are_chosen_on_the_list_and_one_sheet_names_them_all_before_any_goes") {
            return;
        }
        use crate::house::action::Action;
        use crate::house::seller::goods::{Down, Took};
        use crate::house::seller::{Goods, Page, Said};
        let (root, mut d, k) = seller("asked-many", Page::Goods);
        let (data, me) = (d.shell_mut().desk.data.clone(), k.seller.clone());
        for id in ["lamp", "cup", "bowl"] {
            on_sale(&data, &me, id, &[]);
        }
        on_sale(&data, &me, "dish", &[("revoked", "0xab")]);
        let keep = |d: &mut WinDrive, now: &dyn Fn(&mut Goods)| {
            let (mut n, since) = (0, std::time::Instant::now());
            while still(d, n, since) {
                n += 1;
                in_step(d);
                let was = d.shell_mut().desk.sh.seller.goods.clone();
                let mut g = Goods::local(&data, &me, 1_700_000_000);
                if let Some(w) = was {
                    (g.picks, g.took, g.revoke_gas) = (w.picks, w.took, w.revoke_gas);
                }
                now(&mut g);
                d.shell_mut().desk.sh.seller.goods = Some(g);
                d.frames(1);
            }
            d.texts()
        };
        let show = |d: &mut WinDrive| keep(d, &|_| ());
        let list = show(&mut d);
        assert!(!list.contains("dish"), "one taken down is put away: {list}");
        assert!(d.press(&t(Key::GoodsUnlistMany)), "{list}");
        let choosing = show(&mut d);
        assert!(choosing.contains(&t(Key::GoodsSelNone)) && !choosing.contains(&t(Key::GoodsNew)), "victim: a seller who cannot tell the page is choosing: {choosing}");
        assert!(d.press(&t(Key::GoodsRevokeTitle)) && d.shell_mut().desk.goods_confirm.is_none(), "with none chosen the key is dead: {choosing}");
        let picks = |d: &mut WinDrive| d.shell_mut().desk.sh.seller.goods.as_ref().and_then(|g| g.picks.clone());
        for id in ["lamp", "cup", "cup", "bowl"] {
            assert!(d.press(id), "a row is chosen by pressing it");
            show(&mut d);
        }
        assert_eq!(picks(&mut d), Some(vec!["lamp".to_string(), "bowl".to_string()]), "pressed again, it is let go");
        let two = filln(Key::GoodsRevokeN, &["2"]);
        let chosen = show(&mut d);
        assert!(chosen.contains(&filln(Key::GoodsSelN, &["2"])) && d.press(&two), "{chosen}");
        let sheet = show(&mut d);
        assert!(sheet.contains(&filln(Key::BundleProductsN, &["2"])) && sheet.contains(&["lamp", "bowl"].join(&t(Key::ListJoin))) | sheet.contains(&["bowl", "lamp"].join(&t(Key::ListJoin))), "victim: a seller who agrees to a sheet that does not say which: {sheet}");
        assert!(sheet.contains(&t(Key::GoodsRevokeAfterSay)) && sheet.contains(&t(Key::GoodsRevokeOpenSay)) && sheet.contains(&t(Key::FlowTxs)), "{sheet}");
        let sent = d.shell_mut().desk.tr.steps.iter().filter(|s| s.what == Action::PdRevoke.name()).count();
        assert!(sent >= 1 && eravon_goods::goods::list(&data, &me, "").expect("the list").iter().filter(|r| r.revoked).count() == 1, "only what it costs was asked");
        assert!(d.press(&t(Key::CfBack)));
        show(&mut d);
        assert_eq!(picks(&mut d).map(|p| p.len()), Some(2), "the sheet closed, the choice stands");

        let down = |id: &str, got| Took { down: Down { chain: 1, id: id.into(), group: id.into(), name: id.into() }, company: false, got: Some(got) };
        let half = keep(&mut d, &|g| (g.picks, g.took) = (Some(vec!["bowl".into()]), vec![down("lamp", Ok(None)), down("bowl", Err(Said::bad("E_RELIST_GAS", String::new())))]));
        let on = crate::house::coin::chain_name(1, None);
        assert!(half.contains(&filln(Key::GoodsDownOfN, &["1", "2"])) && half.contains(&format!("lamp \u{b7} {on}")) && half.contains(&format!("bowl \u{b7} {on}")) && half.contains(&t(Key::ErrERELISTGAS)), "victim: a seller stopped half way who has to open each product to see which went and why the rest did not: {half}");
        assert!(d.press(&t(Key::CfBack)));
        let over = show(&mut d);
        assert!(picks(&mut d).is_none() && over.contains(&t(Key::GoodsNew)) && !over.contains(&t(Key::GoodsDownOfN).replace("{0}", "1").replace("{1}", "2")), "let go, the page is as before: {over}");

        for id in ["lamp", "cup", "bowl"] {
            on_sale(&data, &me, id, &[("revoked", "0xab")]);
        }
        let empty = show(&mut d);
        assert!(empty.contains(&filln(Key::GoodsHiddenN, &["4"])) && !empty.contains(&t(Key::GoodsUnlistMany)), "victim: a seller who finds the list empty and takes the products for lost: {empty}");
        d.to_settings(crate::nav::Section::Appearance);
        let word = t(Key::SetUnlisted);
        assert_eq!(d.switch_drawn_on(&word), Some(false), "{}", d.texts());
        assert!(d.turn_switch(&word));
        for _ in 0..60 {
            in_step(&mut d);
            d.frames(1);
        }
        assert_eq!((d.switch_drawn_on(&word), eravon_cli::deskops::network::shows_unlisted(&data)), (Some(true), true));
        d.shell_mut().go_page_now(Some(Page::Goods));
        let all = show(&mut d);
        assert!(all.contains("dish") && all.contains(&t(Key::GoodsLinkOff)), "{all}");
        assert!(d.press(&t(Key::GoodsNewVersion)), "its row leads back on sale: {all}");
        assert!(d.shell_mut().desk.tr.steps.iter().any(|s| s.what == Action::PeOpen.name()) && d.shell_mut().desk.sh.seller.goods.as_ref().is_some_and(|g| g.edit.is_some()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cancel_short_of_eth_can_be_pressed_where_the_fee_can_be_exchanged_for_and_nowhere_else() {
        if !alone("a_cancel_short_of_eth_can_be_pressed_where_the_fee_can_be_exchanged_for_and_nowhere_else") {
            return;
        }
        use crate::house::buyer_orders::{BOrders, Open};
        let cost = eravon_cli::send::Cost { gas_limit: 21_000, max_fee: [0; 32], priority_fee: [0; 32], fee_source: "", gas_source: "", balance: "0".into(), need: "2500000000000000".into(), l1_fee: [0; 32] };
        let (root, mut d, k) = seller("asked-cancel", crate::house::seller::Page::Orders);
        d.past_the_guide();
        d.step(crate::house::action::Action::WinPage, &eravon_literals::json::read(br#"{"seat":"buyer","page":"orders"}"#).expect("a step")).expect("the buyer's orders");
        for (chain, may) in [(10, false), (1, true)] {
            let mut row = crate::house::shown::bo::tests::row(eravon_orders::status::Word::AwaitDeploy, 1);
            row.row.chain_id = chain;
            let instance = row.row.instance.clone();
            for _ in 0..40 {
                in_step(&mut d);
                let sh = d.shell_mut();
                sh.desk.sh.set_seat(Seat::Buyer);
                sh.desk.sh.buyer_orders = Some(BOrders { me: k.seller.clone(), rows: Some(Ok(vec![row.clone()])), open: Some(Open { instance: instance.clone(), chain: Some(chain), gas: Some(Ok(cost.clone())), ..Default::default() }), ..Default::default() });
                sh.desk.bo_sheet = Some("cancel");
                d.frames(1);
            }
            let before = d.shell_mut().desk.tr.steps.iter().filter(|s| s.what == crate::house::action::Action::BoCancel.name()).count();
            assert!(d.press(&t(Key::BoActCancel)), "the sheet is up on {chain}: {}", d.texts());
            let after = d.shell_mut().desk.tr.steps.iter().filter(|s| s.what == crate::house::action::Action::BoCancel.name()).count();
            assert_eq!(after > before, may, "victim: a buyer with USDC and no ETH who cannot cancel from the window, or one on a chain with nothing to exchange who is let through (chain {chain}): {}", d.texts());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_earlier_version_still_sold_at_its_price_is_on_the_products_page_with_a_key_that_takes_only_it_down() {
        if !alone("an_earlier_version_still_sold_at_its_price_is_on_the_products_page_with_a_key_that_takes_only_it_down") {
            return;
        }
        use crate::house::action::Action;
        use crate::house::seller::{Goods, Page};
        let (root, mut d, k) = seller("asked-old", Page::Goods);
        let (data, me) = (d.shell_mut().desk.data.clone(), k.seller.clone());
        on_sale(&data, &me, "poster", &[]);
        let show = |d: &mut WinDrive| {
            let (mut n, since) = (0, std::time::Instant::now());
            while still(d, n, since) {
                n += 1;
                in_step(d);
                let gas = d.shell_mut().desk.sh.seller.goods.as_ref().and_then(|g| g.revoke_gas.clone());
                let mut g = Goods::local(&data, &me, 1_700_000_000);
                g.show(&data, &me, "poster", 1_700_000_000);
                g.revoke_gas = gas;
                d.shell_mut().desk.sh.seller.goods = Some(g);
                d.frames(1);
            }
            d.texts()
        };
        let row = filln(Key::GoodsOldOnSale, &["1"]);
        let page = show(&mut d);
        assert!(!page.contains(&row), "one version: nothing older to tell of: {page}");
        on_sale_at(&data, &me, &me, "poster", 2, "1500000000", &[]);
        let page = show(&mut d);
        let old = d.shell_mut().desk.sh.seller.goods.as_ref().and_then(|g| g.shown.as_ref()).map(|s| s.old.clone()).expect("a page");
        assert_eq!(old.iter().map(|o| (o.version, o.amount.as_str())).collect::<Vec<_>>(), [(1, "1000000000")]);
        let price = |raw: &str| crate::house::coin::pair(1, crate::lang::lang(), raw, Some(6), &old[0].token).0;
        assert!(price("1000000000").starts_with("1,000 ") && crate::house::coin::typed(1, crate::lang::lang(), "1000", &old[0].token) == price("1000000000"), "victim: a seller of a coin the table does not hold, shown a price of nineteen digits beside the same one written out: {}", price("1000000000"));
        assert!(page.contains(&row) && page.contains(&price("1000000000")), "victim: a seller who raised the price and does not know the earlier one can still be paid: {page}");
        assert!(d.press(&t(Key::WlKindUnlist)), "the key beside it: {page}");
        let said = show(&mut d);
        assert_eq!(d.shell_mut().desk.goods_old.as_deref(), Some("terms-poster-v1"), "{page} ---- {said}");
        assert!(said.contains(&format!("poster · v1 · {}", price("1000000000"))), "the card names the version that goes, at its price: {said}");
        let asked: Vec<String> = d.shell_mut().desk.tr.steps.iter().filter(|s| s.what == Action::PdRevoke.name()).map(|s| s.what.to_string()).collect();
        assert!(!asked.is_empty(), "what it costs is asked before it is sent");
        let older = |now: u64| eravon_cli::deskops::relist::old_on_sale(&data, &me, Some(&["poster"]), now).unwrap_or_else(|e| panic!("{}", e.name)).len();
        assert_eq!((older(1_700_000_000), older(1_900_000_000)), (1, 0), "victim: a seller who pays gas to take down a version that has run out");
        on_sale_at(&data, &me, &format!("0x{}", "a1".repeat(20)), "poster", 1, "1000000000", &[]);
        on_sale_at(&data, &me, &me, "poster", 2, "1500000000", &[]);
        assert_eq!(older(1_700_000_000), 0, "victim: a seller who pays gas to take down what ended with the key before");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_receipt_cannot_be_pressed_in_while_the_one_before_is_taken_in_and_stays_in_the_box() {
        if !alone("a_receipt_cannot_be_pressed_in_while_the_one_before_is_taken_in_and_stays_in_the_box") {
            return;
        }
        use crate::house::action::Action;
        let (root, mut d, k) = seller("asked-paste", crate::house::seller::Page::Orders);
        let boxed = crate::house::orders::Orders { me: k.seller.clone(), table: Some(Ok(Vec::new())), paste: crate::house::orders::PasteBox { text: "second".into(), open: true }, ..Default::default() };
        let show = |d: &mut WinDrive| {
            for _ in 0..40 {
                in_step(d);
                let paste = d.shell_mut().desk.sh.seller.orders.as_ref().map(|o| o.paste.clone()).filter(|p| p.open).unwrap_or_else(|| boxed.paste.clone());
                d.shell_mut().desk.sh.seller.orders = Some(crate::house::orders::Orders { paste, ..boxed.clone() });
                d.frames(1);
            }
        };
        let pasted = |d: &mut WinDrive| d.shell_mut().desk.tr.steps.iter().filter(|s| s.what == Action::OrderPaste.name()).count();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        d.shell_mut().desk.acting = Some(Action::OrderPaste);
        assert!(d.shell_mut().spawn_orders(crate::house::desk::Site::Page, true, move |o, _| {
            let _ = wait.recv();
            o
        }));
        d.shell_mut().desk.acting = None;
        show(&mut d);
        assert!(d.shell_mut().key_busy(crate::task::Kind::Orders, Action::OrderPaste));
        let _ = d.press(&t(Key::OrdersPaste));
        show(&mut d);
        assert_eq!(pasted(&mut d), 0, "victim: a seller whose second receipt is dropped with one line that is gone in a moment");
        assert_eq!(d.shell_mut().desk.sh.seller.orders.as_ref().map(|o| o.paste.text.clone()).as_deref(), Some("second"));
        let _ = go.send(());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while d.shell_mut().key_busy(crate::task::Kind::Orders, Action::OrderPaste) && std::time::Instant::now() < until {
            show(&mut d);
        }
        show(&mut d);
        assert!(d.press(&t(Key::OrdersPaste)));
        assert_eq!(pasted(&mut d), 1, "once the one before is in, this one goes: {}", d.texts());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_key_change_card_names_the_seat_and_the_chain_whose_nodes_fell_short_and_where_to_add_one() {
        if !alone("the_key_change_card_names_the_seat_and_the_chain_whose_nodes_fell_short_and_where_to_add_one") {
            return;
        }
        use crate::house::settings::RotView;
        let (root, mut d, _) = seller("asked-nodes", crate::house::seller::Page::Orders);
        d.to_keys();
        let name = eravon_cli::vaultverbs::rotate::E_ROTATE_UNSURE;
        let why = "buyer 0xc1af0a8d87f837ebd5bc8865b831cac332fd71b7 \u{b7} 链 84532 发送序号:E_V_DOWN:A1 说 E_CHAIN_UNREAD:一笔交易也没发过:只有一处这样答,没有两处同答;https://base-sepolia.gateway.tenderly.co unanswered E_CHAIN_ENDPOINT:rate-limited";
        let (line, next) = crate::house::settings::nodes_short(crate::lang::lang(), name, why).expect("the seat and the chain are in it");
        let left = eravon_cli::vaultverbs::rotate::Left { what: "0xc1af0a8d87f837ebd5bc8865b831cac332fd71b7".into(), chain: None, name: "E_V_DOWN".into(), detail: format!("V2 说 {name}:{why}") };
        let show = |d: &mut WinDrive, at: &str| {
            for _ in 0..40 {
                in_step(d);
                let sh = d.shell_mut();
                if sh.desk.sh.seller.settings.is_none() {
                    sh.open_settings();
                }
                sh.desk.set_card = Some(crate::house::cards::SetCard::Rotate { keep: true, let_expire: Vec::new() });
                let got = match at {
                    "refused" => Err(crate::house::seller::Said::bad(name, why)),
                    "before" => Ok(RotView { refused: vec![(eravon_store::vault::Seat::Buyer, name.into(), why.into())], ..Default::default() }),
                    _ => Ok(RotView { new: "0x00000000000000000000000000000000000000b2".into(), stops: vec![left.clone()], ..Default::default() }),
                };
                if let Some(st) = sh.desk.sh.seller.settings.as_mut() {
                    st.rotate = Some(got);
                }
                d.frames(1);
            }
        };
        for at in ["refused", "before", "after"] {
            show(&mut d, at);
            let drawn = d.texts().replace('\n', "");
            assert!(drawn.contains(&line) && drawn.contains(&next), "victim: a seller changing a key that leaked, told neither that the buyer seat is the one short nor where to add a node ({at}): {drawn}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_key_change_card_says_what_the_old_key_still_holds_and_offers_its_finish() {
        if !alone("the_key_change_card_says_what_the_old_key_still_holds_and_offers_its_finish") {
            return;
        }
        use crate::house::settings::RotView;
        let (root, mut d, _) = seller("asked-stays", crate::house::seller::Page::Orders);
        d.to_keys();
        let left = eravon_cli::vaultverbs::rotate::Stays { chain: 11_155_111, key: "0x00000000000000000000000000000000000000a1".into(), eth: Some("1000000000000000".into()), coins: Vec::new() };
        for keep in [false, true] {
            let v = RotView { new: "0x00000000000000000000000000000000000000b2".into(), stays: vec![left.clone()], ..Default::default() };
            let line = v.stay_lines(crate::lang::lang(), &|c| crate::house::coin::chain_name(c, None)).remove(0);
            let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
            let mut drew = 0;
            while (drew < 4 || !d.texts().replace('\n', "").contains(&line)) && std::time::Instant::now() < until {
                drew += 1;
                in_step(&mut d);
                let sh = d.shell_mut();
                if sh.desk.sh.seller.settings.is_none() {
                    sh.open_settings();
                }
                sh.desk.set_card = Some(crate::house::cards::SetCard::Rotate { keep, let_expire: Vec::new() });
                if let Some(st) = sh.desk.sh.seller.settings.as_mut() {
                    st.rotate = Some(Ok(v.clone()));
                }
                d.frames(1);
            }
            let drawn = d.texts();
            assert!(drawn.replace('\n', "").contains(&line), "victim: a seller who changed to a new key and is not told of the 0.001 ETH on the old one (keep {keep}): {line} | {drawn}");
            assert!(drawn.contains(&t(Key::WizFinish)) && !drawn.contains(&t(Key::IdRotateResume)), "the change is done, so the card ends (keep {keep}): {drawn}");
            assert_eq!(drawn.replace('\n', "").contains(&t(Key::IdRotateLeftOn)), keep, "where to move it is said where the wallet has that place: {drawn}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_receipt_put_in_the_box_while_the_one_before_is_drawn_and_landed_is_still_there_after_it() {
        if !alone("a_receipt_put_in_the_box_while_the_one_before_is_drawn_and_landed_is_still_there_after_it") {
            return;
        }
        use crate::house::action::Action;
        use crate::house::orders::PasteBox;
        let (root, mut d, k) = seller("asked-second", crate::house::seller::Page::Orders);
        let box_now = |d: &mut WinDrive| d.shell_mut().desk.sh.seller.orders.as_ref().map(|o| (o.paste.text.clone(), o.paste.open)).unwrap_or_default();
        let wait = |d: &mut WinDrive, until: &dyn Fn(&mut WinDrive) -> bool| {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while !until(d) && std::time::Instant::now() < end {
                in_step(d);
                d.frames(1);
            }
        };
        wait(&mut d, &|d| d.shell_mut().desk.sh.seller.orders.is_some() && !d.shell_mut().page_in_flight(crate::task::Kind::Orders));
        let o = d.shell_mut().desk.sh.seller.orders.get_or_insert_with(Default::default);
        (o.me, o.paste) = (k.seller.clone(), PasteBox { text: "first".into(), open: true });
        let (go, step) = std::sync::mpsc::channel::<()>();
        d.shell_mut().desk.acting = Some(Action::OrderPaste);
        assert!(d.shell_mut().spawn_orders(crate::house::desk::Site::Page, true, move |mut o, _| {
            let _ = step.recv();
            o.paste = PasteBox::default();
            o.sel = Some("0xa1".into());
            crate::house::orders::shown_now(&o);
            let _ = step.recv();
            o.done_tab = true;
            o
        }));
        d.shell_mut().desk.acting = None;
        d.frames(5);
        if let Some(o) = d.shell_mut().desk.sh.seller.orders.as_mut() {
            o.paste.text = "second".into();
        }
        d.frames(5);
        let _ = go.send(());
        wait(&mut d, &|d| d.shell_mut().desk.sh.seller.orders.as_ref().is_some_and(|o| o.sel.as_deref() == Some("0xa1")));
        assert_eq!(box_now(&mut d), ("second".to_string(), true), "victim: a seller whose second receipt goes with the box when the first order is drawn, while it is still being opened");
        let _ = go.send(());
        wait(&mut d, &|d| !d.shell_mut().key_busy(crate::task::Kind::Orders, Action::OrderPaste));
        d.frames(5);
        assert!(d.shell_mut().desk.sh.seller.orders.as_ref().is_some_and(|o| o.done_tab), "what the work ended with lands too");
        assert_eq!(box_now(&mut d), ("second".to_string(), true), "and it is still there once the first is done");
        assert!(d.texts().contains("second"), "drawn in the box");
        wait(&mut d, &|d| !d.shell_mut().page_in_flight(crate::task::Kind::Orders));
        let (go, step) = std::sync::mpsc::channel::<()>();
        assert!(d.shell_mut().spawn_orders(crate::house::desk::Site::Page, false, move |_, _| {
            let o = crate::house::orders::Orders { me: k.seller.clone(), foreign: 7, ..Default::default() };
            crate::house::orders::shown_now(&o);
            let _ = step.recv();
            o
        }));
        wait(&mut d, &|d| d.shell_mut().desk.sh.seller.orders.as_ref().is_some_and(|o| o.foreign == 7));
        assert!(d.shell_mut().desk.sh.seller.orders.as_ref().is_some_and(|o| o.foreign == 7), "the sweep draws what it has so far");
        assert_eq!(box_now(&mut d), ("second".to_string(), true), "nor does a sweep in the background take it");
        let _ = go.send(());
        wait(&mut d, &|d| !d.shell_mut().page_in_flight(crate::task::Kind::Orders));
        assert_eq!(box_now(&mut d), ("second".to_string(), true), "nor when the sweep is done");
        assert!(d.press(&t(Key::OrdersPaste)), "with its key to press again");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn turning_the_credential_off_says_how_many_program_keys_go_with_it() {
        if !alone("turning_the_credential_off_says_how_many_program_keys_go_with_it") {
            return;
        }
        use crate::action::{apply_settled, Action, Applied};
        use crate::shell::CliAloneNow;
        let (root, mut d, _k) = seller("asked-cli", crate::house::seller::Page::Orders);
        let pin = || crate::secret::Secret::of("27618394");
        let switch = crate::lang::t(crate::lang::Key::SetCliAlone).to_string();
        let on = |d: &mut WinDrive| assert!(matches!(apply_settled(d.shell_mut(), Action::SetCliAlone { lasts: crate::machine::Lasts::Never, pin: pin() }), Applied::CliAloneSet(Some(_))));
        let off = |d: &mut WinDrive| d.shell_mut().cli_alone_now() == CliAloneNow::Off;
        on(&mut d);
        d.to_command_line();
        assert!(d.press_switch(&switch), "{}", d.texts());
        assert!(off(&mut d), "with no program key there is nothing to say");
        on(&mut d);
        for note in ["an agent", "another"] {
            assert!(matches!(apply_settled(d.shell_mut(), Action::CliPassAdd { note: note.into(), pin: pin() }), Applied::CliPassAdded { .. }));
        }
        d.frames(40);
        let say = crate::lang::t(crate::lang::Key::CliAloneOffSay).replace("{0}", "2");
        assert_eq!(d.switch_drawn_on(&switch), Some(true), "{}", d.texts());
        assert!(d.turn_switch(&switch));
        d.frames(40);
        assert!(d.texts().contains(&say) && d.switch_drawn_on(&switch) == Some(true), "it reads as it stands while it is asked: {}", d.texts());
        assert!(d.press(&t(Key::CfBack)));
        d.frames(40);
        assert!(!off(&mut d) && d.shell_mut().passes.len() == 2 && d.switch_drawn_on(&switch) == Some(true) && !d.texts().contains(&say), "taken back, nothing is cut off");
        assert!(d.press_switch(&switch));
        d.frames(40);
        assert!(!off(&mut d) && d.texts().contains(&say), "victim: a person who turns one switch and cuts off every program they had let in: {}", d.texts());
        assert!(d.press(crate::lang::t(crate::lang::Key::CliAloneOffGo)));
        d.frames(40);
        assert!(off(&mut d) && d.shell_mut().passes.is_empty() && d.switch_drawn_on(&switch) == Some(false));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_approved_request_says_it_is_under_way_and_how_it_ended_on_its_own_card() {
        if !alone("an_approved_request_says_it_is_under_way_and_how_it_ended_on_its_own_card") {
            return;
        }
        use crate::house::approve::{self, Held};
        use crate::house::shell::Toast;
        let (root, mut d, k) = seller("asked-door", crate::house::seller::Page::Orders);
        let busy = || Toast { tone: crate::house::seller::Tone::Bad, head: "another trouble".into(), next: String::new(), detail: None };
        for (verb, args, end) in [("seller-book-list", vec![], Key::Done), ("seller-book-remove", vec![("to".to_string(), "nonsense".to_string())], Key::DoorFailed)] {
            let (answer, _heard) = std::sync::mpsc::channel();
            let args = [vec![("address".to_string(), k.seller.clone())], args].concat();
            let req = eravon_cli::door::Request { verb: verb.into(), home: String::new(), args };
            let sh = d.shell_mut();
            let home = sh.home.as_ref().map(|h| h.root().to_path_buf());
            sh.desk.door_held.push_back(Held { id: 7, asked: crate::door::Asked { req, answer, asker: Default::default() }, open_until: None, home, approved: false, about: Vec::new() });
            let said = painted(&mut d);
            assert!(said.contains(&t(Key::DoorAskApprove)), "{verb}: {said}");
            approve::card_first(d.shell_mut());
            let working = painted(&mut d);
            assert!(working.contains(&t(Key::OrdersActive)) && working.contains(verb), "victim: a person who agrees and sees the card go as if nothing had happened, for the whole time it runs: {working}");
            d.shell_mut().desk.sh.toast(busy());
            approve::approve(d.shell_mut());
            let end_at = std::time::Instant::now() + std::time::Duration::from_secs(60);
            while approve::card(d.shell_mut()).is_some_and(|c| c.said.is_none()) && std::time::Instant::now() < end_at {
                d.shell_mut().desk.sh.toast(busy());
                d.frames(1);
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            let said = painted(&mut d);
            assert!(said.contains(&t(end)) && said.contains(verb), "{verb}: victim: a person whose answer waits behind another notice and is never seen: {said}");
            let why = approve::card(d.shell_mut()).map(|c| c.why.clone()).unwrap_or_default();
            assert!(why.is_empty() == (end == Key::Done) && said.contains(why.as_str()), "a failure says its reason on the card: {why:?} {said}");
            assert!(d.shell_mut().desk.door_lines.is_empty(), "said once, on the card");
            d.frames(600);
            assert!(!d.texts().contains("another trouble") && approve::card(d.shell_mut()).is_some(), "the other notice has gone, the card stays: {}", d.texts());
            let end_at = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while approve::card(d.shell_mut()).is_some() && std::time::Instant::now() < end_at {
                assert!(d.press(&t(Key::ToastClose)), "{}", d.texts());
                d.frames(1);
            }
            assert!(approve::card(d.shell_mut()).is_none());
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
