mod common;

use common::{PIN, quoted};
use common::board::shop;
use common::bundle::{acts, asks_to_be_signed, changed, cup, import, pack, posts, publish, up};

#[test]
fn a_product_taken_down_by_hand_comes_back_when_its_content_changed_or_the_seller_says_so() {
    let s = shop();
    let down = |id: &str| {
        let r = s.on_chain("seller-product-revoke", &["--id", id]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    };
    let id = up(&s, &import(&s, &pack(&s, "a", "shop.example", true, &[cup("red", "12")]), &[]), 1, 10);
    let on = import(&s, &pack(&s, "b", "shop.example", true, &[cup("red", "12")]), &["--relist", &id, "--dry-run", "true"]);
    assert!(on.code != 0 && on.text.contains("--relist"), "a product on sale is not one to put back: {}", on.text);
    down(&id);

    let n = posts(&s);
    let still = import(&s, &pack(&s, "c", "shop.example", true, &[cup("red", "12")]), &[]);
    let idle = publish(&s, &still.get("fingerprint"));
    assert!(acts(&still) == ["same"] && still.text.contains(r#""offSale":true"#) && idle.code == 0 && posts(&s) == n, "victim: a seller whose product taken down by hand went back on sale: {} {}", still.text, idle.text);

    let set = s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", &s.url]);
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let file = quoted(&pack(&s, "w", "shop.example", true, &[cup("red", "12")]));
    let window = |more: &str| {
        let script = s.h.root.join("steps.json");
        std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}},{{"do":"page","to":"goods"}},{{"do":"pe-bundle-import","file":{file},"again":"true"}}{more}]}}"#)).expect("a script");
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
            .args(["drive", "--data", s.h.data_s(), "--now", "1758413000", "--script", script.to_str().expect("utf-8"), "--budget-ms", "20000"])
            .env(eravon_os::HOME_VAR, &s.h.home)
            .output()
            .expect("the window's door runs");
        String::from_utf8_lossy(&o.stdout).split("\"bundle\":{").nth(1).unwrap_or_default().split("\"ready\"").next().unwrap_or_default().to_string()
    };
    let (yes, no) = (format!(r#",{{"do":"pe-bundle-relist","id":"{id}","on":"true"}}"#), format!(r#",{{"do":"pe-bundle-relist","id":"{id}","on":"false"}}"#));
    let page = window(&yes);
    assert!(page.contains(r#""act":"update""#) && page.contains(r#""changed":["listed"]"#) && page.contains(r#""offSale":true"#), "victim: a seller who ticks it and nothing is to be published: {page}");
    let page = window(&format!("{yes}{no}"));
    assert!(page.contains(r#""act":"same""#) && page.contains(r#""left":0"#), "ticked and unticked is as before: {page}");

    let back = import(&s, &pack(&s, "d", "shop.example", true, &[cup("red", "12")]), &["--relist", &id]);
    assert_eq!((acts(&back), changed(&back)), (vec!["update".to_string()], vec!["listed".to_string()]), "{}", back.text);
    asks_to_be_signed(&s, &back, &id);
    up(&s, &back, 2, 20);
    down(&id);
    let n = posts(&s);
    let after = publish(&s, &back.get("fingerprint"));
    assert!(after.code == 0 && posts(&s) == n, "victim: a seller who took it down again and whose old tick put it back: {}", after.text);

    let dear = import(&s, &pack(&s, "e", "shop.example", true, &[cup("red", "15")]), &[]);
    assert_eq!((acts(&dear), changed(&dear)), (vec!["update".to_string()], vec!["price".to_string()]), "victim: a seller who changed the price on the website and cannot publish it: {}", dear.text);
    asks_to_be_signed(&s, &dear, &id);
    up(&s, &dear, 3, 30);
}
