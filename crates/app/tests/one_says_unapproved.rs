mod common;

use common::book::Book;
use common::{Node, Scene, TOKEN, node};
use eravon_literals::constants::{FLOW_COIN_NATIVE, FLOW_SWAP, NETWORK_MAINNET};
use eravon_store::settings::{Flow, FlowStep};
use eravon_wallet::flows as fl;

const DOWN: &str = "http://127.0.0.1:9";

fn allowing(left: u64) -> Node {
    let n = node();
    n.set(Scene { chain: Some(1), logs: Some("[]".into()), call: Some(format!("{left:064x}")), ..Scene::default() });
    n
}

fn approved(me: &str) -> Flow {
    let step = |s: &str, state: &str, tx: &str| FlowStep { step: s.into(), chain: 1, state: state.into(), tx: tx.into() };
    let steps = vec![step(fl::STEP_APPROVE, fl::LANDED, &format!("0x{}", "b1".repeat(32))), step(fl::STEP_SWAP, "", "")];
    let keep = vec![(fl::KEEP_GET.to_string(), FLOW_COIN_NATIVE.to_string()), (fl::KEEP_SPENDER.to_string(), "0x00000000000000000000000000000000000000e1".to_string())];
    Flow { id: "sw".into(), kind: FLOW_SWAP.into(), from: 1, to: 1, coin: TOKEN.into(), amount: "5".into(), key: me.into(), steps, keep, began: 1_797_333_000, ..Flow::default() }
}

#[test]
fn an_approval_one_node_alone_says_is_gone_keeps_its_record_and_one_two_nodes_say_it_of_does_not() {
    let b = Book::new("one-unapproved");
    let (one, two) = (allowing(0), allowing(0));
    b.nodes(&[(&NETWORK_MAINNET, &[one.url.as_str(), DOWN][..])]);
    b.puts(approved(&b.me));
    for time in ["first", "second"] {
        let (row, text) = b.row("sw");
        assert_eq!(row, Some(("approved".into(), "E_CHAIN_UNREAD".into())), "{time}; victim: one who left an approval standing and no longer sees it, one node behind saying it is gone: {text}");
        assert!(text.contains("没有两处同答") && text.contains(":9"), "the node that did not answer is named: {text}");
        assert!(b.kept("sw").is_some(), "{time}");
    }
    let still = allowing(5);
    b.nodes(&[(&NETWORK_MAINNET, &[still.url.as_str(), DOWN][..])]);
    let (row, text) = b.row("sw");
    assert_eq!(row, Some(("approved".into(), String::new())), "one node that shows it is enough: {text}");
    assert!(text.contains("\"resume\":true"), "and it can be gone on with: {text}");
    for (tag, urls) in [("two nodes say it", vec![one.url.as_str(), two.url.as_str()]), ("the only node of the table says it", vec![one.url.as_str()])] {
        b.nodes(&[(&NETWORK_MAINNET, &urls)]);
        b.puts(approved(&b.me));
        let (row, text) = b.row("sw");
        assert_eq!((row, b.kept("sw")), (None, None), "{tag}: nothing is left to go on with: {text}");
    }
}
