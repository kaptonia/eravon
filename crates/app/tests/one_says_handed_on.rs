mod common;
#[path = "seat/buyer.rs"]
mod buyer;

use common::Ran;
use common::board::{ENDS, node_on, shop};
use buyer::{Buyer, put_out};

const DOWN: &str = "http://127.0.0.1:9";

fn rows(r: &Ran, k: &str) -> Vec<eravon::json::Value> {
    r.out.member(k).and_then(|x| x.as_arr()).cloned().unwrap_or_default()
}

#[test]
fn an_order_one_node_alone_says_is_not_paid_is_handed_on_with_the_key_and_one_two_nodes_say_it_of_is_not() {
    let s = shop();
    let b = Buyer::of(&s);
    let other = node_on(&s.board);
    let (one, two, only) = ([s.url.as_str(), DOWN], [s.url.as_str(), other.as_str()], [s.url.as_str()]);
    let (v, link) = put_out(&s, 1, ENDS);
    let sd = b.order(&v, &link, ENDS - 1);
    let r = b.import(&only, "o1", &sd);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    let listed = |urls: &[&str]| {
        let r = b.run("buyer-vault-rotate", urls, &["--continue", "true"]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        let ids: Vec<String> = rows(&r, "orders").iter().filter_map(|o| Some(o.member("id")?.as_str()?.to_string())).collect();
        (ids, rows(&r, "casesUnread").len(), r)
    };
    let (ids, unread, r) = listed(&one);
    assert_eq!((ids, unread), (vec!["o1".to_string()], 1), "victim: a buyer whose paid order stays with the key left behind and can no longer open, one node behind saying it was not paid: {}", r.text);
    assert!(r.text.contains("E_CHAIN_UNREAD") && r.text.contains("没有两处同答") && r.text.contains("o1"), "and the listing says it was not read: {}", r.text);
    for urls in [&two[..], &only[..]] {
        let (ids, unread, r) = listed(urls);
        assert_eq!((ids, unread), (Vec::new(), 0), "{urls:?}: not paid, nothing to hand on: {}", r.text);
    }
    s.board.lock().unwrap().held.push((sd.instance.clone(), 1));
    let (ids, unread, r) = listed(&one);
    assert_eq!((ids, unread), (vec!["o1".to_string()], 0), "one node that shows money there is enough: {}", r.text);
}
