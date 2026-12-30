mod common;

use common::board::{FIRST_ENDS, shop};
use eravon_goods::goods::{self as goods, relist};
use eravon_store::record::Kind;
use eravon_store::seam::Box_;

#[test]
fn a_product_the_update_did_not_sign_again_is_answered_with_what_stopped_it_and_never_as_nothing_to_update() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    let set = s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", &s.url]);
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let v = s.version(1, &me, FIRST_ENDS, true);
    s.keep("poster", 1, &v, FIRST_ENDS);
    let up = s.on_chain("seller-product-post", &["--id", "poster"]);
    assert_eq!(up.code, 0, "{} {}", up.text, up.err);
    let w = eravon_vault::store::open_write(&data, "t", 1_758_412_900).expect("writable");
    let mut fields = w.get(&me, Box_::Products, "poster").expect("the product").fields;
    fields.retain(|(k, _)| k != "pending" && k != relist::RELIST);
    fields.push(("pending".to_string(), "payout".into()));
    fields.push((relist::RELIST.to_string(), "payout".into()));
    w.put(&me, Kind::Product, "poster", &fields, &[], 1_758_412_900).expect("the payout address moved");
    drop(w);
    eravon_store::writer::let_go(&data);

    let half = s.on_chain("seller-product-refresh", &["--endpoint", "http://127.0.0.1:9"]);
    let said = format!("{} {}", half.text, half.err);
    assert!(half.code != 0 && said.contains("E_CHAIN_UNREAD"), "victim: a seller who changed the payout address, whose old version is still on sale because one node was silent, and who is not told so: {said}");
    assert!(!said.contains("E_RELIST_NONE"), "victim: that seller told there was nothing to update: {said}");
    let kept = goods::records(&data, &me).expect("the records").into_iter().find(|(_, r)| r.id == "poster").and_then(|(_, r)| relist::fault_of(&r)).expect("why it was not updated is kept");
    assert!(kept.0 != relist_none() && kept.1.contains("E_CHAIN_UNREAD"), "the window shows the same: {kept:?}");

    let whole = s.on_chain("seller-product-refresh", &[]);
    let said = format!("{} {}", whole.text, whole.err);
    assert!(whole.code != 0 && !said.contains("E_RELIST_NONE") && said.contains("not signed again"), "its draft can no longer be made into terms: that is what is said: {said}");
    assert_eq!(goods::list(&data, &me, "").expect("the list").into_iter().find(|r| r.id == "poster").map(|r| (r.version, r.revoked)), Some((1, false)), "what is on sale is kept");
}

fn relist_none() -> &'static str {
    eravon_cli::deskops::relist::E_RELIST_NONE
}
