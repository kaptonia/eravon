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
use eravon_web_core::say::{say, Lang, Word};
use shop::*;
use std::collections::BTreeSet;

const PAGES: [&str; 29] = [
    "shell", "vault", "pay", "pay-verify", "pay-cand", "pay-terms", "pay-doc", "pay-lapse", "pay-history", "pay-payout", "pay-confirm", "pay-sign", "order-save", "receipt-hand", "pay-address", "pay-arrived", "pay-resume",
    "home", "alerts", "acts", "act-sheet", "orders", "order", "order-no", "order-judge", "order-docs", "order-history", "order-lapse", "order-ship",
];

fn all_said(p: &Page) -> String {
    PAGES.iter().filter_map(|n| p.web.page(n)).map(|o| String::from_utf8(write(&o)).expect("text").to_ascii_lowercase()).collect::<Vec<_>>().join("\n")
}

fn names_no_address(p: &Page, when: &str) {
    let at = order(p).pack.instance.to_ascii_lowercase();
    let said = all_said(p);
    for bad in [at.as_str(), &at[2..], "ethereum:"] {
        let i = said.find(bad);
        assert!(i.is_none(), "victim: a buyer who pays an address no one should pay, {when}: {bad} in {}", &said[i.unwrap_or(0).saturating_sub(160)..(i.unwrap_or(0) + 60).min(said.len())]);
    }
}

fn looked_over(p: &mut Page, seen: &mut BTreeSet<String>, when: &str) {
    let (here, args) = (p.here.clone(), p.args.clone());
    for s in ["orders", "home", "alerts", "pay", "pay-confirm", "pay-sign", "order-save", "receipt-hand", "pay-resume", "order", "order-no", "order-docs"] {
        p.open(s);
        shaped::check(p, seen);
    }
    names_no_address(p, when);
    p.open_with(&here, &args);
}

