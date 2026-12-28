mod common;

use common::board::{ENDS, FIRST_ENDS, Shop, node_on, shop};
use eravon_goods::goods::relist;

const DOWN: &str = "http://127.0.0.1:9";

fn ordered(s: &Shop, id: &str, nonce: u64) {
    let me = s.h.address.clone();
    let (v1, v2) = (s.version(nonce, &me, FIRST_ENDS, true), s.version(nonce + 1, "0x00000000000000000000000000000000000000d4", ENDS, true));
    s.keep(id, 1, &v1, FIRST_ENDS);
    let post = s.on_chain("seller-product-post", &["--id", id]);
    assert_eq!(post.code, 0, "{} {}", post.text, post.err);
    let link = eravon_link::transport::decode_link(post.get("link").as_bytes()).expect("a link").0;
    let listing = eravon_link::listing::listing(&v1.listing).expect("a listing");
    let key = [0x42; 32];
    let buyer = eravon::hexfmt::encode(&eravon::cryptox::address_of_privkey(&key).expect("an address"));
    let sd = eravon_cli::buyer::sign_order(&eravon_cli::buyer::SignIn { key: &key, buyer: &buyer, payout: &buyer, link: &link, listing: &v1.listing, p: &listing, candidate: 0, seq: None, open_by: FIRST_ENDS - 1, prev: eravon_standard::order::NO_PREV, trade: eravon_standard::chain::Trade::New, attachments: &[] }).expect("an order");
    let receipt = s.h.root.join("receipt.json");
    std::fs::write(&receipt, &sd.receipt).expect("the receipt");
    let pasted = s.run("seller-receipt-paste", &["--endpoint", &s.url, "--receipt", &receipt.display().to_string()]);
    assert_eq!(pasted.code, 0, "{} {}", pasted.text, pasted.err);
    s.keep(id, 2, &v2, ENDS);
    let post = s.on_chain("seller-product-post", &["--id", id]);
    assert_eq!(post.code, 0, "{} {}", post.text, post.err);
}

#[test]
fn a_version_an_order_is_out_under_is_not_taken_down_on_one_node_that_says_nothing_was_paid() {
    let s = shop();
    ordered(&s, "p1", 1);
    ordered(&s, "p2", 3);
    let gone = |id: &str| relist::versions(s.h.data_s(), &s.h.address, id).expect("the versions").into_iter().filter(|v| v.revoked).map(|v| v.version).collect::<Vec<_>>();
    let refresh = |urls: &[&str], id: &str| {
        let mut a = vec!["--id", id, "--log-index", s.url.as_str(), "--send", "true", "--wait", "1"];
        urls.iter().for_each(|u| a.extend(["--endpoint", u]));
        s.run("seller-product-refresh", &a)
    };
    for id in ["p1", "p2"] {
        let up = refresh(&[&s.url, DOWN], id);
        assert!(up.text.contains("\"held\"") && gone(id).is_empty(), "victim: a buyer who paid under the old version, whose order can no longer open, one node behind saying nothing was paid: {} {}", up.text, up.err);
    }
    let other = node_on(&s.board);
    for (id, urls) in [("p1", vec![s.url.as_str(), other.as_str()]), ("p2", vec![s.url.as_str()])] {
        let up = refresh(&urls, id);
        assert_eq!(gone(id), vec![1], "{id}: nothing is paid under it: it goes: {} {}", up.text, up.err);
    }
}
