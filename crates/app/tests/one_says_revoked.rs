mod common;

use common::book::Book;
use common::{Node, Scene, TOKEN, node};
use eravon_literals::constants::{FLOW_COIN_NATIVE, FLOW_SWAP, NETWORK_MAINNET, Protocol, protocol};
use eravon_store::settings::{Flow, FlowStep};
use eravon_wallet::flows as fl;

const DOWN: &str = "http://127.0.0.1:9";

fn allowing_none() -> Node {
    let n = node();
    n.set(Scene { chain: Some(1), logs: Some("[]".into()), call: Some("0".repeat(64)), ..Scene::default() });
    n
}

fn approved(me: &str) -> Flow {
    let step = |s: &str, state: &str, tx: &str| FlowStep { step: s.into(), chain: 1, state: state.into(), tx: tx.into() };
    let steps = vec![step(fl::STEP_APPROVE, fl::LANDED, &format!("0x{}", "b1".repeat(32))), step(fl::STEP_SWAP, "", "")];
    let router = protocol(1, Protocol::UniRouter).expect("the chain's router");
    let keep = vec![(fl::KEEP_GET.to_string(), FLOW_COIN_NATIVE.to_string()), (fl::KEEP_SPENDER.to_string(), router.to_string())];
    Flow { id: "sw".into(), kind: FLOW_SWAP.into(), from: 1, to: 1, coin: TOKEN.into(), amount: "5".into(), key: me.into(), steps, keep, began: 1_797_333_000, ..Flow::default() }
}

#[test]
fn taking_back_an_approval_one_node_alone_says_is_gone_is_not_done_and_one_two_nodes_say_it_of_ends_its_record() {
    let b = Book::new("one-revoked");
    let (one, two) = (allowing_none(), allowing_none());
    let revoke = || b.run("buyer-wallet-allowance-revoke", &["--chain", "1", "--address", &b.me, "--token", TOKEN, "--send", "true"]);
    b.nodes(&[(&NETWORK_MAINNET, &[one.url.as_str(), DOWN][..])]);
    b.puts(approved(&b.me));
    let r = revoke();
    assert_eq!((r.code, r.get("downToken")), (4, "E_CHAIN_UNREAD".to_string()), "victim: one who takes back an approval, is told it is already gone, and leaves it standing, one node behind saying so: {} {}", r.text, r.err);
    assert!(r.text.contains("没有两处同答") && r.text.contains(":9"), "the node that did not answer is named: {}", r.text);
    assert!(b.kept("sw").is_some(), "the record that names the approval stays");
    for (tag, urls) in [("two nodes say it", vec![one.url.as_str(), two.url.as_str()]), ("the only node of the table says it", vec![one.url.as_str()])] {
        b.nodes(&[(&NETWORK_MAINNET, &urls)]);
        b.puts(approved(&b.me));
        let r = revoke();
        assert!(r.code == 0 && r.text.contains("\"cleared\":") && r.text.contains("\"sent\":false"), "{tag}: {} {}", r.text, r.err);
        assert!(b.kept("sw").is_none(), "{tag}: nothing is left to take back");
    }
    assert_eq!((one.broadcasts(), two.broadcasts()), (0, 0), "nothing was broadcast");
}
