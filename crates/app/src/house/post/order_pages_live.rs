use super::bench::case_at;
use super::bench_live::FLAG;
use super::door_live::{alone, Door};
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::i18n::{get, Key};
use crate::house::refresh::Cause;
use eravon_casepost::post;
use eravon_store::vault::Seat;

fn name(test: &str) -> String {
    format!("house::post::order_pages_live::{test}")
}

fn step(s: &mut Door, step: Step, args: &[(&str, &str)]) {
    s.quiet();
    let a = Act { step, args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
    let said = crate::house::exec::run(&mut s.sh, &a);
    assert!(said.is_ok(), "{step:?}: {said:?}");
    s.quiet();
}

fn read_again(s: &mut Door) {
    s.quiet();
    s.sh.refresh_for(Cause::Key, None);
    s.quiet();
}

fn page(s: &Door) -> String {
    let v = eravon_literals::json::Out::O(crate::house::shown::bo::shown(&s.sh));
    String::from_utf8_lossy(&eravon_literals::json::write(&v)).into_owned()
}

#[test]
fn a_delivery_is_one_line_a_changed_key_is_shown_and_the_goods_are_where_the_seller_wrote() {
    if !alone(&name("a_delivery_is_one_line_a_changed_key_is_shown_and_the_goods_are_where_the_seller_wrote"), FLAG) {
        return;
    }
    let mut s = Door::open("order-pages", Seat::Buyer);
    let (goods, photo) = ("a1".repeat(32), "bb".repeat(32));
    s.d.chain.on(|t| {
        t.claims = vec![format!("0x{goods}")];
        t.commits = vec![(format!("0x{:064x}", 0xc1a1), goods.clone()), (format!("0x{}", "22".repeat(32)), photo.clone())];
    });
    read_again(&mut s);
    step(&mut s, Step::Page, &[("to", "home")]);
    let acts = s.sh.desk.sh.buyer_home.as_ref().and_then(|h| h.activity.clone()).expect("the home page is read").expect("the activity reads");
    let said: Vec<&str> = acts.iter().map(|a| a.say.as_str()).collect();
    let times = |w: &str| said.iter().filter(|x| **x == w).count();
    assert_eq!((times("交付"), times("提交证据")), (1, 1), "victim: a buyer who reads one delivery as a delivery and as evidence the seller handed in: {said:?}");

    let lang = crate::lang::lang();
    let (now, there) = (get(lang, Key::OrdersKvAddrNow).0, get(lang, Key::BoInMessages).0);
    step(&mut s, Step::Page, &[("to", "orders")]);
    step(&mut s, Step::BoOpen, &[("instance", case_at())]);
    let signed = s.d.b.seller.me.clone();
    let opened = |s: &mut Door| {
        let mut b = s.sh.desk.sh.buyer_orders.clone().expect("the orders are read");
        b.rows.as_mut().and_then(|r| r.as_mut().ok()).and_then(|r| r.first_mut()).expect("the order").seller = signed.clone();
        b.open_row(&s.d.b.data, &s.d.b.me, case_at(), crate::house::buyer_orders::Tab::Overview);
        s.sh.desk.sh.buyer_orders = Some(b);
        page(s)
    };
    let first = opened(&mut s);
    assert!(first.contains(&signed) && !first.contains(&now), "a seller whose key is the one that signed has one address: {first}");
    assert!(first.contains("\"done\":true") && !first.contains(&there), "a delivery no message goes with points nowhere: {first}");

    let moved = "0x00000000000000000000000000000000000000f7";
    s.d.chain.on(|t| t.rekeyed = vec![(signed.clone(), moved.into())]);
    let after = opened(&mut s);
    assert!(after.contains(&format!("\"{signed}\"],[\"{now}\",\"{moved}\"]")), "victim: a buyer who checks an address and is shown only the one its seller left: {after}");

    s.d.chain.on(|t| t.rekeyed = Vec::new());
    post::send(&s.d.b.seller, &s.d.b.seller.me, &s.d.b.seller.case(), "all", "CODE-1", None).expect("the seller writes");
    s.d.b.pull_here();
    super::listen::bump();
    let there_now = page(&s);
    assert!(there_now.contains(&format!("\"inMessages\":\"{there}\"")), "victim: a buyer of digital goods told they are delivered, who finds nothing and asks for the money back: {there_now}");
    assert!(!there_now.contains("自动交付"), "how it was delivered is not known here");
}

#[test]
fn the_sellers_page_shows_the_key_its_buyer_holds_now() {
    if !alone(&name("the_sellers_page_shows_the_key_its_buyer_holds_now"), FLAG) {
        return;
    }
    let mut s = Door::open("order-pages-seller", Seat::Seller);
    let moved = "0x00000000000000000000000000000000000000f8";
    let held = |s: &mut Door| {
        read_again(s);
        step(s, Step::OrderRow, &[("instance", case_at())]);
        let o = s.sh.desk.sh.seller.orders.as_ref().expect("the orders are read");
        (o.row().map(|r| r.buyer.clone()).unwrap_or_default(), o.open.detail.as_ref().and_then(|d| d.party_now.clone()))
    };
    let (buyer, none) = held(&mut s);
    assert!(!buyer.is_empty() && none.is_none(), "{buyer} {none:?}");
    s.d.chain.on(|t| t.rekeyed = vec![(buyer.clone(), moved.into())]);
    step(&mut s, Step::OrderBack, &[]);
    assert_eq!(held(&mut s).1.as_deref(), Some(moved), "victim: a seller who checks where the buyer is and is shown only the key they left");
}
