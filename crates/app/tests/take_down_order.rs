mod common;
#[path = "common/fragile.rs"]
mod fragile;
#[path = "common/shelf.rs"]
mod shelf;

use common::board::shop;
use eravon_goods::goods;
use shelf::{drive, up, NOW};

#[test]
fn an_older_version_goes_down_first_and_the_product_is_noted_down_only_once_every_version_is() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    let set = s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", &s.url]);
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let row = |id: &str| goods::list(&data, &me, "").expect("the list").into_iter().find(|r| r.id == id).expect("the product").as_of(NOW);
    let state = |id: &str| {
        let r = s.run("seller-product-show", &["--id", id]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        r.out.member("group").and_then(|g| g.member("state")).and_then(|x| x.as_str()).unwrap_or_default().to_string()
    };
    let down = || s.board.lock().unwrap().revoked.clone();
    let sent = || s.board.lock().unwrap().sent.len();

    let (one, two) = (up(&s, "poster", 1, 1), up(&s, "poster", 2, 2));
    let dies = fragile::node(&s.board, 1, fragile::dies_after(sent() + 1));
    let r = s.run("seller-product-revoke", &["--id", "poster", "--endpoint", &dies, "--log-index", &dies, "--send", "true", "--wait", "1"]);
    assert!(r.code != 0, "{} {}", r.text, r.err);
    assert_eq!(down(), [one.terms_hash.clone()], "victim: a buyer paying the old price of a product that already reads as taken down");
    assert!(!row("poster").revoked && row("poster").take_down_failed(), "victim: a seller told it is off sale while a link still takes payment: {:?}", row("poster"));
    assert_eq!(state("poster"), "unrevoked");
    let before = sent();
    let r = s.on_chain("seller-product-revoke", &["--id", "poster"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!((down(), sent()), (vec![one.terms_hash.clone(), two.terms_hash.clone()], before + 1), "the one that went is not sent again: {}", r.text);
    assert_eq!((row("poster").revoked, state("poster").as_str()), (true, "unlisted"));

    let half = |id: &str, nonce: u64| {
        let (old, now) = (up(&s, id, 1, nonce), up(&s, id, 2, nonce + 1));
        s.board.lock().unwrap().revoked.push(now.terms_hash.clone());
        goods::revoked_recorded(&data, &me, "t", NOW, id, "0xab").expect("noted down by the version before");
        eravon_store::writer::let_go(&data);
        old
    };
    let old = half("lamp", 11);
    assert_eq!(state("lamp"), "unrevoked", "victim: a seller whose take-down was cut short before, shown as done while the old link still takes payment");
    let before = sent();
    let r = s.on_chain("seller-product-revoke", &["--id", "lamp"]);
    assert_eq!(r.code, 0, "victim: that seller answered there is nothing to take down: {} {}", r.text, r.err);
    assert!(down().contains(&old.terms_hash) && sent() == before + 1, "only what was left goes: {}", r.text);
    assert_eq!(state("lamp"), "unlisted");
    let r = s.on_chain("seller-product-revoke", &["--id", "lamp"]);
    assert!(r.code != 0 && sent() == before + 1, "all down: nothing is left to send: {} {}", r.text, r.err);

    let old = half("cup", 21);
    let said = drive(&s, r#"{"do":"page","to":"goods"},{"do":"pd-open","id":"cup"},{"do":"pd-revoke","ask":"true"},{"do":"pd-revoke"}"#);
    assert!(down().contains(&old.terms_hash) && state("cup") == "unlisted", "victim: a seller whose window has no key for the version left on sale: {said:?}");
}