#[test]
fn a_link_is_opened_checked_signed_saved_handed_over_and_paid() {
    let mut seen = BTreeSet::new();
    let (mut p, m) = market(Set::default());
    m.told("unpaid", true);
    assert_eq!(opens(&mut p), "pay.payout-empty");
    for s in ["pay-verify", "pay-cand", "pay-terms", "pay-doc", "pay-lapse", "pay-payout", "pay-confirm"] {
        p.open(s);
        shaped::check(&p, &mut seen);
    }
    p.open("pay");
    for (typed, state) in [("", "pay.payout-empty"), ("0x12", "pay.payout-bad"), (&*p.text("vault", "anchor"), "pay.payout-bad"), (PAYOUT, "pay.ready")] {
        p.step("pl-payout", &format!(r#"{{"a":"{typed}"}}"#));
        assert_eq!(p.state(), state, "{typed}");
        shaped::check(&p, &mut seen);
    }
    assert_eq!(signs(&mut p), "pay-sign.signed");
    looked_over(&mut p, &mut seen, "signed and no file saved");
    assert_eq!(p.step("pl-signed-next", "{}").goto.as_deref(), Some("order-save.need"));
    shaped::check(&p, &mut seen);
    let o = order(&p);
    knows(&eravon_link::transport::encode_receipt(&o.pack.receipt.bytes), &o.pack.instance);
    assert_eq!(p.step("pack-kept", r#"{"ticked":true}"#).goto.as_deref(), Some("order-save.need"), "victim: a buyer who pays with nothing saved and loses the browser");
    p.takes = false;
    assert_eq!(p.step("pack-save", "{}").goto.as_deref(), Some("order-save.fail"));
    p.takes = true;
    assert_eq!(p.step("pack-save", "{}").goto.as_deref(), Some("order-save.saved"));
    assert_eq!(p.step("pack-kept", r#"{"ticked":false}"#).goto.as_deref(), Some("order-save.unticked"));
    looked_over(&mut p, &mut seen, "a file saved and nothing ticked");
    p.open("order-save");
    m.shop.take();
    assert_eq!(p.step("pack-kept", r#"{"ticked":true}"#).goto.as_deref(), Some("receipt-hand.busy"));
    looked_over(&mut p, &mut seen, "the receipt not taken");
    m.told("unpaid", true);
    p.open("receipt-hand");
    p.until("the platform answers", |p| p.state() == "receipt-hand.held");
    shaped::check(&p, &mut seen);
    p.step("bo-open", "{}");
    if p.state() == "pay-address.reading" {
        assert!(p.text("pay-address", "instance").is_empty() && p.text("pay-address", "budget/uri").is_empty(), "before the chain said it may be paid");
    }
    p.until("the address is shown", |p| p.state() != "pay-address.reading");
    assert_eq!(p.state(), "pay-address.wait");
    shaped::check(&p, &mut seen);
    assert_eq!(p.text("pay-address", "instance"), o.pack.instance.to_ascii_lowercase());
    assert!(p.text("pay-address", "budget/uri").starts_with("ethereum:"));
    m.holds(&o.pack.instance, 5_000_000_000_000_000_000);
    p.until("a part is there", |p| p.state() == "pay-address.part");
    shaped::check(&p, &mut seen);
    m.told("told", true);
    m.holds(&o.pack.instance, 17_000_000_000_000_000_000);
    p.until("all of it is there", |p| p.here == "pay-arrived");
    assert_eq!(p.state(), "pay-arrived.over");
    shaped::check(&p, &mut seen);
    p.until("the platform is told by itself", |p| p.text("pay-arrived", "gate/receipt/state") == "told");
    p.reload();
    p.unlock(common::PIN);
    p.open("home");
    p.until("the orders are read again", |p| p.text("shell", "sync/state") == "done");
    assert_eq!(p.at("home", "orders").as_arr().map(<[In]>::len), Some(1));
    assert_eq!(p.at("home", "orders").as_arr().expect("orders")[0].get("say").and_then(In::as_str), Some("待开案"));
}

#[test]
fn what_the_platform_answers_opens_the_way_or_does_not() {
    let (mut p, m) = market(Set::default());
    m.told("unpaid", true);
    opens(&mut p);
    fills(&mut p);
    signs(&mut p);
    assert_eq!(saves(&mut p), "receipt-hand.busy");
    let o = order(&p);
    let said = |state: &str, kept: bool, at: &str| format!(r#"{{"orders":[{{"order":"{at}","state":"{state}","got":"0","kept":{kept}}}]}}"#);
    let at = o.pack.instance.to_ascii_lowercase();
    let other = format!("0x{}", "9".repeat(40));
    let err = |c: &str| format!(r#"{{"error":{{"code":"{c}","message":"x"}}}}"#);
    for (status, body, state, asks) in [
        (200, said("unpaid", false, &at), "noshop", 1),
        (200, said("lapsed", false, &at), "lapsed", 1),
        (200, said("unpaid", true, &other), "bad", 1),
        (200, "no json".to_string(), "bad", 1),
        (400, err("E_FORM"), "bad", 1),
        (404, err("E_NOT_FOUND"), "noshop", 1),
        (429, err("E_RATE"), "fail", 5),
        (500, err("E_SERVER"), "fail", 5),
        (200, said("unpaid", true, &at), "held", 1),
    ] {
        let was = m.asks_of("eravon-receipt");
        let b = body.clone();
        m.answers(move |_, _| (status, b.clone()));
        p.open("receipt-hand");
        p.step("receipt-hand", "{}");
        p.until("it answers", |p| !["receipt-hand.busy", "receipt-hand.retry", "receipt-hand.unread"].contains(&p.state().as_str()));
        assert_eq!(p.state(), format!("receipt-hand.{state}"), "{status} {body}");
        assert_eq!(m.asks_of("eravon-receipt") - was, asks, "{status} {body}");
        assert_eq!(p.at("receipt-hand", "receipt/checked"), In::Bool(state == "noshop" && status == 200));
        names_no_address(&p, state);
        if ["lapsed", "bad"].contains(&state) {
            assert!(!p.step("bo-open", "{}").ok, "{state}");
            names_no_address(&p, state);
        }
    }
    assert_eq!(p.step("bo-open", "{}").goto.as_deref(), Some("pay-address.reading"));
    m.told("told", true);
    p.open("receipt-hand");
    p.step("receipt-hand", "{}");
    p.until("the platform says it is paid", |p| p.state() == "receipt-hand.told");
    p.step("bo-open", "{}");
    p.until("and the chain that it is not", |p| p.here == "pay-address");
    assert_eq!(p.state(), "pay-address.wait", "victim: a buyer told he paid on the word of a shop, whose order nobody opens");
    for (state, here) in [("late", "order"), ("refunded", "order"), ("opened", "order")] {
        m.told(state, true);
        p.open("receipt-hand");
        p.step("receipt-hand", "{}");
        p.until("it leads to the order", |p| p.here == here);
    }
}

#[test]
fn a_shop_that_cannot_be_reached_lets_the_receipt_be_copied() {
    for receipts in [true, false] {
        let (mut p, m) = market(Set { receipts, ..Set::default() });
        opens(&mut p);
        fills(&mut p);
        signs(&mut p);
        saves(&mut p);
        p.until("it gives up", |p| ["receipt-hand.fail", "receipt-hand.noshop"].contains(&p.state().as_str()));
        assert_eq!((p.state().as_str(), m.asks_of("eravon-receipt")), if receipts { ("receipt-hand.fail", 5) } else { ("receipt-hand.noshop", 0) });
        names_no_address(&p, "no shop");
        assert!(p.text("receipt-hand", "receipt/text").starts_with("eravon-receipt:"));
        assert_eq!(p.step("bo-open", "{}").goto.as_deref(), Some("pay-address.reading"));
        p.reload();
        p.unlock(common::PIN);
        assert_eq!(p.open("pay-resume"), "pay-resume.again", "victim: a buyer who copied it, came back, and is asked for it again");
    }
}

#[test]
fn what_stops_a_signature_has_its_own_name_and_signs_nothing() {
    for (now, state) in [("a_revoked_listing_is_refused", "pay-sign.stop-revoked"), ("a_link_signed_by_a_key_since_changed", "pay-sign.stop-refused"), ("no_node_answers", "pay-sign.stop-unread"), ("nothing_is_heard_from_any_node", "pay-sign.stop-unread")] {
        let (mut p, m) = market(Set::default());
        opens(&mut p);
        fills(&mut p);
        m.now_is(now);
        p.passes(200_000);
        assert_eq!(signs(&mut p), state, "{now}: {}", p.text("pay-sign", "signed/raw"));
        assert!(p.web.orders_here().is_empty(), "{now}");
        assert!(!p.text("pay-sign", "signed/raw").is_empty());
    }
    let (mut p, _) = market(Set { trading: false, ..Set::default() });
    opens(&mut p);
    assert_eq!(p.state(), "pay.trading-off");
    fills(&mut p);
    assert_eq!(signs(&mut p), "pay.trading-off");
    assert!(p.web.orders_here().is_empty(), "victim: a buyer who pays a shop that stopped taking orders");
    let (mut p, _) = market(Set { backed: false, ..Set::default() });
    opens(&mut p);
    fills(&mut p);
    assert_eq!(signs(&mut p), "backup-file");
    assert!(p.web.orders_here().is_empty(), "victim: a buyer whose order is in no file");
    let (mut p, _) = market(Set::default());
    opens(&mut p);
    fills(&mut p);
    p.stores = false;
    assert_eq!(signs(&mut p), "pay-sign.stop-store");
    assert!(p.web.orders_here().is_empty());
}

#[test]
fn a_link_that_does_not_pass_names_why_and_takes_no_order() {
    for (now, link, state, step) in [
        ("a_revoked_listing_is_refused", "plain", "pay.blocked", Word::PlStepRevoked),
        ("a_listing_another_put_up", "plain", "pay.blocked", Word::PlStepPlace),
        ("a_deposit_short", "plain", "pay.blocked", Word::PlSellerDeposit),
        ("a_judge_who_paused", "paused", "pay.blocked", Word::PlStepJudges),
        ("a_stale_price", "stale", "pay.blocked", Word::PlStepPrice),
    ] {
        let (mut p, _) = market(Set { scene: twisted(now), link, ..Set::default() });
        assert_eq!(opens(&mut p), state, "{now}");
        let steps = p.at("pay", "opened/steps");
        let bad: Vec<&str> = steps.as_arr().expect("steps").iter().filter(|s| s.get("pass") == Some(&In::Bool(false))).filter_map(|s| s.get("title").and_then(In::as_str)).collect();
        assert!(bad.contains(&say(step, Lang::Zh)), "{now}: {bad:?}");
        fills(&mut p);
        assert!(!p.step("pl-sign", "{}").ok);
        p.open("pay-confirm");
        assert!(!p.step("pl-sign", "{}").ok);
        assert!(p.web.orders_here().is_empty(), "{now}");
        shaped::check(&p, &mut BTreeSet::new());
    }
    for (now, state) in [("no_node_answers", "entry.fail-down"), ("nothing_is_heard_from_any_node", "entry.fail-down")] {
        let (mut p, _) = market(Set { scene: twisted(now), ..Set::default() });
        assert_eq!(opens(&mut p), state);
        shaped::check(&p, &mut BTreeSet::new());
    }
}

fn to_pay(set: Set) -> (Page, Market) {
    let (mut p, m) = market(set);
    m.told("unpaid", true);
    opens(&mut p);
    fills(&mut p);
    signs(&mut p);
    saves(&mut p);
    p.until("held", |p| p.state() == "receipt-hand.held");
    (p, m)
}

fn purses(p: &Page) -> usize {
    p.asked.iter().filter(|a| matches!(a.what, eravon_web_core::What::Purse { .. })).count()
}

#[test]
fn a_wallet_that_did_not_answer_is_not_asked_to_pay_again_until_the_chain_says_it_did_not() {
    let (mut p, m) = to_pay(Set::default());
    assert!(p.raw("PurseSaid", r#"{"args":{"here":true,"whole":[1]}}"#).ok);
    p.step("bo-open", "{}");
    p.until("it may be paid", |p| p.state() == "pay-address.injected");
    shaped::check(&p, &mut BTreeSet::new());
    p.store_most = Some(0);
    p.step("wallet-injected", "{}");
    p.passes(2_000);
    assert_eq!(purses(&p), 0, "victim: a buyer whose wallet was asked and whose page does not know it");
    (p.store_most, p.stores) = (None, true);
    p.step("wallet-injected", "{}");
    p.passes(2_000);
    assert_eq!((purses(&p), p.text("pay-address", "purse")), (1, "silent".to_string()));
    for _ in 0..5 {
        assert!(!p.step("wallet-injected", "{}").ok);
        p.passes(3_000);
    }
    assert_eq!(purses(&p), 1, "victim: a buyer who lost the line, pressed again and paid twice");
    let net = p.net.take();
    p.reload();
    p.net = net;
    p.unlock(common::PIN);
    p.raw("PurseSaid", r#"{"args":{"here":true,"whole":[1]}}"#);
    p.open("pay-address");
    p.until("it is read anew", |p| p.state() == "pay-address.injected");
    p.step("wallet-injected", "{}");
    p.passes(1_000);
    assert_eq!(purses(&p), 1, "victim: the same buyer after he closed the page and came back");
    let o = order(&p);
    m.holds(&o.pack.instance, 5);
    p.passes(70_000);
    p.step("wallet-injected", "{}");
    p.passes(2_000);
    assert_eq!(purses(&p), 1, "a part has come since it was asked: it may be the rest is on its way");
    m.holds(&o.pack.instance, 0);
    p.passes(70_000);
    p.step("wallet-injected", "{}");
    p.passes(2_000);
    assert_eq!(purses(&p), 2, "nothing came and nothing is known of it: it may be asked again");
}

#[test]
fn an_order_that_may_not_be_paid_shows_no_address() {
    for (now, state) in [("a_revoked_listing_is_refused", "revoked-empty"), ("a_deposit_short", "deposit-short"), ("an_allowance_short", "deposit-short"), ("no_node_answers", "unread"), ("one_node_alone_reads_and_says_so", "unread"), ("a_link_signed_by_a_key_since_changed", "shut")] {
        let (mut p, m) = to_pay(Set::default());
        m.now_is(now);
        p.passes(1_000);
        p.step("bo-open", "{}");
        p.until("it is told", |p| p.state() != "pay-address.reading");
        assert_eq!(p.state(), format!("pay-address.{state}"), "{now}");
        names_no_address(&p, now);
        shaped::check(&p, &mut BTreeSet::new());
        if ["revoked-empty", "deposit-short"].contains(&state) {
            p.passes(61_000);
            p.open("order");
            p.step("refresh", "{}");
            p.until("the order is read", |p| ["done", "failed"].contains(&p.text("shell", "sync/state").as_str()));
            names_no_address(&p, now);
            shaped::check(&p, &mut BTreeSet::new());
        }
    }
    let (mut p, m) = to_pay(Set::default());
    p.step("bo-open", "{}");
    p.until("it may be paid", |p| p.state() == "pay-address.wait");
    m.now_is("no_node_answers");
    p.until("a later look finds no node", |p| p.state() == "pay-address.unread");
    names_no_address(&p, "after the nodes went");
    m.now_is("a_judges_link_passes");
    p.until("they are back", |p| p.state() == "pay-address.wait");
    p.open("settings");
    p.passes(600_000);
    m.now_is("a_revoked_listing_is_refused");
    assert_eq!(p.open("pay-address"), "pay-address.reading", "victim: one who comes back to an address read ten minutes ago, its listing since taken down");
    names_no_address(&p, "before it is read anew");
    p.until("it is read anew", |p| p.state() == "pay-address.revoked-empty");
    let (mut p, _) = to_pay(Set::default());
    p.site = p.site.replace("\"trading\":true", "\"trading\":false");
    p.reload();
    p.unlock(common::PIN);
    p.open("pay-resume");
    p.step("bo-open", "{}");
    p.until("it is told", |p| p.state() != "pay-address.reading");
    assert_eq!(p.state(), "pay-address.shut");
    names_no_address(&p, "a shop that stopped");
}

#[test]
fn a_page_opened_again_at_the_address_or_at_what_arrived_goes_on_when_the_money_comes() {
    let landed = |p: &mut Page, screen: &str| {
        p.reload();
        p.unlock(common::PIN);
        p.open(screen)
    };
    for first in ["pay-address", "pay-arrived"] {
        let (mut p, m) = to_pay(Set::default());
        m.told("unpaid", true);
        let o = order(&p);
        landed(&mut p, first);
        p.until("it may be paid", |p| p.state() == "pay-address.wait");
        m.holds(&o.pack.instance, 12_500_000_000_000_000_000);
        p.until("the money is seen", |p| p.here == "pay-arrived");
        assert_eq!(p.at("pay-arrived", "ship"), In::Null, "nobody said whether it ships");
        shaped::check(&p, &mut BTreeSet::new());
        p.passes(20_000);
        assert!(!p.text("pay-arrived", "head/amount").is_empty(), "victim: a buyer who paid, opened the page again and was shown nothing, and paid once more");
        let to = p.step("pay-later", "{}").goto.expect("the order");
        assert!(to.starts_with("order."), "{to}");
    }
}

#[test]
fn a_page_that_starts_over_comes_back_to_the_step_it_left() {
    let again = |p: &mut Page| {
        p.reload();
        p.unlock(common::PIN);
        p.open("pay-resume")
    };
    let (mut p, m) = market(Set { entry: r#""ship":true,"back":"https://shop.example/done","backRefused":false"#, ..Set::default() });
    m.shop.take();
    opens(&mut p);
    fills(&mut p);
    signs(&mut p);
    assert_eq!(again(&mut p), "pay-resume.need-save");
    names_no_address(&p, "signed, closed and opened again");
    assert_eq!(p.step("bo-open", "{}").goto.as_deref(), Some("order-save.need"));
    p.step("pack-save", "{}");
    assert_eq!(again(&mut p), "pay-resume.need-save", "victim: one who got the file and never said he kept it");
    p.step("bo-open", "{}");
    p.step("pack-kept", r#"{"ticked":true}"#);
    assert_eq!(again(&mut p), "pay-resume.need-receipt");
    names_no_address(&p, "saved, and the shop not told");
    m.told("unpaid", true);
    let o = order(&p);
    knows(&eravon_link::transport::encode_receipt(&o.pack.receipt.bytes), &o.pack.instance);
    p.step("bo-open", "{}");
    p.until("the shop takes it", |p| p.state() == "receipt-hand.held");
    p.rests();
    assert_eq!(again(&mut p), "pay-resume.again");
    m.holds(&o.pack.instance, 12_500_000_000_000_000_000);
    p.step("bo-open", "{}");
    p.until("the money is seen", |p| p.here == "pay-arrived");
    assert_eq!(p.text("pay-arrived", "back/key"), "返回 shop.example");
    let to = p.step("pl-back", "{}").leave.expect("an address to leave for");
    assert!(to.starts_with("https://shop.example/done?eravon_status=paid&eravon_receipt=eravon-receipt:"), "{to}");
    assert!(p.web.house().and_then(|h| h.ship_marks(&h.bought()[0].at.case)).is_some_and(|m| m.asked), "victim: a buyer whose parcel has no address because the order forgot it ships");
    again(&mut p);
    p.until("the chain says it is paid", |p| p.state() == "pay-resume.paid");
}

#[test]
fn a_deposit_that_ran_short_still_signs_and_shows_no_address() {
    let (mut p, m) = market(Set::default());
    opens(&mut p);
    fills(&mut p);
    m.now_is("a_deposit_short");
    p.passes(1_000);
    assert_eq!(signs(&mut p), "pay-sign.signed-deposit-short");
    assert!(!p.text("pay-sign", "signed/next").is_empty());
    names_no_address(&p, "the deposit is short");
}

#[test]
fn no_index_is_asked_when_no_public_node_is_there_to_check_it() {
    let (mut p, m) = market(Set { scene: twisted("an_index_down_falls_to_nodes"), ..Set::default() });
    opens(&mut p);
    assert!(m.asked.borrow().iter().any(|(u, _)| u.starts_with("https://logs.example")), "the index is used when it may be");
    let (mut p, m) = market(Set { scene: twisted("an_index_down_falls_to_nodes"), ..Set::default() });
    p.site = p.site.replace("https://n0.example/a", "http://127.0.0.1:1").replace("https://n1.example/a", "http://127.0.0.1:2").replace("https://n2.example/a", "http://127.0.0.1:3");
    let seen = m.asked.clone();
    p.net = Some(Box::new(move |url, _| {
        seen.borrow_mut().push((url.to_string(), String::new()));
        (2, 0, Vec::new())
    }));
    m.asked.borrow_mut().clear();
    p.reload();
    p.unlock(common::PIN);
    p.open("orders");
    p.passes(60_000);
    let asked = m.asked.borrow();
    assert!(asked.iter().any(|(u, _)| u.contains("127.0.0.1")));
    assert!(!asked.iter().any(|(u, _)| u.contains("logs.example")), "victim: one whose own nodes are on the home network, told of by name to a stranger's index");
}

#[test]
fn every_page_of_paying_and_of_orders_is_of_the_shape_the_screens_were_drawn_for() {
    let (mut seen, mut bad) = (BTreeSet::new(), BTreeSet::new());
    for world in ["a_judges_link_passes", "a_guilds_link_passes", "a_deposit_short", "orders_found_by_the_key"] {
        let (mut p, m) = market(Set { scene: twisted(world), entry: r#""ship":true,"back":"https://shop.example/back?x=1","backRefused":false"#, ..Set::default() });
        let pays = world != "orders_found_by_the_key";
        if pays {
            m.told("unpaid", true);
            opens(&mut p);
        } else {
            for o in ["ended", "opened", "unpaid"] {
                p.web.bring_order(m.fact(&format!("{o}.pack")).into_bytes());
                assert!(p.settle().ok);
            }
            p.export();
        }
        let mut look = |p: &mut Page| {
            for s in PAGES.iter().skip(2).chain(&["settings", "set-network", "set-node-add", "key-balance", "key-receive", "set-display", "set-data", "restore-scan", "entry", "order-import"]) {
                for n in 0..if s.starts_with("order") { 3 } else { 1 } {
                    if s.starts_with("order-") || *s == "order" {
                        if p.web.orders_here().len() <= n {
                            continue;
                        }
                    }
                    p.open_with(s, &format!(r#"{{"n":{n}}}"#));
                    bad.extend(shaped::wrong(p, &mut seen));
                    p.passes(3_000);
                    bad.extend(shaped::wrong(p, &mut seen));
                }
            }
        };
        look(&mut p);
        if pays && world != "a_deposit_short" {
            p.open("pay");
            fills(&mut p);
            signs(&mut p);
            look(&mut p);
            p.open("pay-sign");
            saves(&mut p);
            p.until("held", |p| p.state() == "receipt-hand.held");
            look(&mut p);
            m.holds(&order(&p).pack.instance, 12_500_000_000_000_000_000);
            look(&mut p);
        }
    }
    assert!(bad.is_empty(), "victim: a screen that cannot be drawn:\n{}", bad.into_iter().collect::<Vec<_>>().join("\n"));
    assert!(seen.len() > 60, "{seen:?}");
}
