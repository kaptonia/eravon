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
    let buyer = format!("0x{}", "b1".repeat(20));
    let (at, none) = (format!("0x{}", "c7".repeat(20)), String::new);
    let o = order::Order { id: "o1".into(), case_id: format!("0x{}", "cd".repeat(32)), instance: at.clone(), buyer_key: buyer.clone(), buyer_payout: buyer.clone(), verdict: "RECEIPT_BOUND".into(), token: TOKEN.into(), need: "1000".into(), open_by: 2_000_000_000, candidate: 0, expiry: 2_000_000_000, state: State::Awaiting, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: "paste".into(), opened: 0, extra: Vec::new() };
    order::save(&data, "t", NOW, &me, &o, &[(order::part_terms(), v.terms.clone())]).expect("kept");
    eravon_store::writer::let_go(&data);
    let line_on = |urls: &[&str]| {
        let mut a = vec!["--log-index", s.url.as_str(), "--logic", old, "--token", TOKEN, "--amount", "0"];
        urls.iter().for_each(|u| a.extend(["--endpoint", u]));
        s.run("seller-fund-setup", &a)
    };
    let line = || line_on(&[&s.url]);
    let window = || {
        let mut w = app::house::wallet::Wallet::open(&open, &data, &me, true);
        w.vault_setup(&open, &data, &me, "", NOW, 1, TOKEN, "", old, &|| true);
        eravon_store::writer::let_go(&data);
        w.vault_set.expect("worked out").calls
    };
    s.board.lock().unwrap().held.push((at.clone(), 1000));
    let r = line();
    assert_eq!((r.code, r.get("reason")), (1, OWED.to_string()), "victim: a buyer whose paid order cannot open because the seller took the allowance back: {} {}", r.text, r.err);
    assert_eq!(window().expect_err("kept").name, OWED, "the window says the same");
    s.board.lock().unwrap().held.clear();
    let r = line_on(&[&s.url, DOWN]);
    assert_eq!((r.code, r.get("reason")), (1, OWED.to_string()), "victim: a buyer whose paid order cannot open, the allowance taken back on one node behind that says nothing was paid: {} {}", r.text, r.err);
    let other = node_on(&s.board);
    let r = line_on(&[&s.url, &other]);
    assert_ne!(r.get("reason"), OWED, "two nodes say nothing is paid there: {} {}", r.text, r.err);
    let r = line();
    assert_ne!(r.get("reason"), OWED, "nothing is paid there: {} {}", r.text, r.err);
    assert!(!matches!(window(), Err(e) if e.name == OWED));

    eravon_vault::store::change_identity(&data, &me, |t| (t.company, t.company_mode) = (format!("0x{}", "ca".repeat(20)), Some(true))).expect("company mode");
    let kept = window().expect_err("victim: a company seller who presses take back on the old contract and is handed a proposal that changes the allowance on the new one");
    assert_eq!(kept.name, "E_V_ARG");
}
