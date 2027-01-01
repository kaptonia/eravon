mod common;

use common::pack::{SEPOLIA, import};
use common::{Home, PIN, node};
use eravon_literals::constants as k7;
use eravon_orders::table;

#[test]
fn a_home_is_known_to_hold_an_order_on_the_test_contract_once_its_orders_are_read_and_only_then() {
    let n = node();
    let h = Home::new("trial-known");
    // SAFETY: this file has one test, so no other thread reads the environment while it is set.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let read = || {
        let rows = table::table_unread(h.data_s(), &h.address, eravon_scan::scan::Side::Buyer, SEPOLIA.parse().expect("a chain"), ("E_CHAIN_TRANSPORT".into(), "offline".into())).expect("the orders kept here").rows.len();
        (rows, table::holds_trial(h.data_s()))
    };
    import(&h, &n, "now", k7::STANDARD_TABLE.logic);
    assert_eq!(read(), (1, false), "victim: one with no such order, facing a switch that does nothing");
    import(&h, &n, "past", k7::TRIAL_SEPOLIA.logic);
    assert!(!table::holds_trial(h.data_s()), "not read yet");
    assert_eq!(read(), (1, true), "victim: a buyer whose order on the test contract is hidden, with no switch to bring it back");
}
