mod common;

use common::{Home, PIN};

const NOW: &str = "1796079300";
const SELLER: &str = "0x1967d6cea47d32a74894aec89dfe9c483bf1a4bd";
const FORMER: &str = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";
const PRODUCT: &str = "p1796079246";

fn group_of(list: &common::Ran) -> (String, u64) {
    match list.out.member("products") {
        Some(eravon::json::Value::Arr(a)) => a
            .iter()
            .find(|r| r.member("id").and_then(|x| x.as_str()) == Some(PRODUCT))
            .map(|r| (r.member("group").and_then(|x| x.as_str()).unwrap_or_default().to_string(), r.member("chainId").and_then(|x| x.as_int()).unwrap_or(0)))
            .expect("the old product is listed"),
        _ => panic!("the list answers its products: {}", list.text),
    }
}

#[test]
fn a_shop_the_earlier_release_kept_after_an_order_and_a_rotation_reads_whole_and_keeps_its_chain_once_a_second_lands() {
    let mut h = Home::bare("old-shop");
    h.lay_released("tests/fixtures/earlier-shop");
    h.address = SELLER.into();
    let list = |h: &Home| h.run(&["seller-product-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    let first = list(&h);
    assert_eq!(first.code, 0, "{} {}", first.text, first.err);
    assert_eq!(group_of(&first), (PRODUCT.to_string(), 1), "victim: a seller upgraded from 0.1.0; the old listing is a group of one on the home's chain: {}", first.text);
    let chains = h.run(&["seller-chain-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    let ids: Vec<u64> = match chains.out.member("chains") {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|c| c.member("chainId").and_then(|x| x.as_int())).collect(),
        _ => Vec::new(),
    };
    assert_eq!(ids, vec![1], "the old home's chain set is its one chain: {}", chains.text);

    // SAFETY: this test is the only one in its process; the in-process reads and writes below take the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let orders = eravon_watch::order::all(h.data_s(), SELLER).expect("the old order records read");
    assert_eq!(orders.len(), 1, "the one order the old binary took in: {orders:?}");
    let o = &orders[0];
    assert_eq!((o.chain(), eravon_watch::poll::known_chain(h.data_s(), SELLER, o)), (None, Some(1)), "an old record names no chain of its own; its listing's chain is its chain");
    let id = eravon_vault::store::read_identity(h.data_s(), SELLER).expect("the old identity settings read");
    assert!(id.rotation.is_empty() && id.former_on.is_empty(), "a rotation the old binary made left no record of chains: {id:?}");
    assert!(eravon_vault::store::keys_of(h.data_s(), SELLER).expect("keys").iter().any(|k| k.eq_ignore_ascii_case(FORMER)), "the key before the rotation is still this seller's former key");
    for c in [1, 10] {
        let l = eravon_vault::chains::rotating_on(h.data_s(), SELLER, c);
        assert!(!l, "an old rotation, done, keeps no chain from being removed");
    }

    eravon_cli::deskops::chain::stamp_first(h.data_s(), "t", 1_796_079_400, SELLER).expect("the add-chain step stamps what has no chain");
    eravon_store::writer::let_go(h.data_s());
    eravon_vault::store::change_home(h.data_s(), SELLER, |s| {
        let c = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".into()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA) };
        eravon_vault::chains::put(s, c, eravon_vault::chains::Measured::default());
    })
    .expect("a second chain");
    eravon_store::writer::let_go(h.data_s());
    let after = eravon_watch::order::all(h.data_s(), SELLER).expect("the order records read");
    assert_eq!(after.iter().map(|o| (o.id.clone(), o.chain(), eravon_watch::poll::order_chain(h.data_s(), SELLER, o))).collect::<Vec<_>>(), vec![(o.id.clone(), None, 1)], "victim: an upgraded seller who adds a chain; the old order stays on its listing's chain, not the home's first by chance");
    assert_eq!(group_of(&list(&h)), (PRODUCT.to_string(), 1), "the old listing stays a group of one on its first chain");
    let expire = |h: &Home, more: &[&str]| {
        let mut a = vec!["seller-expire", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", o.id.as_str()];
        a.extend_from_slice(more);
        h.run(&a, |_| {})
    };
    let other = expire(&h, &["--chain", "11155111"]);
    assert!(other.text.contains("E_CHAIN_PICK") && other.text.contains("链 1"), "victim: one who names the wrong chain for an order; refused with the order's chain, nothing sent: {}", other.text);
    let own = expire(&h, &[]);
    assert!(!own.text.contains("E_CHAIN_PICK"), "an order's own chain is taken without --chain in a home of two chains: {}", own.text);
}
