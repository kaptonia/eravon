mod common;

use common::*;
use eravon_literals::json::In;
use std::sync::Arc;

fn face(e: &eravon_mobile::Engine) -> String {
    snap(e, "shell").get("shown").and_then(|s| s.get("face")).and_then(In::as_str).unwrap_or_default().to_string()
}

#[test]
fn the_buyer_faces_carry_their_words_and_the_steps_they_need_are_the_buyers() {
    let r = root("faces");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    set_up(&e);
    settle(&e);
    assert_eq!(face(&e), "home");
    let home = snap(&e, "home");
    let shown = home.get("shown").expect("home shown");
    assert_eq!(shown.get("state").and_then(In::as_str), Some("ready"), "{shown:?}");
    for k in ["active", "done", "notes", "activity", "orders", "balanceTitle", "badge"] {
        assert!(shown.get(k).is_some(), "victim: a phone buyer whose home lacks {k}: {shown:?}");
    }

    assert!(ok(&act(&e, "page", r#"{"to":"orders","tab":"done"}"#)), "the home's done card lands on the orders page and its tab");
    settle(&e);
    assert_eq!(face(&e), "orders");
    let orders = snap(&e, "orders");
    assert!(matches!(orders.get("buyerOrders").and_then(|b| b.get("doneTab")), Some(In::Bool(true))), "victim: a phone buyer pressing Done lands on the active tab: {orders:?}");
    let shown = orders.get("shown").expect("orders shown");
    assert!(shown.get("list").is_some() && shown.get("search").is_some(), "{shown:?}");
    assert!(!ok(&act(&e, "page", r#"{"to":"home","tab":"done"}"#)), "a tab is only the buyer orders page's");

    assert!(ok(&act(&e, "order-back", "")), "victim: a phone buyer who opened an order cannot get back to the list");
    let said = text(&act(&e, "url-open", r#"{"k":"goods-page"}"#), "said").to_string();
    assert!(!said.contains(app::house::handset::buyer::BUYER_ONLY), "victim: a phone buyer pressing the goods page is refused as a seller: {said}");

    let hit = e.bo_hit("pe-new".into(), String::new(), String::new(), None, String::new()).expect("hit");
    assert!(hit.contains("not an order action"), "only an order's keys go through the order entry: {hit}");
    let hit = e.bo_hit("confirm".into(), String::new(), String::new(), None, String::new()).expect("hit");
    assert!(!hit.contains(app::house::handset::buyer::BUYER_ONLY), "an order key is the buyer's: {hit}");
    let hit = e.bo_hit("pay".into(), String::new(), String::new(), None, String::new()).expect("hit");
    assert!(!hit.contains("not an order action") && !hit.contains(app::house::handset::buyer::BUYER_ONLY), "victim: a phone buyer pressing Pay on an unpaid order and nothing happens: {hit}");

    assert!(ok(&act(&e, "page", r#"{"to":"paylink"}"#)));
    settle(&e);
    assert_eq!(face(&e), "paylink");
    let pay = snap(&e, "paylink");
    let shown = pay.get("shown").expect("paylink shown");
    assert_eq!(shown.get("tab").and_then(In::as_str), Some("pay"), "{shown:?}");
    assert!(shown.get("import").is_some() && shown.get("chainAdd").is_some(), "{shown:?}");

    let said = e.word("zh".into(), "BoNoWallet".into()).expect("word");
    assert!(said.contains("手机") && !said.contains("电脑"), "victim: a phone buyer told about this computer: {said}");
    for t in ["overview", "delivery", "dispute", "record", "fee"] {
        let named = eravon_mobile::word_named("zh".into(), format!("bo.tab.{t}")).expect("word by name");
        assert!(!named.is_empty() && !named.starts_with('⟦'), "victim: a phone buyer whose order tab {t} has no name: {named}");
    }
    assert!(eravon_mobile::word_named("zh".into(), "bo.tab.none".into()).expect("word by name").starts_with('⟦'), "a name not in the table says so");
    assert!(!eravon_mobile::qr_modules("ethereum:0xabc".into()).is_empty(), "the payment address draws as a code");
    let _ = std::fs::remove_dir_all(&r);
}
