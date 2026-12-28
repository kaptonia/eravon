mod common;

use common::board::{shop, ENDS, FIRST_ENDS};
use eravon_goods::goods::relist;

#[test]
fn a_version_an_order_was_just_paid_under_is_not_taken_down_before_this_machine_has_heard_of_the_payment() {
    let s = shop();
    let me = s.h.address.clone();
    let (v1, v2) = (s.version(1, &me, FIRST_ENDS, true), s.version(2, "0x00000000000000000000000000000000000000d4", ENDS, true));
    s.keep("p1", 1, &v1, FIRST_ENDS);
    let post = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(post.code, 0, "{} {}", post.text, post.err);
    let link = eravon_link::transport::decode_link(post.get("link").as_bytes()).expect("a link").0;
    let listing = eravon_link::listing::listing(&v1.listing).expect("a listing");
    let key = [0x42; 32];
    let buyer = hex_of_key(&key);
    let sd = eravon_cli::buyer::sign_order(&eravon_cli::buyer::SignIn { key: &key, buyer: &buyer, payout: &buyer, link: &link, listing: &v1.listing, p: &listing, candidate: 0, seq: None, open_by: FIRST_ENDS - 1, prev: eravon_standard::order::NO_PREV, trade: eravon_standard::chain::Trade::New, attachments: &[] }).expect("an order");
    let receipt = s.h.root.join("receipt.json");
    std::fs::write(&receipt, &sd.receipt).expect("the receipt");
    let pasted = s.run("seller-receipt-paste", &["--endpoint", &s.url, "--receipt", &receipt.display().to_string()]);
    assert_eq!(pasted.code, 0, "{} {}", pasted.text, pasted.err);
    s.board.lock().unwrap().held.push((sd.instance.clone(), 1000));
    s.keep("p1", 2, &v2, ENDS);
    eravon_goods::opening::set_max_count(s.h.data_s(), "t", &me, 1_758_412_802, "p1", Some(3)).expect("a limit");
    eravon_store::writer::let_go(s.h.data_s());
    let up = s.on_chain("seller-product-refresh", &[]);
    let gone = || relist::versions(s.h.data_s(), &me, "p1").expect("the versions").into_iter().filter(|v| v.revoked).map(|v| v.version).collect::<Vec<_>>();
    assert_eq!((s.next_posts().len(), gone()), (1, Vec::<u64>::new()), "victim: a buyer who had just paid, whose order can no longer open and is refunded: {} {}", up.text, up.err);
    assert!(up.text.contains("&max=3") && up.text.contains("\"maxCount\":3"), "victim: a seller whose limit is not on the link handed out after an update: {}", up.text);
    s.board.lock().unwrap().held.clear();
    let up = s.on_chain("seller-product-refresh", &[]);
    assert_eq!(gone(), vec![1], "nothing is paid under it: it goes: {} {}", up.text, up.err);
}

fn hex_of_key(key: &[u8; 32]) -> String {
    eravon::hexfmt::encode(&eravon::cryptox::address_of_privkey(key).expect("an address"))
}
