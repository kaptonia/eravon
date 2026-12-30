mod common;

use common::book::Book;
use common::{Node, Scene, TO, node};
use eravon_literals::constants::{NETWORK_MAINNET, NETWORK_OP};

const ARRIVE: &str = "0xb2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
const FAILED: &str = "{\"blockHash\":\"0x0000000000000000000000000000000000000000000000000000000000000009\",\"blockNumber\":\"0x9\",\"contractAddress\":null,\"effectiveGasPrice\":\"0x7\",\"gasUsed\":\"0x5208\",\"logs\":[],\"status\":\"0x0\"}";

fn failing(chain: u64, me: &str) -> Node {
    let n = node();
    let tx = format!("{{\"blockNumber\":\"0x9\",\"from\":\"{me}\",\"input\":\"0x\",\"to\":\"{TO}\",\"value\":\"0x5\"}}");
    n.set(Scene { chain: Some(chain), receipt: Some(FAILED.into()), logs: Some("[]".into()), tx: Some(tx), call: Some(format!("{:064x}", 1_000_000)), ..Scene::default() });
    n
}

fn slow_to_refuse() -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", l.local_addr().expect("its address"));
    std::thread::spawn(move || {
        for s in l.incoming() {
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(2100));
                drop(s);
            });
        }
    });
    url
}

#[test]
fn a_move_asked_after_by_its_transaction_is_answered_while_a_node_is_slow_to_refuse() {
    let b = Book::new("one-slow");
    let (one, op, slow) = (failing(1, &b.me), failing(10, &b.me), slow_to_refuse());
    b.nodes(&[(&NETWORK_MAINNET, &[one.url.as_str(), slow.as_str()][..]), (&NETWORK_OP, &[op.url.as_str(), slow.as_str()][..])]);
    let found = b.run("buyer-wallet-flows", &["--tx", ARRIVE, "--from-chain", "1"]);
    assert_eq!(found.get("downToken"), "E_V_UNCONFIRMED", "victim: one who asks after a move by its transaction and is told the outcome is lost, because the reading made as the command opened had not come back: {} {}", found.text, found.err);
}
