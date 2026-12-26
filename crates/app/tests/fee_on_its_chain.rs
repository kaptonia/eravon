mod common;

use common::Home;
use eravon_store::record::Kind;

#[test]
fn what_an_order_cost_in_network_fees_is_counted_on_its_own_chain() {
    let h = Home::new("fee-chain");
    // SAFETY: this test is the only one in its process; every read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(common::PIN).expect("the vault opens in this process");
    let order = "0x00000000000000000000000000000000000000c1";
    let s = eravon_vault::store::open_write(h.data_s(), "t", 1_758_412_900).expect("writable");
    for (n, chain, fee) in [(1u8, "1", "5"), (2, "8453", "7")] {
        let hash = format!("0x{}", format!("{n:02x}").repeat(32));
        let f: Vec<(String, String)> = [("chainId", chain), ("fee", fee), ("from", &h.address), ("hash", &hash), ("kind", "pay"), ("order", order), ("to", order)].iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
        s.put(&h.address, Kind::TxReceipt, &format!("tx-{n}"), &f, &[], 1_758_412_900).expect("a send kept");
    }
    drop(s);
    let cost = |chain| eravon_cli::deskops::receipts::order_fee(h.data_s(), std::slice::from_ref(&h.address), chain, order).expect("read");
    assert_eq!((cost(8453), cost(1)), (Some(("7".to_string(), 1)), Some(("5".to_string(), 1))), "victim: a buyer whose order is on another chain than the one the home shows first, and whose fees are never told");
}
