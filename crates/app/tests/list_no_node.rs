mod common;

use common::{Home, PIN};

const SELLER: &str = "0x1967d6cea47d32a74894aec89dfe9c483bf1a4bd";
const NOW: &str = "1758412800";

fn part<'a>(v: &'a eravon::json::Value, chain: u64) -> Option<&'a eravon::json::Value> {
    v.member("chains")?.as_arr()?.iter().find(|p| p.member("chainId").and_then(|c| c.as_int()) == Some(chain)).and_then(|p| p.member("answer"))
}

#[test]
fn the_seller_order_list_on_a_chain_with_no_node_lists_this_machines_orders_and_names_the_chain_unread() {
    let mut h = Home::bare("list-no-node");
    h.lay_released("tests/fixtures/earlier-shop");
    h.address = SELLER.into();
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), SELLER, |home| {
        eravon_vault::chains::set_nodes(home, 1, Vec::new());
        let c = eravon_seal::ground::Chain::new(10, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0);
        eravon_vault::chains::put(home, c, eravon_vault::chains::Measured::default());
    })
    .expect("chain 1 left with no node and a second chain added");
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    let list = |more: &[&str]| {
        let mut args = vec!["seller-order-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--address", SELLER];
        args.extend_from_slice(more);
        h.run(&args, |_| {})
    };

    let one = list(&["--chain", "1"]);
    assert_eq!(one.code, 0, "victim: a seller who emptied a chain's node table still gets that chain's orders from the command line, as the window lists them: {} {}", one.text, one.err);
    let rows = one.out.member("rows").and_then(|r| r.as_arr()).map(|r| r.len());
    assert_eq!(rows, Some(1), "{}", one.text);
    assert_eq!(one.out.member("unscanned").and_then(|u| u.member("name")).and_then(|n| n.as_str()), Some(eravon_watch::E_NO_ENDPOINT), "the chain is named not read, under the window's name: {}", one.text);
    assert_eq!(one.out.member("endpointCount").and_then(|n| n.as_int()), Some(0), "{}", one.text);

    let all = list(&[]);
    assert_eq!(all.code, 0, "two chains with no node: each part lists, none counts as unread: {} {}", all.text, all.err);
    assert_ne!(all.get("token"), "E_UNCHECKED", "{}", all.text);
    let first = part(&all.out, 1).expect("a part for chain 1");
    assert_eq!(first.member("rows").and_then(|r| r.as_arr()).map(|r| r.len()), Some(1), "{}", all.text);
    let other = part(&all.out, 10).expect("a part for chain 10");
    assert_eq!(other.member("rows").and_then(|r| r.as_arr()).map(|r| r.len()), Some(0), "no record of this seller on chain 10: {}", all.text);
    assert_eq!(other.member("ok").map(|b| *b == eravon::json::Value::Bool(true)), Some(true), "{}", all.text);
}
