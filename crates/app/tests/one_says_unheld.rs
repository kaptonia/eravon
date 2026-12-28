mod common;

use common::{Home, Node, PIN, Ran, Scene, node, recorded};

const DOWN: &str = "http://127.0.0.1:9";

fn on(h: &Home, verb: &str, tx: &str, urls: &[&str]) -> Ran {
    let mut a = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", "31337", "--tx", tx, "--passcode", PIN];
    for u in urls {
        a.extend(["--endpoint", u]);
    }
    h.run(&a, |_| {})
}

fn sent(h: &Home, n: &Node) -> String {
    let r = h.send(n);
    assert_eq!((r.code, n.broadcasts()), (0, 1), "sent, its receipt not waited for: {} {}", r.text, r.err);
    n.hash(0)
}

#[test]
fn a_send_a_node_still_holds_or_only_one_node_has_not_heard_of_is_not_given_up() {
    let h = Home::new("one-unheld");
    let (empty, other) = (node(), node());
    let tx = sent(&h, &empty);
    let left = || recorded(&h.record()).len();
    for (tag, scene, name) in [
        ("held in one node's pool", Scene { holds: true, ..Scene::default() }, "E_WATCH_NOT_VOID"),
        ("the other node does not answer for it", Scene { fail: vec!["eth_getTransactionByHash"], ..Scene::default() }, "E_CHAIN_UNREAD"),
    ] {
        other.set(scene);
        let two = [empty.url.as_str(), other.url.as_str()];
        let up = on(&h, "buyer-direct-give-up", &tx, &two);
        assert_eq!((up.get("downToken").as_str(), left()), (name, 1), "{tag}; victim: a payer who gives up a payment that can still go through, and pays again: {} {}", up.text, up.err);
        let r = on(&h, "buyer-direct-check", &tx, &two);
        assert_ne!(r.get("state"), "lost", "{tag}; victim: a payer told the payment never went out: {} {}", r.text, r.err);
        assert_eq!(left(), 1, "{tag}");
    }
    let r = on(&h, "buyer-direct-check", &tx, &[&empty.url, &other.url]);
    assert_eq!((r.code, r.get("downToken")), (4, "E_CHAIN_UNREAD".to_string()), "{} {}", r.text, r.err);
    assert!(r.get("detail").contains("没有两处同答") && r.get("detail").contains(&other.url), "the node that did not answer is named: {}", r.text);
    let up = on(&h, "buyer-direct-give-up", &tx, &[&empty.url, DOWN]);
    assert_eq!((up.get("downToken"), left()), ("E_WATCH_NOT_VOID".to_string(), 1), "{} {}", up.text, up.err);

    other.set(Scene::default());
    let r = on(&h, "buyer-direct-check", &tx, &[&empty.url, &other.url]);
    assert_eq!((r.code, r.get("state")), (0, "lost".to_string()), "two nodes that both say it is nowhere: {} {}", r.text, r.err);
    let up = on(&h, "buyer-direct-give-up", &tx, &[&empty.url, &other.url]);
    assert_eq!((up.code, left()), (0, 0), "given up: {} {}", up.text, up.err);

    let h = Home::new("one-unheld-alone");
    let only = node();
    let tx = sent(&h, &only);
    let r = on(&h, "buyer-direct-check", &tx, &[&only.url]);
    assert_eq!((r.code, r.get("state")), (0, "lost".to_string()), "the only node of the table: {} {}", r.text, r.err);
    let up = on(&h, "buyer-direct-give-up", &tx, &[&only.url]);
    assert_eq!((up.code, recorded(&h.record()).len()), (0, 0), "{} {}", up.text, up.err);
}
