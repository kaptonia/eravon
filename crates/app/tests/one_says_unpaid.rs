mod common;
#[path = "seat/buyer.rs"]
mod buyer;

use common::board::{ENDS, LATER, node_on, shop};
use buyer::{Buyer, put_out};

const DOWN: &str = "http://127.0.0.1:9";
const SERIES: &str = "0x5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e";

#[test]
fn an_order_address_one_node_alone_says_is_empty_is_not_given_up_or_paid_again_and_one_two_nodes_say_it_of_is() {
    let s = shop();
    let b = Buyer::of(&s);
    let now: u64 = LATER.parse().expect("a time");
    let other = node_on(&s.board);
    let (one, two, only) = ([s.url.as_str(), DOWN], [s.url.as_str(), other.as_str()], [s.url.as_str()]);

    let (v, link) = put_out(&s, 1, ENDS);
    let (first, second, third) = (b.order(&v, &link, ENDS - 1), b.order(&v, &link, ENDS - 2), b.order(&v, &link, ENDS - 3));
    let r = b.import(&only, "o1", &first);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    let r = b.import(&one, "o1", &second);
    assert_eq!((r.code, r.get("downToken")), (1, "E_ORDER_ID_HELD".to_string()), "victim: a buyer whose paid order's file is written over, one node behind saying its address is empty: {} {}", r.text, r.err);
    assert!(r.get("detail").contains("读不到付没付款") && r.get("detail").contains("E_CHAIN_UNREAD") && r.get("detail").contains(&first.instance), "{}", r.text);
    s.board.lock().unwrap().held.push((first.instance.clone(), 1));
    let r = b.import(&one, "o1", &second);
    assert!(r.get("downToken") == "E_ORDER_ID_HELD" && r.get("detail").contains("已收到付款"), "one node that shows money there is enough: {} {}", r.text, r.err);
    s.board.lock().unwrap().held.clear();
    let r = b.import(&two, "o1", &second);
    assert_eq!(r.code, 0, "two nodes that both say it is empty: {} {}", r.text, r.err);
    let r = b.import(&only, "o1", &third);
    assert_eq!(r.code, 0, "the only node of the table: {} {}", r.text, r.err);

    s.series.set(Some((SERIES, 1, 2)));
    let (v, link) = put_out(&s, 2, ENDS);
    s.series.set(None);
    let r = b.import(&only, "stage", &b.order(&v, &link, now - 1));
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    let signs = |urls: &[&str], link: &str| b.run("buyer-order-sign", urls, &["--link", link, "--candidate", "0"]);
    let r = signs(&one, &link);
    assert_eq!((r.code, r.get("downToken")), (1, "E_P3_SERIES_SAME".to_string()), "victim: a buyer who pays the same instalment twice, one node behind saying the first was never opened: {} {}", r.text, r.err);
    let (a, c) = (signs(&two, &link), signs(&only, &link));
    assert!(a.get("downToken") != "E_P3_SERIES_SAME" && !a.get("downToken").is_empty() && a.get("downToken") == c.get("downToken"), "two nodes, or the only one: the lapsed order is let go, and the check of the judge comes next: {} {}", a.text, c.text);
    let next = a.get("downToken");

    let (_, link) = put_out(&s, 3, now + 3_600);
    let r = signs(&one, &link);
    assert_eq!((r.code, r.get("downToken")), (4, "E_CHAIN_UNREAD".to_string()), "victim: a buyer with one key on two devices, whose second payment falls into the order the first already paid, its opening time pinned to the offer's end: {} {}", r.text, r.err);
    for urls in [&two[..], &only[..]] {
        let r = signs(urls, &link);
        assert_eq!(r.get("downToken"), next, "{urls:?}: {} {}", r.text, r.err);
    }
    let (_, link) = put_out(&s, 4, ENDS);
    let r = signs(&one, &link);
    assert_eq!(r.get("downToken"), next, "victim: a buyer placing a new order, whose address is of this very second and was never paid, held up because one node does not answer: {} {}", r.text, r.err);
}
