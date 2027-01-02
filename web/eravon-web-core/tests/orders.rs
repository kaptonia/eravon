mod common;
#[path = "../../../crates/eravon-buyer/tests/common/scenes.rs"]
mod scenes;
#[path = "common/shaped.rs"]
mod shaped;
#[path = "common/shop.rs"]
mod shop;
#[path = "../../../crates/eravon-buyer/tests/common/world.rs"]
mod world;

use common::{Page, PIN};
use eravon_literals::json::In;
use eravon_web_core::What;
use shop::*;
use std::collections::BTreeSet;

fn with_orders(which: &[&str]) -> (Page, Market) {
    let (mut p, m) = market(Set { scene: twisted("orders_found_by_the_key"), backed: false, ..Set::default() });
    for o in which {
        p.web.bring_order(m.fact(&format!("{o}.pack")).into_bytes());
        assert!(p.settle().ok);
    }
    p.export();
    p.passes(6_000);
    (p, m)
}

fn synced(p: &mut Page) {
    p.until("the orders are read", |p| ["done", "failed"].contains(&p.text("shell", "sync/state").as_str()));
}

fn cells(p: &Page, page: &str, at: &str, k: &str) -> Vec<String> {
    p.at(page, at).as_arr().unwrap_or_default().iter().map(|r| r.get(k).and_then(In::as_str).unwrap_or_default().to_string()).collect()
}

