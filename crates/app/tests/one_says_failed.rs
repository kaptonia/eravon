mod common;

use common::book::Book;
use common::{AMOUNT, Node, Scene, TO, TOKEN, hung_up, node};
use eravon_literals::constants::{FLOW_COIN_NATIVE, FLOW_SWAP, NETWORK_MAINNET, NETWORK_OP};
use eravon_literals::ethbridge as eb;
use eravon_store::settings::{Flow, FlowStep};

const TX: &str = "0xb1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1";
const ARRIVE: &str = "0xb2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
const FAILED: &str = "{\"blockHash\":\"0x0000000000000000000000000000000000000000000000000000000000000009\",\"blockNumber\":\"0x9\",\"contractAddress\":null,\"effectiveGasPrice\":\"0x7\",\"gasUsed\":\"0x5208\",\"logs\":[],\"status\":\"0x0\"}";

fn says(n: &Node, chain: u64, receipt: Option<&str>, me: &str) {
    let tx = format!("{{\"blockNumber\":\"0x9\",\"from\":\"{me}\",\"input\":\"0x\",\"to\":\"{TO}\",\"value\":\"0x5\"}}");
    n.set(Scene { chain: Some(chain), receipt: receipt.map(Into::into), logs: Some("[]".into()), tx: receipt.map(|_| tx), call: Some(format!("{:064x}", 1_000_000)), ..Scene::default() });
}

fn failing(chain: u64, me: &str) -> Node {
    let n = node();
    says(&n, chain, Some(FAILED), me);
    n
}

fn swap(id: &str, me: &str) -> Flow {
    let step = FlowStep { step: eravon_wallet::flows::STEP_SWAP.into(), chain: 1, state: eb::SENT.into(), tx: TX.into() };
    Flow { id: id.into(), kind: FLOW_SWAP.into(), from: 1, to: 1, coin: FLOW_COIN_NATIVE.into(), amount: "5".into(), key: me.into(), steps: vec![step], keep: vec![("get".into(), TOKEN.into())], began: 1_797_333_000, ..Flow::default() }
}

fn deposit(id: &str, me: &str) -> Flow {
    let mut f: Flow = eb::deposit(id, 1, 10, me, "5", 1_797_333_000);
    eb::sent(&mut f, TX);
    f
}

fn arriving(id: &str, me: &str) -> Flow {
    let mut f = deposit(id, me);
    eb::step_mut(&mut f, eb::STEP_DEPOSIT).state = eb::LANDED.into();
    let a = eb::step_mut(&mut f, eb::STEP_ARRIVE);
    (a.chain, a.tx) = (10, ARRIVE.into());
    f
}

