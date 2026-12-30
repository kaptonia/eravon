
#[cfg(test)]
pub(crate) mod tests {
    use crate::house::action::Action;
    use crate::house::i18n::{t, Key};
    use crate::house::shell::Seat;
    use crate::house::web::OPENED;
    use crate::shell::Shell;
    use crate::window::house::windrive::WinDrive;
    use eravon_literals::json::In;
    use eravon_ui::egui;

    const NOW: u64 = 1_765_000_000;
    const PIN: &str = "27618394";

    fn alone(name: &str, flag: &str) -> bool {
        if std::env::var(flag).is_ok() {
            return true;
        }
        let me = std::env::current_exe().expect("this test binary");
        let out = std::process::Command::new(me).args([format!("window::house::web_live::tests::{name}"), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, "1").output().expect("the child runs");
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        false
    }

    pub(crate) struct Keys {
        pub buyer: String,
        pub seller: String,
        pub other: String,
        pub old: String,
        pub sellers: Vec<String>,
    }

    pub(crate) fn home(tag: &str) -> (std::path::PathBuf, Shell, Keys) {
        home_with(tag, 0)
    }

    pub(crate) fn home_with(tag: &str, sellers: usize) -> (std::path::PathBuf, Shell, Keys) {
        use eravon_vault::{identity, places, register, roles::Role};
        let root = std::env::temp_dir().join(format!("eravon-web-live-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data").display().to_string();
        std::fs::create_dir_all(&data).expect("the data root");
        let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(&data)), user_home: None });
        assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once");
        eravon_vault::keybox::set_pin(PIN).expect("the key box opens");
        let made_at = |role: Role, together: bool| {
            let s = eravon_vault::key::generate().expect("a fresh key");
            let row = register::change(|reg| identity::add_existing(reg, &s, role, false, "")).expect("listed");
            let was = row.home(role).expect("a seated home");
            if !together {
                return row.address(role).expect("a seated key").hex();
            }
            register::change_listed(|reg| Ok(identity::rehome(reg, &was, std::path::Path::new(&data)))).expect("the register follows");
            row.address(role).expect("a seated key").hex()
        };
        let made = |role: Role| made_at(role, true);
        let k = Keys { buyer: made(Role::Grantee), seller: made(Role::Author), other: made(Role::Grantee), old: made(Role::Grantee), sellers: (0..sellers).map(|_| made_at(Role::Author, false)).collect() };
        let st = eravon_vault::store::open_write(&data, crate::house::seam::WRITER, NOW).expect("the store opens");
        for a in [&k.buyer, &k.seller, &k.other].into_iter().chain(&k.sellers) {
            st.init_identity(a, NOW).expect("in the store");
        }
        eravon_vault::store::change_identity(&data, &k.buyer, |t| t.former = vec![k.old.clone()]).expect("a key changed before");
        let run = crate::house::drive::Run { data: &data, lang: crate::house::i18n::Lang::Zh, budget_ms: 5_000, now: NOW, door_tallied: std::cell::Cell::new(0), registries: Vec::new(), home: String::new(), passcode: Some(PIN.into()) };
        let mut sh = crate::house::drive::booted(&run).expect("the home boots unlocked");
        sh.desk.addr = k.buyer.clone();
        sh.desk.sh.set_seat(Seat::Buyer);
        sh.desk.wizard_due = false;
        sh.desk.wizard_up = None;
        sh.desk.ready.seat = true;
        sh.desk.clock = Some(NOW);
        (root, sh, k)
    }

    fn b64(s: &str) -> String {
        eravon_terms::form::b64url_encode(s.as_bytes())
    }

    const NONCE: &str = "0123456789abcdefNONCE";
    const ACCOUNT: &str = "buyer_7f3a";

    fn prove(a: &str, x: u64) -> String {
        format!("eravon://prove?a={a}&u={ACCOUNT}&n={NONCE}&x={x}&back={}", b64("https://market.example/p?u=buyer_7f3a#top"))
    }

    fn login(a: Option<&str>, x: u64) -> String {
        format!("eravon://login?n={NONCE}&x={x}&back={}{}", b64("https://market.example/in"), a.map(|a| format!("&a={a}")).unwrap_or_default())
    }

    pub(crate) fn st(pairs: &[(&str, &str)]) -> In {
        let body = pairs.iter().map(|(k, v)| format!("\"{k}\":\"{v}\"")).collect::<Vec<_>>().join(",");
        eravon_literals::json::read(format!("{{{body}}}").as_bytes()).expect("a step")
    }

    fn opened() -> Vec<String> {
        std::mem::take(&mut OPENED.lock().expect("the stand-in").1)
    }

    fn signer(text: &str, url: &str) -> String {
        let sig = url.split("eravon_proof=").nth(1).and_then(|s| s.split(['&', '#']).next()).expect("a proof");
        let b = eravon::hexfmt::decode(sig).expect("hex");
        let mut m = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
        m.extend_from_slice(text.as_bytes());
        let (r, s) = (b[..32].try_into().expect("r"), b[32..64].try_into().expect("s"));
        eravon::cryptox::recover_address(&eravon::cryptox::keccak256(&m), &r, &s, b[64] - 27).map(|a| eravon::hexfmt::encode(&a)).unwrap_or_default()
    }

    pub(crate) fn painted(d: &mut WinDrive) -> String {
        d.frames(60);
        d.texts()
    }

    fn files(at: &std::path::Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else {
                out.insert(p.display().to_string(), std::fs::read(&p).unwrap_or_default());
            }
        }
    }

    pub(crate) fn standing(sh: &mut Shell, seller: &str) -> String {
        let data = sh.desk.data.clone();
        if sh.home.is_none() {
            let h = crate::home::Home::open_or_create(std::path::Path::new(&data)).expect("the data folder opens");
            if sh.lock.is_none() {
                sh.lock = Some(crate::lock::take(&h).expect("the lock"));
            }
            sh.home = Some(h);
        }
        eravon_vault::store::change_home(&data, seller, |h| {
            eravon_vault::chains::only(h, eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:1".into()], ..eravon_seal::ground::Chain::new(1, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) });
        })
        .expect("a home");
        data
    }

    #[test]
    fn a_seller_without_the_order_s_receipt_here_is_still_shown_the_settle_sheet() {
        if !alone("a_seller_without_the_order_s_receipt_here_is_still_shown_the_settle_sheet", "ERAVON_WEB_LIVE_SETTLE") {
            return;
        }
        let (root, mut sh, k) = home("settle");
        let data = standing(&mut sh, &k.seller);
        let mut row = crate::house::shown::bo::tests::row(eravon_orders::status::Word::JudgeOverdue, 1).row;
        row.record = String::new();
        row.decimals = Some(6);
        let wire = crate::house::orders::wire_on(&data, &k.seller, 1).expect("a wire");
        let (mut detail, _) = eravon_cli::deskops::orderpage::read_detail(&data, &k.seller, &crate::house::orders::sw(&wire), &row);
        let n = eravon_terms::u256::U256::from_u64;
        detail.advance = Some(Ok(eravon_dispute::refund::Settling { due: eravon_watch::pool::Due::Resigned, received: Some(eravon_dispute::refund::Received { buyer: n(5_000_000), seller: n(21_200_000), judge: n(0) }) }));
        let mut os = crate::house::orders::Orders { me: k.seller.clone(), table: Some(Ok(vec![row.clone()])), sel: Some(row.instance.clone()), sel_chain: Some(1), advance_ask: true, ..Default::default() };
        os.open.detail = Some(detail);
        assert!(os.order.is_none(), "no receipt of this order is kept here");
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.shell_mut().desk.addr = k.seller.clone();
        d.shell_mut().desk.sh.set_seat(Seat::Seller);
        d.shell_mut().go_page_now(Some(crate::house::seller::Page::Orders));
        for _ in 0..40 {
            d.shell_mut().desk.sh.set_seat(Seat::Seller);
            d.shell_mut().desk.sh.seller.orders = Some(os.clone());
            d.frames(1);
        }
        let said = d.texts();
        assert!(said.contains("21.2"), "victim: a seller on another computer who presses Settle and sees nothing happen: {said}");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn kept(instance: &str) -> eravon_watch::order::Order {
        let none = String::new;
        eravon_watch::order::Order { id: "o1".into(), case_id: format!("0x{:0>64}", "7"), instance: instance.into(), buyer_key: none(), buyer_payout: none(), verdict: none(), token: none(), need: "1200000".into(), open_by: 0, candidate: 0, expiry: 0, state: eravon_watch::order::State::Deployed, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: "paste".into(), opened: 0, extra: Vec::new() }
    }

    #[test]
    fn a_seller_offers_a_settlement_from_the_overview_while_the_case_is_open_and_no_dispute_is_needed() {
        if !alone("a_seller_offers_a_settlement_from_the_overview_while_the_case_is_open_and_no_dispute_is_needed", "ERAVON_WEB_LIVE_OFFER") {
            return;
        }
        use eravon_orders::status::Word;
        let (root, mut sh, k) = home("offer");
        let data = standing(&mut sh, &k.seller);
        let wire = crate::house::orders::wire_on(&data, &k.seller, 1).expect("a wire");
        let orders = |word: Word, offer: Option<(u64, u64)>| {
            let mut row = crate::house::shown::bo::tests::row(word, 1).row;
            row.decimals = Some(6);
            let (detail, _) = eravon_cli::deskops::orderpage::read_detail(&data, &k.seller, &crate::house::orders::sw(&wire), &row);
            let mut os = crate::house::orders::Orders { me: k.seller.clone(), table: Some(Ok(vec![row.clone()])), sel: Some(row.instance.clone()), sel_chain: Some(1), ..Default::default() };
            (os.open.detail, os.open.offer) = (Some(detail), offer);
            os.order = Some(kept(&row.instance));
            os
        };
        let cases = [(orders(Word::AwaitConfirm, None), true, false), (orders(Word::AwaitConfirm, Some((3_000, NOW + 9))), true, true), (orders(Word::ConfirmPassed, None), true, false), (orders(Word::Settled, None), false, false)];
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.shell_mut().desk.addr = k.seller.clone();
        d.shell_mut().desk.sh.set_seat(Seat::Seller);
        d.shell_mut().go_page_now(Some(crate::house::seller::Page::Orders));
        d.size = egui::vec2(1180.0, 1500.0);
        for (n, (os, key, sent)) in cases.into_iter().enumerate() {
            for _ in 0..40 {
                d.shell_mut().desk.sh.set_seat(Seat::Seller);
                d.shell_mut().desk.sh.seller.orders = Some(os.clone());
                d.frames(1);
            }
            let page = d.texts();
            assert_eq!((page.contains("达成和解"), page.contains("和解提议")), (key, sent), "victim: a seller who agreed on a part of the money and must wait for a dispute to offer it: {n} | {page}");
        }
        let mut os = orders(Word::AwaitConfirm, None);
        let sent = |bps: u64, live: bool| eravon_cli::deskops::settle::Sent { buyer_bps: bps, expiry: NOW + 9, at: NOW, tx: "0x1".into(), link: "eravon://open?e=S".into(), live };
        if let Some(v) = os.open.detail.as_mut() {
            v.offers = Some(Ok(vec![sent(4_000, true), sent(3_000, false)]));
        }
        for sheet in [false, true] {
            os.open.settle = sheet.then(Default::default);
            for _ in 0..40 {
                d.shell_mut().desk.sh.set_seat(Seat::Seller);
                d.shell_mut().desk.sh.seller.orders = Some(os.clone());
                d.frames(1);
            }
            let page = d.texts();
            assert!(page.contains("和解提议") && page.contains("40") && page.contains(&t(Key::OrdersOfferAt)) && !page.contains("30%"), "victim: a seller on another computer whose offer is on the board and nowhere on the page: {page}");
            assert_eq!(page.contains(&t(Key::OrdersOfferStands)), sheet, "victim: a seller who sends a second offer believing it replaces the first: {page}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_update_posted_for_a_vault_that_has_not_registered_the_key_says_so_on_its_page() {
        if !alone("an_update_posted_for_a_vault_that_has_not_registered_the_key_says_so_on_its_page", "ERAVON_WEB_LIVE_VAULT") {
            return;
        }
        use eravon_cli::deskops::relist as rl;
        let (root, mut sh, k) = home("vault");
        let _ = standing(&mut sh, &k.seller);
        let report = rl::Report { done: vec![rl::Done { id: "p".into(), chain: 1, got: Ok(rl::Moved { done: true, vault: Some(Some(false)), ..Default::default() }) }], gas: Vec::new() };
        let mut g = crate::house::seller::Goods::blank(&k.seller);
        g.updates = Some(crate::house::seller::relist::Updates { report: Some(report), ..Default::default() });
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.shell_mut().desk.addr = k.seller.clone();
        d.shell_mut().desk.sh.set_seat(Seat::Seller);
        d.shell_mut().settings.role = eravon_vault::roles::Role::Author;
        d.shell_mut().go_page_now(Some(crate::house::seller::Page::Goods));
        for _ in 0..40 {
            d.shell_mut().desk.sh.set_seat(Seat::Seller);
            d.shell_mut().desk.sh.seller.goods = Some(g.clone());
            d.frames(1);
        }
        let want = crate::house::i18n::filln(Key::GoodsVaultUnheld, &[&crate::house::coin::chain_name(1, None)]);
        let said = d.texts();
        assert!(said.contains(&t(Key::BundleBackGoods)), "the update page is up: {said}");
        assert!(said.contains(&want), "victim: a seller whose updated products are shown done while no buyer can pay for them: {said}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_proof_is_signed_by_whichever_key_here_holds_the_address_and_nothing_else_moves() {
        if !alone("a_proof_is_signed_by_whichever_key_here_holds_the_address_and_nothing_else_moves", "ERAVON_WEB_LIVE_PROVE") {
            return;
        }
        let (root, sh, k) = home("prove");
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.frames(20);
        let disk = || {
            let mut m = std::collections::BTreeMap::new();
            files(&root, &mut m);
            m.retain(|k, _| std::path::Path::new(k).file_name() != Some(std::ffi::OsStr::new("identity.json")));
            m
        };
        let data = root.join("data").display().to_string();
        let settings = |who: &str| eravon_vault::store::read_identity(&data, who).expect("the settings read");
        let (before, was) = (disk(), settings(&k.buyer));
        for (a, name) in [(&k.buyer, "买家"), (&k.other, "买家"), (&k.seller, "卖家"), (&k.old, "旧钥")] {
            let u = prove(&a.to_ascii_uppercase().replacen("0X", "0x", 1), NOW + 600);
            d.shell_mut().take_url(&u);
            let said = painted(&mut d);
            for w in ["证明地址归属", "market.example", ACCOUNT, "如果这不是你的账号,请取消。", a.as_str(), name, t(Key::CfBack).as_str(), t(Key::GoodsTabConfirm).as_str()] {
                assert!(said.contains(w), "{name}: the card says {w}: {said}");
            }
            d.step(Action::WebAnswer, &st(&[("v", "go")])).expect("confirmed");
            let got = opened();
            assert_eq!(got.len(), 1, "{name}");
            let l = eravon_cli::deskops::web::prove_of(&u).expect("one").expect("read");
            assert_eq!(signer(&eravon_cli::deskops::web::prove_text(&l), &got[0]), *a, "victim: a buyer whose proof names another key");
            assert!(got[0].starts_with(&format!("https://market.example/p?u=buyer_7f3a&eravon_status=proved&eravon_address={a}&eravon_proof=0x")) && got[0].ends_with("#top"), "{}", got[0]);
            let said = painted(&mut d);
            assert!([Key::PvDone, Key::WebReturn, Key::WebCopy, Key::ToastClose].into_iter().all(|w| said.contains(&t(w))) && !said.contains("无法打开浏览器"), "{said}");
            d.step(Action::WebAnswer, &st(&[("v", "again")])).expect("the site once more");
            assert_eq!(opened(), got, "the same address again");
            d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
            let sh = d.shell_mut();
            assert!(sh.desk.web.is_none() && sh.desk.addr == k.buyer && sh.desk.seat() == Seat::Buyer, "{name}: the seat and the identity stay");
        }
        d.shell_mut().take_url(&prove(&k.buyer, NOW + 600));
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("cancelled");
        assert!(opened().is_empty() && d.shell_mut().desk.web.is_none(), "a cancel signs nothing and opens nothing");
        OPENED.lock().expect("the stand-in").0 = false;
        d.shell_mut().take_url(&prove(&k.buyer, NOW + 600));
        d.step(Action::WebAnswer, &st(&[("v", "go")])).expect("confirmed");
        assert!(painted(&mut d).contains("无法打开浏览器。请复制返回地址,在浏览器中打开。"));
        assert_eq!(disk(), before, "nothing of it stays on this machine");
        let now = settings(&k.buyer);
        assert!([&k.buyer, &k.other, &k.seller, &k.old].iter().all(|a| now.signed_out.iter().any(|(_, x)| x.eq_ignore_ascii_case(a))), "only that these keys signed outside, for the fee taken from them later: {:?}", now.signed_out);
        assert_eq!(eravon_store::settings::Identity { signed_out: Vec::new(), ..now }, was, "and nothing of the site");
        let trace = format!("{:?}", d.shell_mut().desk.tr);
        assert!(!trace.contains(ACCOUNT) && !trace.contains(NONCE) && !trace.contains("eravon_proof"), "victim: a person whose trace, sent to someone, carries the proof: {trace}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_sign_in_takes_the_identity_picked_and_starts_from_the_one_the_site_remembers() {
        if !alone("a_sign_in_takes_the_identity_picked_and_starts_from_the_one_the_site_remembers", "ERAVON_WEB_LIVE_LOGIN") {
            return;
        }
        let (root, sh, k) = home("login");
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.frames(20);
        let u = login(Some("0x00000000000000000000000000000000000000ab"), NOW + 600);
        d.shell_mut().take_url(&u);
        let said = painted(&mut d);
        for w in ["登录网站", "market.example", "如果不是你本人正在登录此网站,请取消。", "身份", k.buyer.as_str(), t(Key::CfBack).as_str(), t(Key::LgOk).as_str()] {
            assert!(said.contains(w), "{w}: {said}");
        }
        let ids: Vec<String> = d.shell_mut().desk.web.as_ref().expect("a card").ids.iter().map(|h| h.address.clone()).collect();
        assert_eq!(ids, vec![k.buyer.clone(), k.old.clone(), k.seller.clone(), k.other.clone()], "every identity here, an old key after its own");
        for (a, seat) in [(&k.seller, "seller"), (&k.old, "buyer"), (&k.other, "buyer")] {
            let i = ids.iter().position(|x| x == a).expect("listed").to_string();
            d.step(Action::WebPick, &st(&[("n", &i)])).expect("picked");
            assert!(painted(&mut d).contains(a.as_str()));
            d.step(Action::WebAnswer, &st(&[("v", "go")])).expect("signed in");
            let got = opened();
            let l = eravon_cli::deskops::web::login_of(&u).expect("one").expect("read");
            assert_eq!(signer(&eravon_cli::deskops::web::login_text(&l, a), &got[0]), *a);
            assert!(got[0].starts_with(&format!("https://market.example/in?eravon_status=login&eravon_address={a}&eravon_seat={seat}&eravon_proof=0x")), "{}", got[0]);
            let said = painted(&mut d);
            assert!(said.contains("已确认") && said.contains("请勿将返回地址发给他人。"), "{said}");
            d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
            assert!(d.shell_mut().desk.addr == k.buyer && d.shell_mut().desk.seat() == Seat::Buyer);
            d.shell_mut().take_url(&u);
        }
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
        d.shell_mut().take_url(&login(Some(&k.other), NOW + 600));
        assert_eq!(d.shell_mut().desk.web.as_ref().map(|c| c.ids[c.at].address.clone()), Some(k.other.clone()), "the one used on this site before");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_link_late_unheld_or_badly_formed_says_so_and_one_come_while_locked_waits() {
        if !alone("a_link_late_unheld_or_badly_formed_says_so_and_one_come_while_locked_waits", "ERAVON_WEB_LIVE_SAID") {
            return;
        }
        let (root, mut sh, k) = home("said");
        let none = "0x00000000000000000000000000000000000000ab";
        for (u, head, next) in [
            (prove(none, NOW + 600), Key::PvNoKey, Key::PvNoKeyNext),
            (prove(&k.buyer, NOW), Key::PvLate, Key::PvAgain),
            (prove(&k.buyer, NOW + 3601), Key::PvBad, Key::PvAgain),
            ("eravon://prove?a=0x1".to_string(), Key::PvBad, Key::PvAgain),
            (login(None, NOW), Key::LgLate, Key::LgAgain),
            (login(None, NOW + 3601), Key::LgBad, Key::LgAgain),
        ] {
            sh.take_url(&u);
            let toast = sh.desk.sh.toasts.last().expect("said");
            assert_eq!((toast.head.clone(), toast.next.clone()), (t(head), t(next)), "{u}");
            assert!(sh.desk.web.is_none(), "no card: {u}");
            assert!(!u.contains(none) || toast.detail.as_deref().is_some_and(|d| d.contains(none)), "the address is under the details");
        }
        for u in [prove(&k.buyer, NOW + 600), login(None, NOW + 600)] {
            sh.take_url(&u);
            assert!(sh.desk.web.is_some());
            sh.desk.clock = Some(NOW + 600);
            let said = crate::house::exec::run(&mut sh, &crate::house::act::Act::with(Action::WebAnswer, &[("v", "go")])).expect("answered");
            assert!(said.ends_with("_EXPIRED") && opened().is_empty() && sh.desk.web.is_none(), "victim: a person whose late press still signs: {said}");
            sh.desk.clock = Some(NOW);
        }
        let go = |sh: &mut crate::shell::Shell| crate::house::exec::run(sh, &crate::house::act::Act::with(Action::WebAnswer, &[("v", "go")])).expect("answered");
        let (first, second) = (login(None, NOW + 600), prove(&k.buyer, NOW + 600));
        sh.take_url(&first);
        sh.take_url(&second);
        assert!(crate::house::web::kind(&first) == "login" && sh.desk.pending_url.len() == 1, "a card that asks is not pushed aside");
        sh.desk.pending_url.clear();
        go(&mut sh);
        assert_eq!(opened().len(), 1);
        sh.take_url(&second);
        assert!(sh.desk.pending_url.is_empty() && sh.desk.web.as_ref().is_some_and(|c| c.done.is_none() && matches!(c.want, crate::house::web::Want::Prove(_))), "victim: a person signed in who goes on to prove an address and sees nothing happen until the old card is closed");
        OPENED.lock().expect("the stand-in").0 = false;
        go(&mut sh);
        assert_eq!(opened().len(), 1);
        sh.take_url(&first);
        assert!(sh.desk.pending_url.len() == 1 && sh.desk.web.as_ref().is_some_and(|c| c.done.is_some()), "victim: one whose browser did not open and whose return address, to be copied by hand, is taken off the screen");
        OPENED.lock().expect("the stand-in").0 = true;
        sh.desk.pending_url.clear();
        sh.desk.web = None;
        sh.desk.sh.set_seat(Seat::Buyer);
        sh.desk.sh.paylink = Some(crate::house::paylink::PayLink::default());
        for (u, head) in [(prove(&k.buyer, NOW + 600), Key::PvNotPay), (login(None, NOW + 600), Key::LgNotPay)] {
            let _ = crate::house::exec::run(&mut sh, &crate::house::act::Act::with(Action::PlOpen, &[("link", &u)]));
            let toast = sh.desk.sh.toasts.last().expect("said");
            assert_eq!((toast.head.clone(), toast.next.clone()), (t(head), t(Key::WebOpenIt)));
            assert!(sh.desk.web.is_none(), "the payment field opens no card");
        }
        sh.desk.wizard_up = Some("unlock");
        let u = prove(&k.buyer, NOW + 600);
        sh.take_url(&u);
        assert!(sh.desk.web.is_none() && sh.desk.pending_url.contains(&u), "behind the lock it waits");
        sh.desk.wizard_up = None;
        for _ in 0..200 {
            let _ = sh.drain_at(0.0);
            sh.house_tick();
            if sh.desk.web.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(sh.desk.web.is_some() && sh.desk.pending_url.is_empty(), "and is asked once it is open");
        let _ = std::fs::remove_dir_all(&root);
    }

    pub(crate) fn on_a_chain(root: &std::path::Path, k: &Keys) -> crate::house::post::bench_chain::stub::Stub {
        use crate::house::post::bench_chain::stub::{Parties, Stub};
        let stub = Stub::start(Parties { seller: k.seller.clone(), buyer: k.buyer.clone(), sender: k.buyer.clone(), instance: "0x00000000000000000000000000000000000000c1".into(), case_id: [0; 32] });
        let data = root.join("data").display().to_string();
        for who in [&k.buyer, &k.seller, &k.other].into_iter().chain(&k.sellers) {
            eravon_vault::store::found_home(&data, who, 1, false).expect("a home on chain 1");
            eravon_vault::store::write_endpoints(&data, who, std::slice::from_ref(&stub.url)).expect("the stub is the node");
        }
        stub
    }

    fn consent(chain: u64, a: &str, by: &str) -> String {
        format!("eravon://consent?c={chain}&a={a}&r=0x{}&b=0x{}&back={}", "d1".repeat(32), by.repeat(32), b64("https://market.example/broker?v=2#split"))
    }

    fn until(d: &mut WinDrive, what: &str, done: impl Fn(&Shell) -> bool) -> String {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !done(d.shell_mut()) {
            if std::time::Instant::now() >= end {
                let under = format!("{:?}", d.shell_mut().desk.web_consent);
                panic!("{what}: {under} {}", d.texts());
            }
            d.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        painted(d)
    }

    fn quoted(sh: &Shell) -> bool {
        sh.desk.web_consent.as_ref().is_some_and(|u| u.fee.is_some())
    }

    fn handed(raw: &[u8]) -> (String, String, Vec<u8>, Vec<u8>) {
        use eravon_chain::rlp::{decode_all, Item};
        let Some(Item::List(v)) = raw.strip_prefix(&[2u8]).and_then(decode_all) else { panic!("a type 2 transaction") };
        let at = |i: usize| if let Item::Bytes(b) = &v[i] { b.clone() } else { panic!("bytes at {i}") };
        let n = |i: usize| at(i).iter().fold(0u64, |n, b| (n << 8) | u64::from(*b));
        let word = |b: Vec<u8>| -> [u8; 32] { [vec![0; 32 - b.len()], b].concat().try_into().expect("a word") };
        let to = eravon::hexfmt::encode(&at(5));
        let tx = eravon_standard::tx::assemble(n(0), n(1), &word(at(2)), &word(at(3)), n(4), &to, &word(at(6)), &at(7)).expect("the same transaction");
        let from = eravon::cryptox::recover_address(&tx.digest(), &word(at(10)), &word(at(11)), n(9) as u8).map(|a| eravon::hexfmt::encode(&a)).expect("a signer");
        (from, to, at(6), at(7))
    }

    #[test]
    fn a_consent_goes_out_from_the_address_the_declaration_names_an_old_key_too_and_nothing_else_is_sent() {
        if !alone("a_consent_goes_out_from_the_address_the_declaration_names_an_old_key_too_and_nothing_else_is_sent", "ERAVON_WEB_LIVE_CONSENT") {
            return;
        }
        use eravon_cli::deskops::{consent as c, web as w};
        let (root, mut sh, k) = home("consent");
        let _ = standing(&mut sh, &k.seller);
        let stub = on_a_chain(&root, &k);
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.frames(20);
        let data = root.join("data").display().to_string();
        for (n, (a, owner, name)) in [(&k.buyer, &k.buyer, "买家"), (&k.seller, &k.seller, "卖家"), (&k.old, &k.buyer, "旧钥")].into_iter().enumerate() {
            let u = consent(1, &a.to_ascii_uppercase().replacen("0X", "0x", 1), &format!("e{n}"));
            let l = w::consent_of(&u).expect("one").expect("read");
            d.shell_mut().take_url(&u);
            let said = until(&mut d, "the fee is read", quoted);
            for x in ["同意更换分成声明", "market.example", a.as_str(), name, l.replaces.as_str(), l.by.as_str(), "以太坊主网", t(Key::WlFee).as_str(), t(Key::CsWarn).as_str(), t(Key::CfBack).as_str(), "同意并发出"] {
                assert!(said.contains(x), "{name}: the card says {x}: {said}");
            }
            assert!(!said.contains(&t(Key::MsgEvFeeReading)) && stub.sent() == n && opened().is_empty(), "nothing goes before the press");
            d.step(Action::WebAnswer, &st(&[("v", "go")])).expect("pressed");
            let said = until(&mut d, "it is out", |sh| sh.desk.web.as_ref().is_some_and(|c| c.done.is_some()));
            assert!([Key::PhoneOrdersNoteSentWaiting, Key::WebReturn, Key::WebCopy, Key::ToastClose].into_iter().all(|x| said.contains(&t(x))), "{said}");
            let raws = stub.on(|t| t.raws.clone());
            assert_eq!(raws.len(), n + 1, "{name}: one transaction");
            let (from, to, value, sent) = handed(&raws[n]);
            assert_eq!(from, *a, "victim: a broker whose consent is read by no one because another of their keys published it");
            assert_eq!((to.as_str(), value.is_empty(), sent), ("0x5da2894fc5260832330305f50f948401b3c904d8", true, c::call(&l).expect("a call").data), "{name}");
            let tx = eravon::hexfmt::encode(&eravon::cryptox::keccak256(&raws[n]));
            assert_eq!(opened(), [format!("https://market.example/broker?v=2&eravon_status=consent_sent&eravon_tx={tx}#split")]);
            let row = eravon_wallet::tx::list(&data, owner).expect("the list").into_iter().find(|x| x.hash == tx).expect("victim: a broker who cannot find the transaction they sent");
            assert_eq!((row.kind.as_str(), row.from.as_str(), crate::house::wallet::kind_words(crate::lang::Lang::Zh, &row.kind)), ("consent", a.as_str(), "同意更换".to_string()));
            until(&mut d, "it is seen on chain", |sh| sh.tasks.flying().is_empty());
            assert_eq!(stub.sent(), n + 1, "{name}: watching it to the chain sends nothing more");
            let s = d.shell_mut().desk.session.fork().expect("open");
            let key = s.key_for(a).expect("a key");
            assert!(eravon_cli::deskops::direct::open(a, &key).expect("read").is_empty(), "victim: a broker shown as still waiting for a transaction that is on chain");
            d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
            let sh = d.shell_mut();
            assert!(sh.desk.web.is_none() && opened().is_empty() && sh.desk.addr == k.buyer && sh.desk.seat() == Seat::Buyer, "{name}: the seat and the identity stay");
        }
        let trace = format!("{:?}", d.shell_mut().desk.tr);
        assert!(trace.contains(&eravon::hexfmt::encode(&[0xe0; 32])) && !trace.contains("market.example"), "the two ids and the transaction, not the site: {trace}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_consent_not_pressed_not_paid_for_or_not_ours_sends_nothing_and_says_why() {
        if !alone("a_consent_not_pressed_not_paid_for_or_not_ours_sends_nothing_and_says_why", "ERAVON_WEB_LIVE_CONSENT_NOT") {
            return;
        }
        use eravon_cli::deskops::{consent as c, underway, web as w};
        let (root, mut sh, k) = home("consent-not");
        let _ = standing(&mut sh, &k.seller);
        let stub = on_a_chain(&root, &k);
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.frames(20);
        let none = "0x00000000000000000000000000000000000000ab";
        for (u, head, next) in [
            (consent(1, none, "d2"), Key::CsNoKey, format!("{none}\n{}", t(Key::CsNoKeyNext))),
            (consent(56, &k.buyer, "d2"), Key::CsNoChain, String::new()),
            (consent(1, &k.buyer, "d1"), Key::CsBad, t(Key::PvAgain)),
        ] {
            d.shell_mut().take_url(&u);
            let toast = d.shell_mut().desk.sh.toasts.last().cloned().expect("said");
            assert_eq!((toast.head, toast.next), (t(head), next), "{u}");
            assert!(d.shell_mut().desk.web.is_none(), "no card: {u}");
        }
        let cancelled = "https://market.example/broker?v=2&eravon_status=consent_cancelled#split";
        d.shell_mut().take_url(&consent(1, &k.buyer, "d2"));
        until(&mut d, "the fee is read", quoted);
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("cancelled");
        assert_eq!((opened(), d.shell_mut().desk.web.is_none(), stub.sent()), (vec![cancelled.to_string()], true, 0));

        d.shell_mut().take_url(&consent(8453, &k.buyer, "d2"));
        let said = until(&mut d, "the chain is looked up", quoted);
        let far = w::consent_of(&consent(8453, &k.buyer, "d2")).expect("one").expect("read");
        let why = crate::house::consent::shown(d.shell_mut(), &far).trouble.expect("said on the card");
        assert!(said.contains(&why) && !why.contains("chain-add") && !why.contains("E_"), "victim: a broker asked on a chain this home has not added, told to type a command: {why}");
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("cancelled");
        assert_eq!(opened(), [cancelled]);

        stub.on(|t| t.natives = vec![(k.buyer.clone(), 5)]);
        d.shell_mut().take_url(&consent(1, &k.buyer, "d2"));
        let said = until(&mut d, "the fee is read", quoted);
        let l = w::consent_of(&consent(1, &k.buyer, "d2")).expect("one").expect("read");
        let shown = crate::house::consent::shown(d.shell_mut(), &l);
        assert!(!shown.ready && shown.trouble.as_deref().is_some_and(|x| x.contains(&k.buyer) && said.contains(x)), "victim: a broker with several addresses who tops up another one: {said}");
        d.step(Action::WebAnswer, &st(&[("v", "go")])).expect("pressed by a script all the same");
        until(&mut d, "it is refused", |sh| sh.desk.web_consent.as_ref().is_some_and(|u| u.said.is_some()));
        assert_eq!((stub.sent(), d.shell_mut().desk.web.as_ref().is_some_and(|c| c.done.is_none()), opened().len()), (0, true, 0), "the card stays and nothing went");
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("cancelled");
        assert_eq!(opened(), [cancelled]);

        stub.on(|t| t.natives.clear());
        d.shell_mut().take_url(&consent(1, &k.buyer, "d2"));
        until(&mut d, "the fee is read", quoted);
        let who = d.shell_mut().desk.web.as_ref().expect("a card").ids[0].clone();
        let stopped = crate::house::seller::Said::bad(eravon_cli::stop::E_SEND_STOPPED, "");
        crate::house::consent::land(d.shell_mut(), crate::house::consent::Got::Sent(l.clone(), who, Err(stopped)), false);
        assert_eq!((opened(), d.shell_mut().desk.web.is_none()), (vec![cancelled.to_string()], true), "cancelled while it was being made ready: nothing was handed over, and the website is told so");

        let held = d.shell_mut().home.take();
        d.shell_mut().take_url(&consent(1, &k.buyer, "d2"));
        until(&mut d, "the fee is read", quoted);
        d.shell_mut().home = None;
        let _ = d.shell_mut().desk.web.clone().map(|_| crate::house::web::answer(d.shell_mut(), "go"));
        let shown = crate::house::consent::shown(d.shell_mut(), &l);
        assert!(shown.trouble.is_some() && !shown.sending && stub.sent() == 0, "victim: a broker who presses while this window may not write and sees nothing happen");
        d.shell_mut().home = held;
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("cancelled");
        assert_eq!(opened(), [cancelled]);

        let call = c::call(&l).expect("a call");
        let about = underway::About { owner: k.buyer.clone(), kind: c::KIND.into(), ..Default::default() };
        underway::note(1, &k.buyer, &call.to, &call.data, "0", Some(&about), 0, &format!("0x{}", "ab".repeat(32))).expect("signed and written down, its hand-over cut off");
        d.shell_mut().take_url(&consent(1, &k.buyer, "d2"));
        until(&mut d, "the fee is read", quoted);
        d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
        assert!(opened().is_empty() && d.shell_mut().desk.web.is_none(), "victim: a website told that nothing was sent while a consent may be on its way");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_consent_link_waits_behind_the_lock_and_is_no_payment() {
        if !alone("a_consent_link_waits_behind_the_lock_and_is_no_payment", "ERAVON_WEB_LIVE_CONSENT_WAITS") {
            return;
        }
        let (root, mut sh, k) = home("consent-waits");
        let u = consent(1, &k.buyer, "d2");
        sh.desk.sh.paylink = Some(crate::house::paylink::PayLink::default());
        let _ = crate::house::exec::run(&mut sh, &crate::house::act::Act::with(Action::PlOpen, &[("link", &u)]));
        let toast = sh.desk.sh.toasts.last().expect("said");
        assert_eq!((toast.head.clone(), toast.next.clone()), (t(Key::CsNotPay), t(Key::WebOpenIt)));
        assert!(sh.desk.web.is_none(), "the payment field opens no card");
        sh.desk.wizard_up = Some("unlock");
        sh.take_url(&u);
        assert!(sh.desk.web.is_none() && sh.desk.pending_url.contains(&u), "behind the lock it waits");
        sh.desk.wizard_up = None;
        for _ in 0..400 {
            let _ = sh.drain_at(0.0);
            sh.house_tick();
            if sh.desk.web.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(sh.desk.web.as_ref().is_some_and(|c| matches!(c.want, crate::house::web::Want::Consent(_))) && sh.desk.pending_url.is_empty(), "and is asked once it is open");
        let _ = std::fs::remove_dir_all(&root);
    }

    fn a_payment_that_failed(sh: &mut Shell) {
        use crate::house::paylink::{reread_tests::opened, PayLink};
        let link = "eravon://a";
        let payout = "0x00000000000000000000000000000000000000aa".to_string();
        let mut o = opened();
        (o.gap, o.source, o.seller_key) = (None, payout.clone(), payout.clone());
        sh.desk.sh.paylink = Some(PayLink { owner: sh.desk.addr.clone(), link: link.into(), opened_for: link.into(), opened: Some(Ok(o)), payout, chain: Some(1), paid: Some(Err(crate::house::seller::Said::bad("E_V_REVERTED", "0xab"))), ..PayLink::default() });
        assert!(sh.go_page_now(Some(crate::house::seller::Page::PayLink)));
    }

    fn paying_again(sh: &mut Shell) -> std::sync::mpsc::Sender<()> {
        let (go, wait) = std::sync::mpsc::channel();
        sh.desk.acting = Some(Action::PlPay);
        assert!(sh.house_spawn(crate::task::Kind::PayLink, crate::house::desk::Site::Page, crate::house::flow::Ask::Act, move |_| {
            let _ = wait.recv();
            crate::house::landed::Landed::Sync(None, None)
        }));
        sh.desk.acting = None;
        go
    }

    #[test]
    fn a_payment_tried_again_no_longer_shows_the_failure_before_it() {
        if !alone("a_payment_tried_again_no_longer_shows_the_failure_before_it", "ERAVON_WEB_LIVE_AGAIN") {
            return;
        }
        let (root, mut sh, k) = home("pay-again");
        let _ = standing(&mut sh, &k.seller);
        let _stub = on_a_chain(&root, &k);
        a_payment_that_failed(&mut sh);
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.size = egui::vec2(1100.0, 1900.0);
        d.frames(40);
        a_payment_that_failed(d.shell_mut());
        let failed = crate::house::i18n::get(crate::house::i18n::Lang::Zh, crate::house::i18n::Key::PlPayFailed).0;
        let phone = |d: &mut WinDrive| String::from_utf8_lossy(&eravon_literals::json::write(&eravon_literals::json::Out::O(crate::house::shown::pay::shown(d.shell_mut())))).contains(&failed);
        let shown = painted(&mut d);
        assert!(shown.contains(&failed) && phone(&mut d), "it failed, and says so: {shown}");
        let go = paying_again(d.shell_mut());
        assert!(!painted(&mut d).contains(&failed), "victim: a buyer paying again who reads that it failed again");
        assert!(!phone(&mut d), "nor on the phone");
        let _ = go.send(());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn a_former_key_with_deposits(sh: &mut Shell, k: &Keys) {
        use eravon_wallet::balance::{Balances, Coin};
        let usdc = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
        let held = Balances { address: k.old.clone(), native: Ok("20000000000000000".into()), coins: vec![Coin { token: usdc.into(), symbol: "USDC".into(), decimals: Some(6), have: Ok("500000000".into()), worth: None }], fee_unread: false };
        let now = Balances { address: k.buyer.clone(), native: Ok("0".into()), coins: Vec::new(), fee_unread: false };
        let kept = eravon_watch::kept::Kept { id: "o1".into(), instance: format!("0x{}", "22".repeat(20)), chain: 1, token: usdc.into(), deposit: Ok(eravon_terms::u256::U256::from_dec("120000000").expect("a number")) };
        let got = eravon_cli::former::Quote { legs: vec![(usdc.into(), "380000000".into())], fee: "310000000000000".into() };
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet {
            me: k.buyer.clone(),
            purses: vec![crate::house::wallet::Purse { chain: 1, balances: Ok(now.clone()), formers: vec![held], unreached: None }],
            balances: Some(Ok(now)),
            txs: Some(Ok(Vec::new())),
            former_ask: Some(crate::house::wallet::FormerAsk { chain: 1, from: k.old.clone(), got: Ok(got), kept: vec![kept] }),
            ..Default::default()
        });
        sh.desk.wl_former = Some((1, k.old.clone()));
    }

    #[test]
    fn moving_a_former_keys_coins_says_what_is_left_for_deposits() {
        if !alone("moving_a_former_keys_coins_says_what_is_left_for_deposits", "ERAVON_WEB_LIVE_FORMER") {
            return;
        }
        let (root, mut sh, k) = home("former-kept");
        let _ = standing(&mut sh, &k.seller);
        let _stub = on_a_chain(&root, &k);
        assert!(sh.go_page_now(Some(crate::house::seller::Page::Wallet)));
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        d.size = egui::vec2(1100.0, 1200.0);
        d.frames(40);
        for _ in 0..60 {
            a_former_key_with_deposits(d.shell_mut(), &k);
            d.frames(1);
        }
        let said = d.texts();
        let kept = crate::house::i18n::get(crate::house::i18n::Lang::Zh, crate::house::i18n::Key::IdRotateKept).0;
        assert!(said.contains(&kept) && said.contains("120") && said.contains("380"), "victim: a seller moving 380 of 500 coins and never told where the 120 stay: {said}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_cards_words_stand_inside_the_window() {
        if !alone("the_cards_words_stand_inside_the_window", "ERAVON_WEB_LIVE_FITS") {
            return;
        }
        let (root, sh, k) = home("fits");
        let mut d = WinDrive::start(sh, None).expect("the window starts");
        for size in [egui::vec2(1180.0, 760.0), egui::vec2(980.0, 640.0)] {
            d.size = size;
            for u in [prove(&k.buyer, NOW + 600), login(None, NOW + 600), consent(1, &k.buyer, "d2")] {
                d.shell_mut().take_url(&u);
                d.frames(40);
                let card = d.ctx().memory(|m| m.area_rect(egui::Id::new("web-ask")));
                if let Some(r) = card {
                    assert!(r.top() >= 0.0 && r.bottom() <= size.y, "{size:?}: {r:?}");
                }
                d.step(Action::WebAnswer, &st(&[("v", "cancel")])).expect("closed");
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