fn at_order(p: &mut Page, n: usize) -> String {
    p.open_with("order", &format!(r#"{{"n":{n}}}"#));
    p.passes(2_000);
    p.state()
}

#[test]
fn orders_kept_here_and_orders_found_on_the_chain_stand_in_one_list() {
    let (mut p, m) = with_orders(&["ended", "opened", "unpaid"]);
    p.open("orders");
    synced(&mut p);
    let mut says = cells(&p, "orders", "all", "say");
    says.sort();
    assert_eq!(says, ["已完成", "待付款", "待确认"]);
    assert_eq!((p.at("orders", "going"), p.at("orders", "done")), (In::Int(2), In::Int(1)));
    shaped::check(&p, &mut BTreeSet::new());
    let kinds: BTreeSet<String> = (0..3).map(|n| at_order(&mut p, n)).collect();
    assert_eq!(kinds, ["order.await-confirm", "order.completed", "order.pay-locked"].map(str::to_string).into());
    for n in 0..3 {
        p.open_with("order", &format!(r#"{{"n":{n}}}"#));
        let id = m.fact("unpaid.instance").to_ascii_lowercase();
        let page = String::from_utf8(eravon_literals::json::write(&p.web.page("order").expect("a page"))).expect("text").to_ascii_lowercase();
        assert!(!page.contains(&id) && !page.contains("ethereum:"), "victim: a buyer who pays an order of which nothing is saved");
    }
    let (mut p, m) = with_orders(&["unpaid"]);
    p.open("orders");
    synced(&mut p);
    let all = cells(&p, "orders", "all", "instance");
    assert_eq!(all.len(), 3);
    let read_only = p.at("orders", "all").as_arr().expect("orders").iter().filter(|r| r.get("readOnly") == Some(&In::Bool(true))).count();
    assert_eq!(read_only, 2, "victim: one who brought the words alone and is told of no order that holds his money");
    let n = all.iter().position(|i| *i == m.fact("opened.instance").to_ascii_lowercase()).expect("it is found");
    let at = p.at("orders", "all").as_arr().expect("orders")[n].get("instance").and_then(In::as_str).expect("it").to_string();
    assert_eq!(p.step("bo-open", &format!(r#"{{"instance":"{at}"}}"#)).goto.as_deref(), Some("order.read-only"));
}

#[test]
fn the_pages_under_an_order_say_who_judges_and_what_was_agreed() {
    let (mut p, _) = with_orders(&["opened"]);
    p.open("orders");
    synced(&mut p);
    p.open("order-judge");
    p.until("the judge is read", |p| p.state() != "order-judge.loading");
    p.passes(5_000);
    assert_eq!(p.state(), "order-judge.ready");
    shaped::check(&p, &mut BTreeSet::new());
    assert!(!p.text("order-judge", "open/inner/law/text").is_empty() && !p.text("order-judge", "open/inner/quotes/lapse/v").is_empty(), "victim: a buyer who cannot read the covenant his case is ruled by");
    p.open("order");
    assert_eq!(p.step("lapse-open", "{}").goto.as_deref(), Some("order-lapse.ready"));
    shaped::check(&p, &mut BTreeSet::new());
    p.open("order");
    p.step("bo-history", "{}");
    p.until("the seller is read", |p| p.state() != "order-history.loading");
    assert_eq!(p.state(), "order-history.ready");
    shaped::check(&p, &mut BTreeSet::new());
    p.open("order-docs");
    assert_eq!(p.state(), "order-docs.ready");
    assert!(!p.text("order-docs", "open/inner/terms/text").is_empty());
    p.step("case-docs", r#"{"tab":"3"}"#);
    assert_eq!(p.at("order-docs", "open/inner/tab"), In::Int(3));
}

#[test]
fn a_list_read_from_too_few_nodes_says_so_and_keeps_what_it_had() {
    let (mut p, m) = with_orders(&["ended", "opened", "unpaid"]);
    p.open("home");
    synced(&mut p);
    assert_eq!(p.state(), "home.ready");
    let had = cells(&p, "home", "orders", "say");
    m.now_is("orders_no_node_reads");
    p.passes(61_000);
    p.until("it is read again", |p| p.text("shell", "sync/state") == "failed");
    assert_eq!(p.state(), "home.sync-fail");
    assert_eq!(cells(&p, "home", "orders", "say"), had, "victim: one whose orders vanish when the network does");
    shaped::check(&p, &mut BTreeSet::new());
    p.open("orders");
    assert_eq!(p.state(), "orders.scan-fail");
    shaped::check(&p, &mut BTreeSet::new());
    m.now_is("orders_found_by_the_key");
    p.step("web-scan", "{}");
    p.until("it is read", |p| p.text("shell", "sync/state") == "done");
    assert_eq!(p.state(), "orders.active");
    let (mut p, _) = market(Set { scene: twisted("orders_no_node_reads"), ..Set::default() });
    p.open("orders");
    synced(&mut p);
    assert_eq!(p.state(), "orders.fail", "victim: one told there are no orders when nothing was read");
    shaped::check(&p, &mut BTreeSet::new());
}

#[test]
fn orders_are_searched_and_picked_by_day() {
    let (mut p, _) = with_orders(&["ended", "opened", "unpaid"]);
    p.open("orders");
    synced(&mut p);
    let name = cells(&p, "orders", "all", "name")[0].clone();
    p.step("bo-search", &format!(r#"{{"q":"{name}"}}"#));
    assert_eq!(p.state(), "orders.query");
    p.step("bo-search", r#"{"q":"nothing is called this"}"#);
    assert_eq!((p.state().as_str(), cells(&p, "orders", "all", "name").len()), ("orders.query-none", 0));
    p.step("bo-search", r#"{"q":"","from":"2020-01-01","to":"2020-02-01"}"#);
    assert_eq!((p.state().as_str(), cells(&p, "orders", "all", "name").len()), ("orders.ranged", 0));
    assert!(!p.step("bo-search", r#"{"from":"2020-02-01","to":"2020-01-01"}"#).ok);
    assert_eq!(p.state(), "orders.search-bad");
    shaped::check(&p, &mut BTreeSet::new());
    p.step("bo-search", r#"{"q":"","from":"","to":""}"#);
    p.step("bo-list-tab", r#"{"v":"done","q":""}"#);
    assert_eq!(p.state(), "orders.done");
}

#[test]
fn an_order_file_is_brought_in_only_by_the_one_who_signed_it() {
    let (mut p, m) = with_orders(&[]);
    p.open("order-import");
    let pack = m.fact("opened.pack");
    for (bytes, state) in [(b"no order".to_vec(), "fail-file"), (pack.replace("\"chainId\":1,", "\"chainId\":137,").into_bytes(), "fail-file"), (pack.clone().into_bytes(), "done")] {
        let f = p.pick("order.eravon", &bytes);
        assert_eq!(p.step("pl-file", &format!(r#"{{"name":"order.eravon","size":1,{f}}}"#)).goto.as_deref(), Some("order-import.picked"));
        shaped::check(&p, &mut BTreeSet::new());
        p.step("pl-import", "{}");
        assert_eq!(p.state(), format!("order-import.{state}"));
        shaped::check(&p, &mut BTreeSet::new());
    }
    assert_eq!(p.web.orders_here().len(), 1);
    let mut q = Page::known();
    q.open("order-import");
    let f = q.pick("order.eravon", pack.as_bytes());
    q.step("pl-file", &format!(r#"{{"name":"order.eravon","size":1,{f}}}"#));
    assert_eq!(q.step("pl-import", "{}").goto.as_deref(), Some("order-import.fail-foreign"));
    assert!(q.web.orders_here().is_empty());
}

#[test]
fn what_the_chain_says_of_a_case_reaches_its_messages_and_its_address() {
    let (mut p, _) = with_orders(&["opened"]);
    p.open("set-stations");
    p.step("set-messages", r#"{"on":true}"#);
    p.until("the case is known", |p| {
        let h = p.web.house().expect("open");
        h.bought().first().is_some_and(|b| h.case(&b.at.case).is_some())
    });
    let h = p.web.house().expect("open");
    let c = h.case(&h.bought()[0].at.case).expect("a case");
    assert!(c.members.judge_accepted() && c.phase == 2 && c.opened.is_some(), "victim: a buyer whose address never goes and who is told the judge has not answered");
    p.open("chat");
    assert_ne!(p.state(), "chat.fail-chain-unread");
    assert_eq!(p.open("order-ship"), "order-ship.not-sent");
    shaped::check(&p, &mut BTreeSet::new());
}

fn told(p: &Page) -> Vec<String> {
    let all = p.at("chat", "shown/list/messages");
    let last = all.as_arr().and_then(|m| m.last().cloned()).expect("a message");
    last.get("delivery").and_then(|d| d.get("to")).and_then(In::as_arr).expect("whom it goes to").iter().map(|d| d.get("state").and_then(In::as_str).expect("a state").to_string()).collect()
}

fn reads(m: &Market) -> usize {
    m.asked.borrow().iter().filter(|(u, _)| u.starts_with("https://n")).count()
}

#[test]
fn a_message_goes_out_as_soon_as_it_is_sent_and_reads_the_chain_once() {
    let (mut p, m) = with_orders(&["opened"]);
    p.open("chat");
    p.step("set-messages", r#"{"on":true}"#);
    p.lives(3_000);
    assert_ne!(p.state(), "chat.fail-chain-unread", "victim: one who turned messages on and reads that the chain cannot be read");
    for text in ["the first", "the second"] {
        p.lives(7_000);
        let before = reads(&m);
        assert!(p.step("msg-send", &format!(r#"{{"hidden":false,"text":"{text}"}}"#)).ok);
        p.lives(3_000);
        let to = told(&p);
        assert!(!to.is_empty() && to.iter().all(|s| s != "sending"), "victim: a buyer whose words stay on the way for ever: {to:?}");
        let once = reads(&m);
        assert!(once > before);
        p.lives(9_000);
        assert_eq!(reads(&m), once, "victim: one whose nodes are asked over and over for one message");
    }
}

#[test]
fn a_message_goes_out_when_the_chain_was_read_and_not_when_something_else_wakes_the_page() {
    let (mut p, _) = with_orders(&["opened"]);
    p.lines_stand = true;
    p.open("chat");
    p.step("set-messages", r#"{"on":true}"#);
    p.lives(30_000);
    p.silent = Some("https://n2");
    let said = |p: &Page| p.asked.iter().filter(|a| matches!(&a.what, What::Say { text, .. } if text.starts_with("[\"EVENT\"") && text.contains("\"kind\":1059"))).count();
    let before = said(&p);
    assert!(p.step("msg-send", r#"{"hidden":false,"text":"at once"}"#).ok);
    p.lives(1_000);
    assert!(said(&p) > before, "victim: a buyer who sends and closes the page, whose words were still waiting for a pulse three quarters of a minute away");
}

#[test]
fn a_node_that_was_down_is_asked_again_when_its_owner_says_so() {
    let (mut p, m) = with_orders(&["opened"]);
    let net = p.net.take().expect("a net");
    let net = std::rc::Rc::new(std::cell::RefCell::new(net));
    let up = std::rc::Rc::new(std::cell::Cell::new(false));
    let (n2, u2) = (net.clone(), up.clone());
    p.net = Some(Box::new(move |url, body| if u2.get() { (n2.borrow_mut())(url, body) } else { (2, 0, Vec::new()) }));
    p.open("chat");
    p.step("set-messages", r#"{"on":true}"#);
    p.passes(9_000);
    assert_eq!(p.state(), "chat.fail-chain-unread");
    up.set(true);
    let before = reads(&m);
    p.step("msg-list", "{}");
    p.passes(3_000);
    assert!(reads(&m) > before && p.state() != "chat.fail-chain-unread", "victim: one who presses to try again and nothing is asked");
}

#[test]
fn receiving_is_closed_and_opened_again_for_one_order() {
    let (mut p, _) = with_orders(&["opened"]);
    p.open("chat");
    p.step("set-messages", r#"{"on":true}"#);
    p.passes(9_000);
    for (on, closed) in [(false, true), (true, false)] {
        p.open("chat");
        let r = p.step("msg-receiving", &format!(r#"{{"on":{on}}}"#));
        assert!(r.ok, "victim: a buyer who wants no more messages on an order and is told each time to try again: {r:?}");
        assert_eq!(p.state() == "chat.closed", closed);
        p.passes(9_000);
    }
}

#[test]
fn receipts_kept_by_the_shop_come_back_to_one_who_has_only_the_words() {
    let (mut p, m) = market(Set { scene: twisted("orders_found_by_the_key"), backed: false, ..Set::default() });
    let pack = eravon_link::pack::pack(m.fact("opened.pack").as_bytes()).expect("a pack");
    let receipt = eravon_link::transport::encode_receipt(&pack.receipt.bytes);
    let (r2, at) = (receipt.clone(), pack.instance.clone());
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let s2 = seen.clone();
    m.answers(move |url, q| {
        s2.borrow_mut().push((url.to_string(), world::text(q)));
        if url.ends_with("/challenge") {
            return (200, format!(r#"{{"nonce":"{}","expires":1800000000}}"#, "ab".repeat(16)));
        }
        let more = q.get("after").is_none();
        (200, format!(r#"{{"receipts":[{{"chain":1,"order":"{at}","receipt":"{r2}","state":"told"}}],"more":{more},"after":"x"}}"#))
    });
    p.open_with("restore-scan", r#"{"flow":"words"}"#);
    p.step("FetchReceipts", "{}");
    p.until("the receipts came", |p| p.web.orders_here().len() == 1);
    p.until("and it ends", |p| p.state() == "restore-scan.done");
    shaped::check(&p, &mut BTreeSet::new());
    assert_eq!(p.at("restore-scan", "scan/viewOnly"), In::Int(1), "the one the shop does not hold is still to come from a file");
    let asked = seen.borrow().clone();
    assert_eq!(asked.iter().map(|(u, _)| u.rsplit('/').next().unwrap_or_default().to_string()).collect::<Vec<_>>(), ["challenge", "fetch", "fetch"]);
    let q = eravon_literals::json::read(asked[1].1.as_bytes()).expect("json");
    let sig = q.get("sig").and_then(In::as_str).expect("signed").to_string();
    let text = eravon_web_core::restore::text_to_sign("shop.example", &m.fact("buyer"), &"ab".repeat(16), 1_800_000_000);
    let key = eravon_web_core::safe::buyer_of(&eravon_galeed::words::entropy(common::STRANGER).expect("words")).expect("a buyer");
    assert_eq!(Some(sig), eravon_web_core::restore::signed_text(&key.key, &text));
    let (a, b) = (order(&p).pack, pack);
    assert_eq!((a.case_id.as_str(), a.instance.as_str(), a.receipt.bytes == b.receipt.bytes, a.listing.bytes == b.listing.bytes), (b.case_id.as_str(), b.instance.as_str(), true, true));
}

#[test]
fn where_the_orders_found_came_from_is_said_for_each_chain() {
    for (scene, from) in [("orders_found_by_the_key", "nodes"), ("an_index_down_falls_to_nodes", "index")] {
        let (mut p, _) = market(Set { scene: twisted(scene), ..Set::default() });
        p.open_with("restore-scan", r#"{"flow":"words"}"#);
        assert_eq!(p.at("restore-scan", "scan/chains").as_arr().and_then(|a| a.first()).and_then(|c| c.get("from")).cloned(), Some(In::Str(from.into())), "victim: a buyer told that several sources agree when one index answered");
    }
}

#[test]
fn a_shop_that_gives_nothing_back_is_named_and_the_orders_stay_to_look_at() {
    for (status, body) in [(500u16, "no"), (200, r#"{"nonce":"12","expires":1}"#)] {
        let (mut p, m) = market(Set { scene: twisted("orders_found_by_the_key"), backed: false, ..Set::default() });
        m.answers(move |_, _| (status, body.to_string()));
        p.open_with("restore-scan", r#"{"flow":"words"}"#);
        p.until("it is over", |p| p.state() == "restore-scan.receipts-fail");
        shaped::check(&p, &mut BTreeSet::new());
        assert_eq!((p.at("restore-scan", "scan/found"), p.at("restore-scan", "scan/viewOnly")), (In::Int(2), In::Int(2)));
    }
}

#[test]
fn a_node_of_ones_own_is_tried_before_it_is_kept() {
    let (mut p, _) = market(Set { scene: twisted("a_judges_link_passes"), ..Set::default() });
    p.open("set-network");
    p.until("the balances are read", |p| p.state() != "set-network.loading");
    shaped::check(&p, &mut BTreeSet::new());
    p.open_with("set-node-add", r#"{"chain":1}"#);
    for (url, state) in [("a b", "space"), ("http://a.example", "bad-url"), ("https://n0.example/a", "dup")] {
        p.step("node-test", &format!(r#"{{"url":"{url}","chainId":1}}"#));
        assert_eq!(p.state(), format!("set-node-add.{state}"));
        assert!(!p.step("SetEndpoints", &format!(r#"{{"chainId":1,"add":"{url}"}}"#)).ok);
        shaped::check(&p, &mut BTreeSet::new());
    }
    let inner = p.net.take().expect("a net");
    let inner = std::cell::RefCell::new(inner);
    p.net = Some(Box::new(move |url, body| {
        let q = String::from_utf8_lossy(body).into_owned();
        let said = |r: &str| (0, 200, format!(r#"{{"id":1,"jsonrpc":"2.0","result":"{r}"}}"#).into_bytes());
        match url {
            "https://other.example" => said("0x89"),
            "https://gone.example" => (2, 0, Vec::new()),
            "https://slow.example" => (1, 0, Vec::new()),
            "https://mine.example" if q.contains("eth_chainId") => said("0x1"),
            "https://mine.example" => said("0x1945bf9"),
            _ => (inner.borrow_mut())(url, body),
        }
    }));
    for (url, state) in [("https://other.example", "other-chain"), ("https://gone.example", "unreachable"), ("https://slow.example", "timeout"), ("https://mine.example", "ok")] {
        p.step("node-test", &format!(r#"{{"url":"{url}","chainId":1}}"#));
        p.until("it is tried", |p| p.state() != "set-node-add.testing");
        assert_eq!(p.state(), format!("set-node-add.{state}"));
        shaped::check(&p, &mut BTreeSet::new());
    }
    p.step("SetEndpoints", r#"{"chainId":1,"add":"https://mine.example"}"#);
    p.reload();
    p.unlock(PIN);
    p.open("set-network");
    let rows = |p: &Page| cells(p, "set-network", "homeChains", "name").len() + p.at("set-network", "homeChains").as_arr().expect("chains")[0].get("nodeRows").and_then(In::as_arr).expect("rows").len();
    assert_eq!(rows(&p), 5);
    p.step("node-test", r#"{"chainId":1,"url":"https://mine.example"}"#);
    p.step("SetEndpoints", r#"{"chainId":1,"remove":"https://mine.example"}"#);
    assert_eq!(rows(&p), 4);
    for (typed, ok) in [("x", false), ("0", true), ("90", true)] {
        assert_eq!(p.step("SetRefreshEvery", &format!(r#"{{"secs":"{typed}"}}"#)).ok, ok, "{typed}");
    }
    assert_eq!(p.at("set-network", "settings/refreshEvery"), In::Int(90));
    p.open("key-balance");
    p.until("it is read", |p| p.state() != "key-balance.loading");
    assert_eq!(p.state(), "key-balance.ok");
    shaped::check(&p, &mut BTreeSet::new());
}

#[test]
fn a_zone_is_kept_and_a_time_says_it() {
    let (mut p, _) = market(Set::default());
    p.open("set-display");
    assert_eq!(p.state(), "set-display.normal");
    p.step("SetZone", r#"{"zone":"utc"}"#);
    assert_eq!((p.state().as_str(), p.text("set-display", "settings/zone").as_str()), ("set-display.utc", "utc"));
    p.reload();
    p.unlock(PIN);
    assert_eq!(p.open("set-display"), "set-display.utc");
}

#[test]
fn an_order_whose_receipt_just_came_has_its_keys_at_once() {
    let (mut p, m) = market(Set { scene: twisted("orders_found_by_the_key"), ..Set::default() });
    let pack = eravon_link::pack::pack(m.fact("opened.pack").as_bytes()).expect("a pack");
    let (receipt, at) = (eravon_link::transport::encode_receipt(&pack.receipt.bytes), pack.instance.clone());
    m.answers(move |url, _| {
        if url.ends_with("/challenge") {
            return (200, format!(r#"{{"nonce":"{}","expires":1800000000}}"#, "ab".repeat(16)));
        }
        (200, format!(r#"{{"receipts":[{{"chain":1,"order":"{at}","receipt":"{receipt}","state":"told"}}],"more":false}}"#))
    });
    p.open("orders");
    p.until("they are found", |p| p.state() == "orders.active" && p.at("orders", "all").as_arr().is_some_and(|a| a.len() == 2));
    p.step("bo-open", &format!(r#"{{"instance":"{}"}}"#, pack.instance.to_ascii_lowercase()));
    assert_eq!(p.state(), "order.read-only");
    assert!(p.step("web-receipt-fetch", "{}").ok);
    assert_ne!(p.state(), "order.read-only");
    assert!(p.at("order", "open/card/main").as_arr().is_some_and(|a| !a.is_empty()), "victim: one who takes an order over from his agent, fetches its receipt and has nothing to press: {}", p.state());
    shaped::check(&p, &mut BTreeSet::new());
}