#[test]
fn a_move_or_a_payment_one_node_alone_says_was_reverted_is_not_taken_down_as_failed_and_one_two_nodes_say_it_of_is() {
    let b = Book::new("one-failed");
    let (one, two, op, op_two) = (failing(1, &b.me), failing(1, &b.me), failing(10, &b.me), failing(10, &b.me));
    let down = hung_up();
    let state = |f: &Flow, step: &str| eb::step(f, step).map(|s| s.state.clone()).unwrap_or_default();
    let unconfirmed = "E_V_UNCONFIRMED".to_string();
    let all = || {
        b.puts(swap("sw", &b.me));
        b.puts(deposit("dep", &b.me));
        b.puts(arriving("arr", &b.me));
    };

    b.nodes(&[(&NETWORK_MAINNET, &[one.url.as_str(), down.url.as_str()][..]), (&NETWORK_OP, &[op.url.as_str(), down.url.as_str()][..])]);
    all();
    let (row, text) = b.row("sw");
    assert_eq!(row, Some(("sent".into(), unconfirmed.clone())), "victim: one whose swap went through, told it failed by one node that is wrong, who swaps a second time: {text}");
    assert_eq!(b.kept("sw").map(|f| state(&f, "swap")), Some(eb::SENT.into()), "and nothing of it is taken down as failed");
    let (row, text) = b.row("dep");
    assert_eq!(row, Some(("sent".into(), unconfirmed.clone())), "victim: one whose move to another chain went through, its record gone on the word of one node, who moves it again: {text}");
    let (row, text) = b.row("arr");
    assert_eq!(row, Some(("arriving".into(), unconfirmed.clone())), "victim: one whose coins came in, told they never will: {text}");
    assert_eq!(b.kept("arr").map(|f| state(&f, eb::STEP_ARRIVE)), Some(String::new()));
    let again = b.run("buyer-wallet-swap", &["--chain", "1", "--to-token", TOKEN, "--amount", "5"]);
    assert_eq!((again.code, again.get("downToken")), (1, "E_SWAP_IN_FLIGHT".into()), "a second swap waits for the first: {} {}", again.text, again.err);
    let find = |chain: &str| b.run("buyer-wallet-flows", &["--tx", ARRIVE, "--from-chain", chain]);
    let found = find("1");
    assert_eq!(found.get("downToken"), unconfirmed, "one node's word does not settle that a move never went out: {} {}", found.text, found.err);

    for (tag, main, far) in [("two nodes say it", vec![one.url.as_str(), two.url.as_str()], vec![op.url.as_str(), op_two.url.as_str()]), ("the only node of the table says it", vec![one.url.as_str()], vec![op.url.as_str()])] {
        b.nodes(&[(&NETWORK_MAINNET, &main), (&NETWORK_OP, &far)]);
        all();
        let (row, text) = b.row("sw");
        assert_eq!(row.map(|r| r.0), Some("failed".into()), "{tag}: {text}");
        assert_eq!(b.kept("sw").map(|f| state(&f, "swap")), Some(eb::FAILED.into()), "{tag}");
        assert_eq!(b.kept("dep"), None, "{tag}: a deposit that never went out leaves no record");
        assert_eq!(b.kept("arr").map(|f| state(&f, eb::STEP_ARRIVE)), Some(eb::FAILED.into()), "{tag}");
        assert_eq!(find("1").get("downToken"), "E_FLOW_FIND_KIND", "{tag}");
    }

    for id in ["sw", "arr"] {
        eravon_wallet::flows::done(b.h.data_s(), &b.me, id).expect("off the record");
    }
    eravon_store::writer::let_go(b.h.data_s());
    for (tag, second, settles) in [("one alone", down.url.as_str(), false), ("two", two.url.as_str(), true)] {
        says(&one, 1, None, &b.me);
        b.nodes(&[(&NETWORK_MAINNET, &[one.url.as_str()][..])]);
        let sent = one.broadcasts();
        let r = b.run("buyer-wallet-send", &["--chain", "1", "--to", TO, "--token", TOKEN, "--amount", AMOUNT, "--send", "true", "--wait", "0"]);
        assert_eq!(one.broadcasts(), sent + 1, "{tag}: sent, its receipt not waited for: {} {}", r.text, r.err);
        let hash = one.hash(sent);
        let status = || {
            let r = b.run("buyer-wallet-tx", &["--tx", &hash]);
            assert_eq!(r.code, 0, "{tag}: {} {}", r.text, r.err);
            let row = r.out.member("txs").and_then(|t| t.as_arr()).and_then(|t| t.first()).cloned().expect("the payment");
            (row.member("status").and_then(|s| s.as_str()).unwrap_or_default().to_string(), r.text)
        };
        says(&one, 1, Some(FAILED), &b.me);
        b.nodes(&[(&NETWORK_MAINNET, &[one.url.as_str(), second][..])]);
        for time in ["first", "second"] {
            let (said, text) = status();
            assert_eq!(said, if settles { "0" } else { "" }, "{tag}, {time} look; victim: one whose payment went through, listed as failed for good on the word of one node, who pays again: {text}");
        }
        if !settles {
            says(&one, 1, Some(&FAILED.replace("\"status\":\"0x0\"", "\"status\":\"0x1\"")), &b.me);
            assert_eq!(status().0, "1", "read again on the next look, and it went through");
        }
    }
}
