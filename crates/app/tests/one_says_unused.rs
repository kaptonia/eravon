mod common;

use common::book::Book;
use common::{Node, Scene, node};
use eravon_literals::constants::NETWORK_MAINNET;

const DOWN: &str = "http://127.0.0.1:9";

fn blank(said: Vec<(String, common::Reply)>, latest: u64) -> Node {
    let n = node();
    n.set(Scene { chain: Some(1), logs: Some("[]".into()), call: Some("0".repeat(64)), latest, pending: Some(latest), said, ..Scene::default() });
    n
}

fn office(b: &Book) -> String {
    eravon_vault::accounts::active(b.h.data_s(), eravon_store::vault::Seat::Buyer).expect("read").expect("a key in office")
}

#[test]
fn a_key_one_node_alone_says_was_never_used_is_not_changed_on_this_machine_alone_and_one_two_nodes_say_it_of_is() {
    let entered = eravon::hexfmt::encode(&eravon_standard::sol::SUCCESSION_ENTERED.selector());
    let (one, two) = (blank(Vec::new(), 0), blank(Vec::new(), 0));
    let mut b = Book::new("one-unused");
    let on = |b: &Book, urls: &[&str]| {
        b.nodes(&[(&NETWORK_MAINNET, urls)]);
        b.run("buyer-vault-rotate", &["--continue", "true", "--once-more", "true", "--send", "true", "--wait", "1"])
    };
    let go = |urls: &[&str]| on(&b, urls);
    let before = office(&b);
    let r = go(&[&one.url, DOWN]);
    assert_eq!((r.code, r.get("downToken")), (1, "E_V_ROTATE_UNSURE".to_string()), "victim: one who brings a key used elsewhere to this machine and changes it here alone, one node behind saying it was never used, its orders still the former key's on chain: {} {}", r.text, r.err);
    assert!(r.get("detail").contains("没有两处同答") && r.get("detail").contains(":9") && r.get("detail").contains("发送序号"), "what was not agreed, and the node that did not answer: {}", r.text);
    assert_eq!(office(&b), before, "no key is made");

    for (what, other) in [
        ("换钥簿", blank(vec![(entered[2..].to_string(), common::error(200, "{\"code\":-32603,\"message\":\"internal error\"}"))], 0)),
        ("订单", {
            let n = blank(Vec::new(), 0);
            n.set(Scene { chain: Some(1), logs: Some("[]".into()), call: Some("0".repeat(64)), fail: vec!["eth_getLogs"], ..Scene::default() });
            n
        }),
    ] {
        let r = go(&[&one.url, &other.url]);
        assert_eq!((r.code, r.get("downToken")), (1, "E_V_ROTATE_UNSURE".to_string()), "{what}: {} {}", r.text, r.err);
        assert!(r.get("detail").contains(what) && r.get("detail").contains("没有两处同答"), "{what}: {}", r.text);
        assert_eq!(office(&b), before, "{what}: no key is made");
    }
    let used = blank(Vec::new(), 3);
    let r = go(&[&used.url, DOWN]);
    assert_ne!(r.get("downToken"), "E_V_ROTATE_UNSURE", "one node that shows it was used is enough: {} {}", r.text, r.err);
    assert_eq!(one.broadcasts() + two.broadcasts(), 0);

    for (tag, urls) in [("two nodes say it", vec![one.url.as_str(), two.url.as_str()]), ("the only node of the table says it", vec![one.url.as_str()])] {
        b.me = office(&b).to_ascii_lowercase();
        let before = office(&b);
        let r = on(&b, &urls);
        assert_eq!(r.code, 0, "{tag}: {} {}", r.text, r.err);
        assert_ne!(office(&b), before, "{tag}: the key is changed here");
        assert_eq!(one.broadcasts() + two.broadcasts(), 0, "{tag}: and nothing is sent");
    }
}
