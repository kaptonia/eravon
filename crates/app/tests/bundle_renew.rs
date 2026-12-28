mod common;

use common::PIN;
use common::board::{ENDS, shop};
use common::bundle::{acts, asks_to_be_signed, changed, cup, import, pack, publish, rows, sign_by_hand, up};
use eravon_goods::goods;

const NOW: u64 = 1_758_412_800;
const DAY: u64 = 86_400;

#[test]
fn a_product_ended_or_about_to_is_renewed_by_the_same_bundle() {
    let s = shop();
    let first = import(&s, &pack(&s, "a", "shop.example", true, &[cup("red", "12")]), &[]);
    let id = up(&s, &first, 1, 10);
    let early = import(&s, &pack(&s, "b", "shop.example", true, &[cup("red", "12")]), &[]);
    assert_eq!((acts(&early), rows(&early, "products")[0].member("expiry").and_then(|x| x.as_int())), (vec!["same".to_string()], Some(ENDS)), "{}", early.text);

    let ends = NOW + 6 * DAY;
    let v = s.version(20, &s.h.address, ends, true);
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let fields = eravon_vault::store::open_read(s.h.data_s()).expect("readable").get(&s.h.address, eravon_store::seam::Box_::Products, &id).expect("the product").fields;
    let on_sale = goods::load(s.h.data_s(), &s.h.address, &id).expect("the draft");
    s.keep(&id, 2, &v, ends);
    {
        let st = eravon_vault::store::open_write(s.h.data_s(), "t", NOW + 30).expect("writable");
        let mut now = st.get(&s.h.address, eravon_store::seam::Box_::Products, &id).expect("the product").fields;
        now.retain(|(k, _)| k != goods::relist::RELIST);
        now.extend(fields.into_iter().filter(|(k, _)| k == "bundle" || k == "group" || k.starts_with("site")));
        st.put(&s.h.address, eravon_store::record::Kind::Product, &id, &now, &[(goods::PART_DRAFT.into(), on_sale.seal())], NOW + 30).expect("on sale");
    }
    eravon_store::writer::let_go(s.h.data_s());
    let soon = import(&s, &pack(&s, "c", "shop.example", true, &[cup("red", "12")]), &[]);
    assert_eq!((acts(&soon), changed(&soon)), (vec!["update".to_string()], vec!["expiry".to_string()]), "victim: a seller whose product ends in days and whose website cannot renew it: {}", soon.text);
    asks_to_be_signed(&s, &soon, &id);
    let file = pack(&s, "d", "shop.example", true, &[cup("red", "12")]);
    let late = (NOW + 40 * DAY).to_string();
    let over = s.h.run(&["seller-product-import", "--data", s.h.data_s(), "--now", &late, "--writer", "t", "--passcode", PIN, "--address", &s.h.address, "--endpoint", &s.url, "--log-index", &s.url, "--file", &file, "--dry-run", "true"], |_| {});
    assert_eq!((acts(&over), changed(&over)), (vec!["update".to_string()], vec!["expiry".to_string()]), "one already ended is renewed too: {} {}", over.text, over.err);
    let renewed = sign_by_hand(&s, &id, 3, 30);
    let went = publish(&s, &soon.get("fingerprint"));
    let told: Vec<String> = s.next_posts().iter().map(|p| String::from_utf8_lossy(&p.doc).into_owned()).collect();
    assert!(went.code == 0 && told.len() == 1 && told[0].contains(&renewed.terms_hash), "victim: a buyer holding the link of a product its website renewed, left at a dead page: {} {} {told:?}", went.text, went.err);
}
