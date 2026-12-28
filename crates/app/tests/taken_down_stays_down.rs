mod common;

use common::board::{ENDS, FIRST_ENDS, shop};
use eravon_goods::goods::{self as goods, relist};

#[test]
fn a_product_taken_down_on_chain_is_noted_so_here_and_neither_it_nor_one_whose_take_down_failed_goes_back_on_sale_by_itself() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    let posts = |doc: &[u8]| s.board.lock().unwrap().posts.iter().filter(|p| p.doc == doc).count();
    let row = |id: &str| goods::list(&data, &me, "").expect("the list").into_iter().find(|r| r.id == id).expect("the product");
    let up = |id: &str, nonce: u64| {
        let v = s.version(nonce, &me, FIRST_ENDS, true);
        s.keep(id, 1, &v, FIRST_ENDS);
        let r = s.on_chain("seller-product-post", &["--id", id]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        v
    };
    let signed_again = |id: &str, nonce: u64| {
        let v = s.version(nonce, "0x00000000000000000000000000000000000000d4", ENDS, true);
        s.keep(id, 2, &v, ENDS);
        v
    };
    let set = s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", &s.url]);
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);

    let (sold, gone, failed, plain) = (up("sold", 1), up("gone", 2), up("failed", 3), up("plain", 4));
    let (gone2, failed2, plain2) = (signed_again("gone", 12), signed_again("failed", 13), signed_again("plain", 14));
    let down = s.run("seller-product-revoke", &["--id", "failed", "--endpoint", "http://127.0.0.1:9", "--send", "true", "--wait", "1"]);
    assert!(down.code != 0 && row("failed").take_down_failed(), "{} {}", down.text, down.err);
    s.board.lock().unwrap().revoked.extend([sold.terms_hash.clone(), gone.terms_hash.clone()]);
    assert!(row("sold").listed && row("gone").listed, "taken down on the chain, and this machine has not noted it");

    let r = s.on_chain("seller-watch", &["--scan", "true"]);
    let said = format!("{} {}", r.text, r.err);
    assert_eq!(posts(&gone2.listing), 0, "victim: a seller who took it down on another device while its new version waited here, and pays gas to have it go back on sale by itself: {said}");
    assert_eq!(posts(&failed2.listing), 0, "victim: a seller whose take-down failed and whose product goes up again in a new version instead: {said}");
    assert_eq!(posts(&plain2.listing), 1, "one nobody took down goes up by itself: {said}");
    for id in ["sold", "gone"] {
        assert!(row(id).revoked && !row(id).listed, "victim: a seller shown {id} as on sale after taking it down, who pays to take it down again: {said}");
    }
    assert!(!row("failed").revoked && !row("plain").revoked, "{said}");
    assert!(relist::versions(&data, &me, "plain").expect("the versions").iter().any(|v| v.terms_hash == plain.terms_hash && v.revoked), "{said}");
    assert!(posts(&failed.listing) == 1, "{said}");

    up("late", 5);
    let late2 = signed_again("late", 15);
    let asked = |extra: &[&str]| {
        let r = s.on_chain("seller-product-refresh", extra);
        let failed_said = r.out.member("items").and_then(|x| x.as_arr()).into_iter().flatten().any(|i| i.member("id").and_then(|x| x.as_str()) == Some("failed") && i.member("takeDownFailed") == Some(&eravon::json::Value::Bool(true)));
        (r, failed_said)
    };
    let half = s.on_chain("seller-product-refresh", &["--id", "late", "--endpoint", "http://127.0.0.1:9"]);
    assert!(posts(&late2.listing) == 0 && !row("late").revoked, "victim: a seller whose product goes back on sale on the word of one node, the other silent: {} {}", half.text, half.err);
    let (r, failed_said) = asked(&[]);
    let said = format!("{} {}", r.text, r.err);
    assert_eq!((posts(&failed2.listing), row("failed").version), (0, 2), "victim: a seller who updates everything by a script and pays to have the one whose take-down failed on sale again: {said}");
    assert_eq!(posts(&late2.listing), 1, "the rest are updated: {said}");
    assert!(failed_said, "and it is said which one was left: {said}");
    let (r, _) = asked(&[]);
    assert!(r.code != 0 && r.err.contains("--id") | r.text.contains("--id") && r.text.contains("failed"), "with it alone left, the way is told: {} {}", r.text, r.err);
    let (r, _) = asked(&["--id", "failed"]);
    assert_eq!(posts(&failed2.listing), 1, "named, it goes up: {} {}", r.text, r.err);
}
