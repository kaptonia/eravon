mod common;

use common::book::Book;
use common::{Node, Scene, hung_up, node};
use eravon_literals::constants::{FLOW_COIN_NATIVE, FLOW_GASLESS, NETWORK_MAINNET};
use eravon_store::settings::{Flow, FlowStep};
use eravon_wallet::gasless as gl;

const LAPSED: u64 = 1_797_333_000;

fn quiet() -> Node {
    let n = node();
    n.set(Scene { chain: Some(1), logs: Some("[]".into()), time: Some(LAPSED + 60), ..Scene::default() });
    n
}

fn order(me: &str) -> Flow {
    let step = FlowStep { step: gl::STEP_ORDER.into(), chain: 1, state: eravon_wallet::flows::SIGNING.into(), tx: String::new() };
    let keep = [(gl::KEEP_BLOCK, "1".to_string()), ("get", FLOW_COIN_NATIVE.to_string()), (gl::KEEP_UID, format!("0x{}", "ab".repeat(56))), (gl::KEEP_VALID_TO, LAPSED.to_string())];
    let keep = keep.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    Flow { id: "gl".into(), kind: FLOW_GASLESS.into(), from: 1, to: 1, coin: common::TOKEN.into(), amount: "5".into(), key: me.into(), steps: vec![step], keep, next_at: Some(LAPSED), began: LAPSED - 600, ..Flow::default() }
}

#[test]
fn an_order_one_node_alone_shows_no_trade_of_is_not_ended_as_expired_and_one_two_nodes_show_none_of_is() {
    let b = Book::new("one-untraded");
    let (one, two, down) = (quiet(), quiet(), hung_up());
    let ended = || b.kept("gl").and_then(|f| f.kept(gl::KEEP_ENDED).map(str::to_string));
    b.nodes(&[(&NETWORK_MAINNET, &[one.url.as_str(), down.url.as_str()][..])]);
    b.puts(order(&b.me));
    for time in ["first", "second"] {
        let (row, text) = b.row("gl");
        assert_eq!(row, Some(("unsubmitted".into(), "E_CHAIN_UNREAD".into())), "{time}; victim: one whose order was filled, told it ran out by one node that is behind, who swaps again: {text}");
        assert!(text.contains("没有两处同答") && text.contains(down.url.trim_start_matches("http://")), "the node that did not answer is named: {text}");
        assert_eq!(ended(), None, "{time}: the order stays on record as it was");
    }
    let again = b.run("buyer-wallet-swap", &["--chain", "1", "--to-token", common::TOKEN, "--amount", "5"]);
    assert_eq!((again.code, again.get("downToken")), (1, "E_SWAP_IN_FLIGHT".into()), "a second swap waits: {} {}", again.text, again.err);

    for (tag, urls) in [("two nodes show none", vec![one.url.as_str(), two.url.as_str()]), ("the only node of the table shows none", vec![one.url.as_str()])] {
        b.nodes(&[(&NETWORK_MAINNET, &urls)]);
        b.puts(order(&b.me));
        let (row, text) = b.row("gl");
        assert!(row.is_none_or(|(state, _)| state == "expired"), "{tag}: {text}");
        assert!(b.kept("gl").is_none_or(|f| f.kept(gl::KEEP_ENDED) == Some("expired")), "{tag}: it is over, and another order may be placed");
    }
}
