mod common;

use common::board::{ENDS, FIRST_ENDS, shop};
use eravon_goods::next;

#[test]
fn a_version_posted_by_hand_still_leaves_word_on_the_old_link_and_takes_the_old_one_down() {
    let s = shop();
    let me = s.h.address.clone();
    let (v1, v2) = (s.version(1, &me, FIRST_ENDS, true), s.version(2, "0x00000000000000000000000000000000000000d4", ENDS, true));
    s.keep("p1", 1, &v1, FIRST_ENDS);
    let post = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(post.code, 0, "{} {}", post.text, post.err);
    s.keep("p1", 2, &v2, ENDS);
    let by_hand = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(by_hand.code, 0, "{} {}", by_hand.text, by_hand.err);
    assert!(s.next_posts().is_empty(), "the version alone goes on the board");
    let down = "http://127.0.0.1:9";
    let unread = s.run("seller-product-refresh", &["--endpoint", down, "--log-index", down]);
    assert!(unread.text.contains("\"unswept\":[{\"chainId\":1") && unread.text.contains("\"sweptAt\":null"), "victim: a seller told the products were checked while the chain was not read, so a judge's new terms go unseen: {} {}", unread.text, unread.err);
    let up = s.on_chain("seller-product-refresh", &[]);
    let sent = s.next_posts();
    assert_eq!(sent.len(), 1, "victim: a seller who changed the payout address and pressed Publish, whose old link goes on taking payments at the old address: {} {}", up.text, up.err);
    let record = next::read(&sent[0].doc).expect("the record on the board reads");
    assert!(record.rows.len() == 1 && record.rows[0].from.eq_ignore_ascii_case(&v1.terms_hash) && record.rows[0].to.eq_ignore_ascii_case(&v2.terms_hash), "{record:?}");
    let gone: Vec<u64> = eravon_goods::goods::relist::versions(s.h.data_s(), &me, "p1").expect("the versions").into_iter().filter(|v| v.revoked).map(|v| v.version).collect();
    assert_eq!(gone, vec![1], "{} {}", up.text, up.err);
}
