mod common;

use common::board::shop;
use common::bundle::{Cup, acts, changed, import, pack, posts, publish, up};
use eravon_goods::goods;

#[test]
fn units_put_back_on_the_website_come_back_here_and_sold_ones_do_not() {
    let s = shop();
    let me = s.h.address.clone();
    let cap = |edit: bool, id: &str| if edit { goods::load_edit(s.h.data_s(), &me, id) } else { goods::load(s.h.data_s(), &me, id) }.expect("the product").cap();
    let red = |more: &'static str| Cup { key: "red", price: "12", more };
    const FIVE: &str = r#","limitOrders":true,"maxOrders":5"#;
    const AGAIN: &str = r#","digital":true,"limitOrders":true,"maxOrders":5"#;

    let id = up(&s, &import(&s, &pack(&s, "a", "shop.example", true, &[red(FIVE)]), &[]), 1, 10);
    let left = s.run("seller-product-left", &["--id", &id, "--orders-left", "3"]);
    assert_eq!(left.code, 0, "{} {}", left.text, left.err);
    let same = import(&s, &pack(&s, "b", "shop.example", true, &[red(FIVE)]), &[]);
    assert_eq!((acts(&same), cap(false, &id)), (vec!["same".to_string()], 3), "victim: a seller whose sold units came back because the same draft was imported again: {}", same.text);

    let file = pack(&s, "c", "shop.example", true, &[red(AGAIN)]);
    let more = import(&s, &file, &[]);
    assert_eq!((acts(&more), changed(&more), cap(true, &id)), (vec!["update".to_string()], vec!["maxOrders".to_string()], 5), "victim: a seller who restocked to the same number and sells only what was left: {}", more.text);
    let twice = import(&s, &file, &["--reimport", "true"]);
    assert_eq!((acts(&twice), cap(true, &id)), (vec!["update".to_string()], 5), "victim: a seller who imported the restock twice before publishing and lost it: {}", twice.text);
    let done = publish(&s, &twice.get("fingerprint"));
    assert!(done.code == 0 && cap(false, &id) == 5 && posts(&s) == 1, "{} {}", done.text, done.err);
    let idle = import(&s, &file, &["--reimport", "true"]);
    assert_eq!((acts(&idle), cap(false, &id)), (vec!["same".to_string()], 5));
}
