mod common;

use common::{error, node, recorded, Home, Node, Ran, Scene};

const DOWN: &str = "http://127.0.0.1:9";
const REVERTED: &str = "{\"code\":3,\"message\":\"execution reverted\"}";

fn sent_to(h: &Home, urls: &[&str]) -> Ran {
    let mut a = vec!["buyer-wallet-send", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", "31337", "--to", common::TO, "--token", common::TOKEN, "--amount", common::AMOUNT, "--send", "true", "--wait", "20", "--passcode", common::PIN];
    for u in urls {
        a.extend(["--endpoint", u]);
    }
    h.run(&a, |_| {})
}

fn receipt(status: u8) -> Option<String> {
    Some(format!("{{\"blockNumber\":\"0x9\",\"gasUsed\":\"0x5208\",\"status\":\"0x{status}\",\"contractAddress\":null,\"logs\":[]}}"))
}

fn giving(status: u8) -> Node {
    let n = node();
    n.set(Scene { receipt: receipt(status), ..Scene::default() });
    n
}

#[test]
fn a_send_one_node_alone_says_was_reverted_is_said_unconfirmed_and_kept_and_two_nodes_settle_it() {
    let h = Home::new("one-reverted");
    let n = giving(0);
    let r = sent_to(&h, &[&n.url, DOWN]);
    assert_eq!((r.code, r.get("reason"), n.broadcasts()), (3, "E_V_UNCONFIRMED".to_string(), 1), "victim: a payer told the payment failed by one node that is wrong, who pays again: {} {}", r.text, r.err);
    assert!(r.get("detail").contains(&n.url) && r.get("detail").contains(":9") && r.get("detail").contains("回滚"), "which node says it and which did not answer: {}", r.text);
    assert_eq!(recorded(&h.record()).len(), 1, "what was sent stays on record, to be looked for again");
    let hash = n.hash(0);
    let check = |urls: &[&str]| {
        let mut a = vec!["buyer-direct-check", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", "31337", "--tx", &hash, "--passcode", common::PIN];
        for u in urls {
            a.extend(["--endpoint", u]);
        }
        h.run(&a, |_| {})
    };
    for again in ["second", "third"] {
        let r = sent_to(&h, &[&n.url, DOWN]);
        assert_eq!((r.code, r.get("reason"), n.broadcasts(), recorded(&h.record()).len()), (3, "E_V_UNCONFIRMED".to_string(), 1, 1), "{again}; victim: a payer whose same command, run again while one node is wrong and the other down, closes the record and pays again: {} {}", r.text, r.err);
        assert!(r.get("detail").contains(&n.url) && r.get("detail").contains(":9") && r.get("detail").contains("回滚"), "{again}: {}", r.text);
    }
    let r = check(&[&n.url, DOWN]);
    assert_eq!((r.code, r.get("downToken"), recorded(&h.record()).len()), (3, "E_V_UNCONFIRMED".to_string(), 1), "victim: one who checks what is on its way, is told it failed by one node that is wrong, and sends again: {} {}", r.text, r.err);
    let other = giving(0);
    let r = sent_to(&h, &[&n.url, &other.url]);
    assert_eq!((r.code, r.get("reason"), n.broadcasts(), recorded(&h.record()).len()), (1, "E_V_REVERTED".to_string(), 1, 0), "two nodes that say it settle the record: {} {}", r.text, r.err);

    for (tag, urls, code, name) in [("two", 2, 1, "E_V_REVERTED"), ("alone", 1, 1, "E_V_REVERTED")] {
        let h = Home::new(&format!("one-reverted-{tag}"));
        let (a, b) = (giving(0), giving(0));
        let r = sent_to(&h, &[a.url.as_str(), b.url.as_str()][..urls]);
        assert_eq!((r.code, r.get("reason").as_str(), a.broadcasts()), (code, name, 1), "{tag}: {} {}", r.text, r.err);
    }
    let h = Home::new("one-reverted-then-alone");
    let n = giving(0);
    assert_eq!(h.send(&n).code, 0, "sent, its receipt not waited for");
    let r = sent_to(&h, &[&n.url]);
    assert_eq!((r.code, r.get("reason"), n.broadcasts(), recorded(&h.record()).len()), (1, "E_V_REVERTED".to_string(), 1, 0), "the only node of the table settles it: {} {}", r.text, r.err);
    let h = Home::new("one-mined");
    let n = giving(1);
    let r = sent_to(&h, &[&n.url, DOWN]);
    assert_eq!((r.code, n.broadcasts()), (0, 1), "a receipt that went through is taken from one node: {} {}", r.text, r.err);
}

#[test]
fn a_send_one_node_alone_refuses_ahead_is_not_said_to_be_refused_by_the_chain() {
    let refuses = || {
        let n = node();
        n.set(Scene { estimate: error(200, REVERTED), ..Scene::default() });
        n
    };
    let h = Home::new("one-refuses");
    let a = refuses();
    let r = sent_to(&h, &[&a.url, DOWN]);
    assert_eq!((r.code, r.get("downToken"), a.broadcasts()), (4, "E_CHAIN_TRANSPORT".to_string(), 0), "victim: one told the contract refuses the payment, when one node was behind and the other did not answer: {} {}", r.text, r.err);
    assert!(r.get("detail").contains("execution reverted"), "what that node said is kept: {}", r.text);
    let b = refuses();
    for urls in [&[a.url.as_str(), b.url.as_str()][..], &[a.url.as_str()][..]] {
        let r = sent_to(&h, urls);
        assert_eq!((r.code, r.get("downToken")), (1, "E_CHAIN_EXECUTION".to_string()), "two nodes that say it, or one alone in the table: {} {}", r.text, r.err);
    }
}
