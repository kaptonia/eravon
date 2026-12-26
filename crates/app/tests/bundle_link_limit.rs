mod common;

use common::board::{ENDS, shop};
use eravon_store::{record::Kind, seam::Box_};

#[test]
fn a_bundle_published_hands_out_links_that_carry_each_products_own_limit() {
    let s = shop();
    let me = s.h.address.clone();
    let v = s.version(1, &me, ENDS, true);
    s.keep("p1", 1, &v, ENDS);
    let of = "f".repeat(64);
    {
        let st = eravon_vault::store::open_write(s.h.data_s(), "t", 1_758_412_801).expect("writable");
        let mut fields = st.get(&me, Box_::Products, "p1").expect("the product").fields;
        fields.push((eravon_goods::goods::BUNDLE.to_string(), format!("{of}:0")));
        st.put(&me, Kind::Product, "p1", &fields, &[], 1_758_412_801).expect("it came from the bundle");
    }
    eravon_store::writer::let_go(s.h.data_s());
    eravon_goods::opening::set_max_count(s.h.data_s(), "t", &me, 1_758_412_802, "p1", Some(3)).expect("a limit");
    eravon_store::writer::let_go(s.h.data_s());
    let r = s.on_chain("seller-product-publish", &["--bundle", &of]);
    let piece = r.out.member("pieces").and_then(|p| p.as_arr()).and_then(|p| p.first()).unwrap_or_else(|| panic!("a piece: {} {}", r.text, r.err));
    let says = |k: &str| piece.member(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    assert!(r.code == 0 && says("link").starts_with("eravon://open?e="), "{} {}", r.text, r.err);
    assert!(says("call").contains("&max=3") && piece.member("maxCount").and_then(|n| n.as_int()) == Some(3), "victim: a seller who allows three at once and whose bundle hands out links that take ten: {}", r.text);
}
