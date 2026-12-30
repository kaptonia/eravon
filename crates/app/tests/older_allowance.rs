mod common;

use common::board::{node_on, shop};
use common::PIN;
use eravon_watch::order::{self, State};

const NOW: u64 = 1_758_413_000;
const TOKEN: &str = "0x00000000000000000000000000000000000000a4";
const OWED: &str = "E_P7_FORMER_OWED";
const DOWN: &str = "http://127.0.0.1:9";

#[test]
fn an_allowance_on_the_last_contract_is_kept_while_an_order_there_needs_it_and_company_mode_takes_none_back() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    let old = eravon_literals::constants::FIRST_MAINNET.logic;
    let mut open = eravon_vault::session::Session::locked(&data);
    open.unlock(PIN).expect("the vault opens");
    eravon_vault::store::change_home(&data, &me, |h| {
        eravon_vault::chains::only(h, eravon_seal::ground::Chain { nodes: vec![s.url.clone()], log_indexes: vec![s.url.clone()], ..eravon_seal::ground::Chain::new(1, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) });
    })
    .expect("the chain");
    eravon_payways::ways::save(&data, "t", NOW, &me, &eravon_payways::ways::Edit { fund: Some(me.clone()), ..Default::default() }).expect("the vault is set");
    eravon_store::writer::let_go(&data);
    let v = s.version_on(old, 1, &me, 2_000_000_000);
    let buyer = format!("0x{}", "be".repeat(20));
    let (at, none) = (format!("0x{}", "c7".repeat(20)), String::new);
    let o = order::Order { id: "o1".into(), case_id: format!("0x{}", "cd".repeat(32)), instance: at.clone(), buyer_key: buyer.clone(), buyer_payout: buyer.clone(), verdict: "RECEIPT_BOUND".into(), token: TOKEN.into(), need: "1000".into(), open_by: 2_000_000_000, candidate: 0, expiry: 2_000_000_000, state: State::Awaiting, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: "paste".into(), opened: 0, extra: Vec::new() };
    let receipt = format!("{{\"buyerKey\":\"{buyer}\",\"buyerPayout\":\"{buyer}\",\"candidate\":0,\"openBy\":2000000000,\"prev\":\"0x{}\",\"sig\":\"\",\"termsHash\":\"{}\",\"v\":\"eravon.receipt/1\"}}", "0".repeat(40), v.terms_hash);
    let lay = || {
        order::save(&data, "t", NOW, &me, &o, &[(order::part_terms(), v.terms.clone()), (order::part_listing(), v.listing.clone()), (order::part_receipt(), receipt.clone().into_bytes())]).expect("kept");
        eravon_store::writer::let_go(&data);
    };
    lay();
    eravon_store::writer::let_go(&data);
    let line_on = |urls: &[&str]| {
        let mut a = vec!["--log-index", s.url.as_str(), "--logic", old, "--token", TOKEN, "--amount", "0"];
        urls.iter().for_each(|u| a.extend(["--endpoint", u]));
        s.run("seller-fund-setup", &a)
    };
    let line = || line_on(&[&s.url]);
    let set_to = |amount: &str| {
        let mut w = app::house::wallet::Wallet::open(&open, &data, &me, true);
        w.vault_setup(&open, &data, &me, "", NOW, 1, TOKEN, amount, old, &|| true);
        eravon_store::writer::let_go(&data);
        w.vault_set.expect("worked out").calls
    };
    let window = || set_to("");
    let zeros = ["", " ", "\u{3000}", "0", "0.0", "00", "０", "０．０"];
    let pressed = |amount: &str| {
        let script = s.h.root.join("press.json");
        std::fs::write(&script, format!("{{\"steps\":[{{\"do\":\"seat\",\"to\":\"seller\"}},{{\"do\":\"pin\",\"d\":\"{PIN}\"}},{{\"do\":\"unlock\"}},{{\"do\":\"page\",\"to\":\"wallet\"}},{{\"do\":\"wl-vault-setup\",\"token\":\"{TOKEN}\",\"amount\":\"{amount}\",\"former\":\"{old}\",\"chain\":\"1\"}}]}}")).expect("a script");
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app")).args(["drive", "--data", &data, "--script", &script.display().to_string(), "--now", &NOW.to_string(), "--budget-ms", "30000"]).env(eravon_os::HOME_VAR, &s.h.home).stdin(std::process::Stdio::null()).output().expect("the program runs");
        let v = common::answer(&out.stdout);
        let set = v.member("wallet").and_then(|w| w.member("vaultSet")).cloned().unwrap_or_else(|| panic!("the key worked nothing out: {}", String::from_utf8_lossy(&out.stdout)));
        String::from_utf8_lossy(&eravon::json::canon_bytes(&set)).into_owned()
    };
    s.board.lock().unwrap().held.push((at.clone(), 1000));
    let r = line();
    assert_eq!((r.code, r.get("reason")), (1, OWED.to_string()), "victim: a buyer whose paid order cannot open because the seller took the allowance back: {} {}", r.text, r.err);
    for z in zeros {
        assert_eq!(set_to(z).expect_err("kept").name, OWED, "victim: a buyer whose paid order cannot open because the seller typed {z:?} for the allowance there");
    }
    for z in ["0.0", "０"] {
        assert!(pressed(z).contains(OWED), "victim: the same buyer, when the seller presses the key on the wallet page with {z:?}: {}", pressed(z));
    }
    lay();
    s.board.lock().unwrap().held.clear();
    let r = line_on(&[&s.url, DOWN]);
    assert_eq!((r.code, r.get("reason")), (1, OWED.to_string()), "victim: a buyer whose paid order cannot open, the allowance taken back on one node behind that says nothing was paid: {} {}", r.text, r.err);
    let other = node_on(&s.board);
    let r = line_on(&[&s.url, &other]);
    assert_ne!(r.get("reason"), OWED, "two nodes say nothing is paid there: {} {}", r.text, r.err);
    let r = line();
    assert_ne!(r.get("reason"), OWED, "nothing is paid there: {} {}", r.text, r.err);
    for z in zeros {
        assert!(matches!(set_to(z), Ok(app::house::wallet::Setup::Calls(c)) if c.is_empty()), "nothing is paid there and nothing is given: {z:?}");
    }

    let vault_seen = |unread: bool| {
        s.board.lock().unwrap().no_allowance = unread;
        let mut w = app::house::wallet::Wallet::open(&open, &data, &me, true);
        w.read_vault(&data, &me);
        eravon_store::writer::let_go(&data);
        let v = w.vault_on(1).expect("the chain is read").as_ref().expect("the vault is read").clone();
        v.former.iter().find(|(t, f)| t.eq_ignore_ascii_case(TOKEN) && f.logic.eq_ignore_ascii_case(old)).map(|(_, f)| f.allowance).unwrap_or_else(|| panic!("the contract the waiting order is on: {:?} {:?}", v.former, v.waiting))
    };
    assert_eq!(vault_seen(false), Some(eravon_terms::u256::U256::ZERO), "read, and nothing is given");
    assert_eq!(vault_seen(true), None, "victim: a seller whose allowance covers the order and who is told it is 0");
    s.board.lock().unwrap().no_allowance = false;

    let terms = s.h.root.join("terms-on-1").display().to_string();
    let watched = |more: &[&str]| {
        let mut a = vec!["--endpoint", s.url.as_str(), "--log-index", s.url.as_str(), "--terms", terms.as_str(), "--buyer-key", buyer.as_str(), "--buyer-payout", buyer.as_str(), "--open-by", "2000000000"];
        a.extend(more);
        let r = s.run("seller-watch", &a);
        (r.get("instance"), r.text)
    };
    let (asked, plain) = (watched(&["--logic", old]), watched(&[]));
    assert!(!asked.0.is_empty() && plain.0 == asked.0, "victim: a seller told nothing was paid, asked at an address of the new contract for an order of the last one: {plain:?} {asked:?}");

    let vault = format!("0x{}", "f7".repeat(20));
    eravon_payways::ways::save(&data, "t", NOW, &me, &eravon_payways::ways::Edit { fund: Some(vault.clone()), ..Default::default() }).expect("a vault of its own");
    eravon_store::writer::let_go(&data);
    let usdc = eravon_vault::tokens::on_chain(&app::house::coin::rows(), 1).into_iter().find(|t| t.label == "USDC").expect("its USDC").address;
    let raise = |former: &str| {
        let mut w = app::house::wallet::Wallet::open(&open, &data, &me, true);
        w.vault_setup(&open, &data, &me, "", NOW, 1, &usdc, "5", former, &|| true);
        eravon_store::writer::let_go(&data);
        match w.vault_set.expect("worked out").calls {
            Ok(app::house::wallet::Setup::Calls(c)) => c.iter().map(|x| x.hex().to_lowercase()).collect::<Vec<_>>(),
            other => panic!("calls for the vault to send: {other:?}"),
        }
    };
    let to = |logic: &str| logic.trim_start_matches("0x").to_lowercase();
    let given = raise(old);
    assert!(!given.is_empty() && given.iter().any(|c| c.contains(&to(old))) && given.iter().all(|c| !c.contains(&to(eravon_literals::constants::STANDARD_TABLE.logic))), "victim: a seller with a paid order on the last contract who raises the allowance and whose order still cannot open: {given:?}");

    eravon_vault::store::change_identity(&data, &me, |t| (t.company, t.company_mode) = (format!("0x{}", "ca".repeat(20)), Some(true))).expect("company mode");
    let kept = window().expect_err("victim: a company seller who presses take back on the old contract and is handed a proposal that changes the allowance on the new one");
    assert_eq!(kept.name, "E_V_ARG");
}
