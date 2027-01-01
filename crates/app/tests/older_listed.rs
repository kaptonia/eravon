mod common;

use common::board::{ENDS, shop};

#[test]
fn a_product_on_the_replaced_contract_is_answered_as_past_and_gives_no_link_until_it_is_updated() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    let v1 = s.version_on(eravon_literals::constants::FIRST_MAINNET.logic, 1, &me, ENDS);
    s.keep("p1", 1, &v1, ENDS);
    let up = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(up.code, 0, "{} {}", up.text, up.err);
    eravon_store::writer::let_go(&data);
    let states = || {
        let l = s.run("seller-product-list", &[]);
        assert_eq!(l.code, 0, "{} {}", l.text, l.err);
        l.text.matches("\"state\":\"past\"").count()
    };
    assert!(states() >= 2, "victim: a seller, or their agent, who reads a product as listed after the contract was replaced: {}", s.run("seller-product-list", &[]).text);
    let g = app::house::seller::Goods::local(&data, &me, 0);
    assert_eq!(g.groups.iter().map(|g| g.state.word()).collect::<Vec<_>>(), ["past"], "the window reads the same");
    let png = s.h.root.join("qr.png").display().to_string();
    let qr = s.run("seller-product-qr", &["--id", "p1", "--out", &png]);
    assert_eq!((qr.code, qr.get("downToken").as_str()), (1, "E_A1_PAST_LISTING"), "victim: a seller handing out a code no buyer can pay: {} {}", qr.text, qr.err);
    let view = eravon_goods::goods::view(&data, &me, "p1", 1_758_412_900).expect("reads");
    assert!(view.links.is_empty() && view.current_link().is_none() && !view.ended_with_the_key());

    let v2 = s.version(2, &me, ENDS, true);
    s.keep("p1", 2, &v2, ENDS);
    let up = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(up.code, 0, "{} {}", up.text, up.err);
    eravon_store::writer::let_go(&data);
    assert_eq!(states(), 0, "updated, it is listed again");
    assert_eq!(app::house::seller::Goods::local(&data, &me, 0).groups[0].state.word(), "listed");
}
