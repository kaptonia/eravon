mod common;
#[path = "../../../crates/eravon-buyer/tests/common/scenes.rs"]
mod scenes;
#[path = "common/shaped.rs"]
mod shaped;
#[path = "common/shop.rs"]
mod shop;
#[path = "../../../crates/eravon-buyer/tests/common/world.rs"]
mod world;

use common::Page;
use eravon_literals::json::{write, In};
use shop::*;
use std::collections::BTreeSet;

const PRICE: u128 = 12_500_000_000_000_000_000;
const BACK: &str = "https://shop.example/done?o=7#paid";

fn asks(query: &'static str) -> Set {
    Set { entry: Box::leak(format!(r#""query":"{query}""#).into_boxed_str()), ..Set::default() }
}

fn b64(s: &str) -> String {
    eravon_terms::form::b64url_encode(s.as_bytes())
}

fn sold(m: &Market, state: &'static str) {
    m.answers(move |_, q| {
        let given = q.get("receipt").and_then(In::as_str).expect("a receipt").to_string();
        let all = if given.starts_with("eravon-receipts:") { eravon_buyer::deskops::batch::singles(&given).expect("reads back") } else { vec![given] };
        let one: Vec<String> = all.iter().map(|r| format!(r#"{{"order":"{}","state":"{state}","got":"0","kept":true}}"#, instance_of(r))).collect();
        (200, format!(r#"{{"orders":[{}]}}"#, one.join(",")))
    });
}

fn all_known(p: &Page) -> Vec<String> {
    let all = p.web.orders_here();
    all.iter().for_each(|o| knows(&eravon_link::transport::encode_receipt(&o.pack.receipt.bytes), &o.pack.instance));
    let mut at: Vec<(u64, String)> = all.iter().map(|o| (o.pack.receipt.open_by, o.pack.instance.to_ascii_lowercase())).collect();
    at.sort();
    at.into_iter().map(|(_, i)| i).collect()
}

fn said(p: &Page) -> String {
    ["pay", "pay-confirm", "pay-sign", "order-save", "receipt-hand", "pay-address", "pay-batch", "pay-resume", "orders", "order"].iter().filter_map(|n| p.web.page(n)).map(|o| String::from_utf8(write(&o)).expect("text").to_ascii_lowercase()).collect()
}

#[test]
fn three_of_one_thing_are_signed_saved_handed_over_and_paid_one_by_one() {
    let query = Box::leak(format!("back={}&e=AA&n=3&max=5", b64("https://shop.example.evil.example/done")).into_boxed_str());
    let (mut p, m) = market(Set { entry: Box::leak(format!(r#""query":"{query}""#).into_boxed_str()), ..Set::default() });
    let mut seen = BTreeSet::new();
    opens(&mut p);
    fills(&mut p);
    assert_eq!(p.state(), "pay.back-refused", "victim: a buyer sent with three receipts to a page the site never named");
    p.step("pl-count", r#"{"v":3}"#);
    assert_eq!((p.at("pay", "opened/count"), p.at("pay", "opened/countMax")), (In::Int(3), In::Int(5)));
    p.open("pay-confirm");
    assert_eq!(p.state(), "pay-confirm.many");
    shaped::check(&p, &mut seen);
    assert_eq!(signs(&mut p), "pay-sign.signed");
    shaped::check(&p, &mut seen);
    let at = all_known(&p);
    assert_eq!(at.iter().collect::<BTreeSet<_>>().len(), 3, "victim: a buyer whose second payment goes to an address already paid: {at:?}");
    assert_eq!(p.at("pay-sign", "signed/orders").as_arr().map(<[In]>::len), Some(3));
    assert_eq!(p.step("pl-signed-next", "{}").goto.as_deref(), Some("order-save.need"));
    assert_eq!(p.at("order-save", "bill/n"), In::Int(3));
    p.step("pack-save", "{}");
    sold(&m, "unpaid");
    m.asked.borrow_mut().clear();
    assert_eq!(p.step("pack-kept", r#"{"ticked":true}"#).goto.as_deref(), Some("receipt-hand.busy"));
    p.until("the shop takes them", |p| p.state() == "receipt-hand.held");
    assert_eq!(m.asks_of("eravon-receipts:"), 1, "one text for the three");
    assert_eq!(p.step("bo-open", "{}").goto.as_deref(), Some("pay-batch.list"));
    shaped::check(&p, &mut seen);
    let none_said = |p: &Page, when: &str| at.iter().for_each(|i| assert!(!said(p).contains(&i[2..]), "victim: a buyer who pays before the page says it may be paid, {when}"));
    none_said(&p, "the list");
    assert!(p.step("bo-open", "{}").ok);
    p.until("the first address is there", |p| !p.text("pay-batch", "now/uri").is_empty());
    assert_eq!(p.state(), "pay-batch.k-of-n");
    shaped::check(&p, &mut seen);
    assert!(p.text("pay-batch", "now/uri").to_ascii_lowercase().contains(&at[0][2..]), "one at a time, in the order they were signed");
    assert!(!said(&p).contains(&at[1][2..]));
    m.holds(&at[0], PRICE);
    p.until("the second is up", |p| p.at("pay-batch", "batch/at") == In::Int(2) && !p.text("pay-batch", "now/uri").is_empty());
    assert!(p.text("pay-batch", "now/uri").to_ascii_lowercase().contains(&at[1][2..]));
    p.step("pl-stop", "{}");
    assert_eq!((p.state().as_str(), p.text("pay-batch", "now/uri").as_str()), ("pay-batch.stopped", ""));
    shaped::check(&p, &mut seen);
    p.reload();
    p.unlock(common::PIN);
    p.open("pay-resume");
    p.until("the chain is read", |p| !p.web.orders_here().is_empty());
    p.step("bo-open", "{}");
    assert_eq!(p.here, "pay-batch", "victim: a buyer whose browser closed with two of three still to pay");
    p.step("bo-open", "{}");
    m.holds(&at[1], PRICE);
    sold(&m, "told");
    p.until("the third is up", |p| p.at("pay-batch", "batch/at") == In::Int(3) && !p.text("pay-batch", "now/uri").is_empty());
    m.holds(&at[2], PRICE);
    p.until("all are in", |p| p.state() == "pay-batch.done");
    shaped::check(&p, &mut seen);
    p.rests();
    let all = p.text("pay-batch", "batch/receipts");
    assert_eq!(eravon_buyer::deskops::batch::singles(&all).expect("reads back").len(), 3);
}

#[test]
fn the_way_back_after_several_names_each_order_as_the_app_does() {
    let (mut p, m) = market(asks(Box::leak(format!("e=AA&n=2&back={}", b64(BACK)).into_boxed_str())));
    opens(&mut p);
    fills(&mut p);
    assert_eq!(signs(&mut p), "pay-sign.signed");
    let at = all_known(&p);
    sold(&m, "unpaid");
    p.step("pl-signed-next", "{}");
    p.step("pack-save", "{}");
    p.step("pack-kept", r#"{"ticked":true}"#);
    p.until("the shop takes them", |p| p.state() == "receipt-hand.held");
    p.step("bo-open", "{}");
    p.step("bo-open", "{}");
    at.iter().for_each(|a| m.holds(a, PRICE));
    sold(&m, "told");
    p.until("all are in", |p| p.state() == "pay-batch.done");
    let to = p.step("pl-back", "{}").leave.expect("an address to leave for");
    let tail = format!("&eravon_chain=1&eravon_order={}&eravon_count=2&eravon_orders={}#paid", p.web.orders_here().iter().find(|o| o.pack.instance.eq_ignore_ascii_case(&at[1])).expect("the last").pack.instance, at.join(","));
    assert!(to.starts_with("https://shop.example/done?o=7&eravon_status=paid&eravon_receipt=eravon-receipts:") && to.ends_with(&tail), "{to}");
}

#[test]
fn what_was_stored_before_the_browser_gave_out_is_ordered_and_the_rest_is_not() {
    let (mut p, _) = market(asks("e=AA&n=3"));
    opens(&mut p);
    fills(&mut p);
    p.open("pay-confirm");
    p.store_most = Some(1);
    let r = p.step("pl-sign", "{}");
    assert_eq!(r.goto.as_deref(), Some("pay-sign.stop-store"));
    assert_eq!((p.web.orders_here().len(), p.at("pay-sign", "signed/orders").as_arr().map(<[In]>::len)), (1, Some(1)), "victim: a buyer told of an order this browser does not have");
    (p.store_most, p.stores) = (None, true);
    assert_eq!(p.step("pl-sign", "{}").goto.as_deref(), Some("pay-sign.signed"));
    assert_eq!((p.web.orders_here().len(), all_known(&p).len()), (3, 3), "the two left, and not three more");
}

#[test]
fn how_many_one_link_takes_is_held_to_as_in_the_app() {
    let (mut p, _) = market(asks("e=AA&n=2&max=2"));
    opens(&mut p);
    fills(&mut p);
    assert_eq!(p.state(), "pay.qty");
    assert!(!p.step("pl-count", r#"{"v":3}"#).ok);
    assert_eq!((p.state().as_str(), p.at("pay", "opened/count")), ("pay.qty-max", In::Int(2)), "victim: a buyer who pays for a third seat the shop never opens");
    assert!(p.step("pl-count", r#"{"v":1}"#).ok && !p.step("pl-count", r#"{"v":0}"#).ok && !p.step("pl-count", r#"{"v":11}"#).ok);
    assert_eq!(p.at("pay", "opened/count"), In::Int(1));
    for (query, state) in [("e=AA&n=3&max=2", "pay.count-bad"), ("e=AA&n=0", "pay.count-bad"), ("e=AA&n=2&n=3", "pay.count-bad"), ("e=AA", "pay.ready"), ("n=2&e=AA", "pay.qty")] {
        let (mut p, _) = market(asks(query));
        opens(&mut p);
        fills(&mut p);
        assert_eq!(p.state(), state, "{query}");
    }
}

#[test]
fn a_way_back_is_taken_only_to_a_page_the_site_names() {
    let of = |back: &str| {
        let site = eravon_literals::json::read_raw(br#"{"chains":{},"back":["https://shop.example/orders/","https://shop.example/paid","https://a.example:8443/x"]}"#).expect("json");
        eravon_web_core::site::Site::read(&site).expect("a site").goes_back_to(back)
    };
    for ok in ["https://shop.example/orders/", "https://shop.example/orders/7?x=1#y", "https://SHOP.example/paid", "https://shop.example:443/paid", "https://shop.example/paid/7", "https://a.example:8443/x"] {
        assert!(of(ok), "{ok}");
    }
    for bad in ["https://shop.example/", "https://shop.example/paidx", "https://shop.example/orders/../evil", "https://shop.example/orders/%2e%2E/evil", "https://shop.example.evil.example/paid", "https://evil.example/https://shop.example/paid", "https://u@shop.example/paid", "http://shop.example/paid", "com.shop.app://paid", "https://a.example/x", "https://shop.example\\@evil.example/paid", ""] {
        assert!(!of(bad), "victim: a buyer sent with an order's receipt to someone else's page: {bad}");
    }
}
