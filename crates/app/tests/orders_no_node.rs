mod common;

use common::{Home, PIN};

const SELLER: &str = "0x1967d6cea47d32a74894aec89dfe9c483bf1a4bd";

#[test]
fn a_chain_with_no_node_left_lists_its_orders_from_this_machine_said_as_not_read() {
    let mut h = Home::bare("no-node");
    h.lay_released("tests/fixtures/earlier-shop");
    h.address = SELLER.into();
    // SAFETY: this test is the only one in its process; the in-process reads and writes below take the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let data = h.data_s();
    let why = (eravon_watch::E_NO_ENDPOINT.to_string(), "未配置节点".to_string());
    let t = eravon_orders::table::table_unread(data, SELLER, eravon_scan::scan::Side::Seller, 1, why.clone()).expect("the records read");
    assert_eq!(t.unscanned.as_ref().map(|w| w.0.as_str()), Some(eravon_watch::E_NO_ENDPOINT), "the chain is said not read");
    assert_eq!(t.rows.len(), 1, "victim: a seller who emptied a chain's node table still sees that chain's order: {:?}", t.rows.iter().map(|r| &r.record).collect::<Vec<_>>());
    let r = &t.rows[0];
    assert_eq!((r.chain_id, r.record.is_empty(), r.status.as_ref().err().map(|w| w.0.as_str())), (1, false, Some(eravon_watch::E_NO_ENDPOINT)), "the row from this machine's record, its state cell not read");
    assert!(eravon_orders::table::table_unread(data, SELLER, eravon_scan::scan::Side::Seller, 10, why).expect("reads").rows.is_empty(), "a chain with no record of this seller: no row");

    eravon_vault::store::change_home(data, SELLER, |s| {
        eravon_vault::chains::set_nodes(s, 1, Vec::new());
    })
    .expect("the node table emptied");
    let os = app::house::orders::Orders::table_only(data, SELLER);
    match os.table {
        Some(Ok(rows)) => assert_eq!(rows.len(), 1, "the orders page lists it"),
        other => panic!("the orders page lists the chain's order from this machine: {other:?}"),
    }
    assert!(os.unscanned.as_ref().is_some_and(|s| s.name == eravon_watch::E_NO_ENDPOINT), "and names the chain not read: {:?}", os.unscanned);
}
