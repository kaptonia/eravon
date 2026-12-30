mod common;

use common::board::{shop, ENDS, FIRST_ENDS};
use eravon_goods::next;

#[test]
fn a_successor_record_not_in_a_block_yet_is_read_again_and_not_paid_for_twice_and_a_chain_that_cannot_send_says_so_on_each_product() {
    let s = shop();
    let me = s.h.address.clone();
    let (v1, v2) = (s.version(1, &me, FIRST_ENDS, true), s.version(2, "0x00000000000000000000000000000000000000d4", ENDS, true));
    s.keep("p1", 1, &v1, FIRST_ENDS);
    let post = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(post.code, 0, "{} {}", post.text, post.err);
    s.keep("p1", 2, &v2, ENDS);

    s.board.lock().unwrap().broke = true;
    let up = s.on_chain("seller-product-refresh", &[]);
    assert_ne!(up.code, 0, "{}", up.text);
    let told = s.run("seller-product-updates", &[]);
    assert!(told.text.contains("\"fault\":{") && told.text.contains("E_RELIST_GAS"), "victim: a seller with no ETH whose products stay on the old version and whose page never says why: {}", told.text);
    s.board.lock().unwrap().broke = false;

    let sent = || s.board.lock().unwrap().sent.len();
    s.board.lock().unwrap().unmined = Some(next::key(&me));
    let first = s.on_chain("seller-product-refresh", &[]);
    assert_eq!(s.next_posts().len(), 1, "one successor record goes out: {} {}", first.text, first.err);
    let n = sent();
    for _ in 0..2 {
        let again = s.on_chain("seller-product-refresh", &[]);
        assert_eq!((s.next_posts().len(), sent()), (1, n), "victim: a seller who pays for the same record again at every round while it waits for a block: {} {}", again.text, again.err);
        assert!(again.text.contains("E_GOODS_NEXT_UNSEEN") || again.text.contains("E_V_UNCONFIRMED"), "it says the record is still on its way: {}", again.text);
    }
    s.board.lock().unwrap().unmined = None;
    let done = s.on_chain("seller-product-refresh", &[]);
    assert_eq!((s.next_posts().len(), s.board.lock().unwrap().revoked.len()), (1, 1), "in a block, it is settled and the old version comes down: {} {}", done.text, done.err);
    let told = s.run("seller-product-updates", &[]);
    assert!(!told.text.contains("\"fault\":{"), "{}", told.text);
}
