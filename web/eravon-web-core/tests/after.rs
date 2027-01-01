mod common;
#[path = "../../../crates/eravon-buyer/tests/common/scenes.rs"]
mod scenes;
#[path = "../../../crates/eravon-buyer/tests/common/sends.rs"]
mod sends;
#[path = "common/shaped.rs"]
mod shaped;
#[path = "common/shop.rs"]
mod shop;
#[path = "../../../crates/eravon-buyer/tests/common/world.rs"]
mod world;

use common::{Page, PIN};
use eravon_literals::json::{self, In};
use eravon_web_core::What;
use sends::{Net, State};
use shop::*;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use world::Say;

const OURS: [&str; 7] = ["eth_gasPrice", "eth_feeHistory", "eth_estimateGas", "eth_getTransactionCount", "eth_sendRawTransaction", "eth_getTransactionReceipt", "eth_getTransactionByHash"];

struct Shop {
    p: Page,
    m: Market,
    net: Arc<Net>,
}

fn lays(p: &mut Page, net: &Arc<Net>, me: &str) {
    let (net, me) = (net.clone(), me.to_ascii_lowercase());
    let mut old = p.net.take().expect("the nodes");
    p.net = Some(Box::new(move |url, body| {
        let node = url.strip_prefix("https://n").and_then(|u| u.split('.').next()).and_then(|n| n.parse::<usize>().ok());
        let q = json::read(body).expect("json");
        let params = q.get("params").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
        let method = q.get("method").and_then(In::as_str).unwrap_or_default();
        let mine = method == "eth_getBalance" && params.first().and_then(In::as_str).is_some_and(|a| a.eq_ignore_ascii_case(&me));
        let wrong = method == "eth_chainId" && node.is_some_and(|n| net.now().claims.contains_key(&n));
        let Some(node) = node.filter(|_| mine || wrong || OURS.contains(&method)) else { return old(url, body) };
        let id = q.get("id").map_or("null".into(), world::text);
        let said = if method == "eth_gasPrice" { Say::Ok("\"0x7a1200\"".into()) } else { net.says(node, method, &params) };
        match said {
            Say::Ok(v) => (0, 200, format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{v}}}").into_bytes()),
            Say::Err(e) => (0, 200, format!("{{\"error\":{e},\"id\":{id},\"jsonrpc\":\"2.0\"}}").into_bytes()),
            Say::Http(s) => (0, s.into(), b"no".to_vec()),
            Say::Late => (1, 0, Vec::new()),
        }
    }));
}

fn shop(which: &[&str]) -> Shop {
    let (mut p, m) = market(Set { scene: twisted("orders_found_by_the_key"), backed: false, ..Set::default() });
    m.answers_any_call();
    for o in which {
        p.web.bring_order(m.fact(&format!("{o}.pack")).into_bytes());
        assert!(p.settle().ok);
    }
    p.export();
    p.web.orders_here().iter().for_each(|o| m.stands(&o.pack));
    let head = m.worlds.get("orders").map(|(w, _)| w.head).expect("a world of orders");
    let net = Arc::new(Net(Mutex::new(State { head, mines: Default::default(), ..State::on(1) })));
    lays(&mut p, &net, &m.fact("buyer"));
    let mut s = Shop { p, m, net };
    s.lists();
    s
}

impl Shop {
    fn lists(&mut self) {
        self.p.open("orders");
        self.p.until("the orders are read", |p| ["done", "failed"].contains(&p.text("shell", "sync/state").as_str()));
    }

    fn n(&self, which: &str) -> usize {
        let at = self.m.fact(&format!("{which}.instance")).to_ascii_lowercase();
self.p.web.orders_here().iter().position(|o| o.pack.instance.eq_ignore_ascii_case(&at)).expect("it is kept")
    }

    fn at(&mut self, screen: &str, which: &str) -> String {
        let n = self.n(which);
        self.p.open_with(screen, &format!(r#"{{"n":{n}}}"#))
    }

    fn until(&mut self, states: &[&str]) -> String {
        for _ in 0..600 {
            if states.contains(&self.p.state().as_str()) {
                break;
            }
            self.p.passes(200);
        }
        let now = self.p.state();
        assert!(states.contains(&now.as_str()), "{now} and not {states:?}: {}", self.said(now.split('.').next().unwrap_or(&now)));
        self.fits();
        self.p.state()
    }

    fn said(&self, page: &str) -> String {
        self.p.web.page(page).map(|v| String::from_utf8(json::write(&v)).expect("text")).unwrap_or_default()
    }

    fn fits(&self) {
        shaped::check(&self.p, &mut BTreeSet::new());
    }

    fn again(&mut self) {
        let net = self.p.net.take();
        self.p.reload();
        self.p.net = net;
        self.p.unlock(PIN);
        self.lists();
    }

    fn raws(&self) -> BTreeSet<String> {
        self.net.now().sent.iter().map(|(_, r)| r.clone()).collect()
    }

    fn purses(&self) -> usize {
        self.p.asked.iter().filter(|a| matches!(a.what, What::Purse { .. })).count()
    }
}

#[test]
fn a_confirmation_sent_before_the_page_closed_is_looked_for_and_never_signed_again() {
    let mut s = shop(&["opened"]);
    s.at("confirm-send", "opened");
    s.until(&["confirm-send.review"]);
    assert_eq!(s.p.step("bo-confirm", "{}").goto.as_deref(), Some("tx-run.sending"));
    s.p.passes(5_000);
    assert_eq!(s.raws().len(), 1, "one transaction: {}", s.said("tx-run"));
    s.again();
    s.at("confirm-send", "opened");
    s.until(&["confirm-send.review"]);
    s.p.step("bo-confirm", "{}");
    s.p.passes(70_000);
    assert_eq!(s.raws().len(), 1, "victim: a buyer whose money moves twice because he opened the page again");
    assert_eq!(s.p.state(), "tx-run.unknown");
}

fn nonce_of(raw: &str) -> u8 {
    let b: Vec<u8> = (0..(raw.len() - 2) / 2).map(|i| u8::from_str_radix(&raw[2 + 2 * i..4 + 2 * i], 16).expect("hex")).collect();
    let at = match b[1] {
        0xf9 => 4,
        0xf8 => 3,
        _ => 2,
    };
    assert_eq!((b[0], b[at]), (2, 1), "{raw}");
    b[at + 1]
}

#[test]
fn what_the_browser_does_not_store_is_not_sent() {
    let mut s = shop(&["opened"]);
    s.at("confirm-send", "opened");
    s.until(&["confirm-send.review"]);
    s.p.store_most = Some(0);
    s.p.step("bo-confirm", "{}");
    s.p.passes(70_000);
    assert!(s.raws().is_empty(), "victim: a buyer whose transaction this page cannot find again");
    assert!(s.p.text("tx-run", "raw").contains("E_WEB_STORE"), "{}", s.said("tx-run"));
    s.fits();
}

#[test]
fn nodes_of_another_chain_get_no_signature() {
    let mut s = shop(&["opened"]);
    s.net.is(|n| n.claims = (0..3).map(|i| (i, 5)).collect());
    s.again();
    s.at("confirm-send", "opened");
    s.p.passes(20_000);
    s.p.step("bo-confirm", "{}");
    s.p.passes(70_000);
    assert!(s.raws().is_empty(), "victim: a buyer whose signature is good on a chain he does not know of");
}

#[test]
fn a_wallet_asked_for_the_fee_is_not_asked_again_and_the_step_goes_once() {
    let mut s = shop(&["opened"]);
    s.net.is(|n| n.balance = 0);
    assert!(s.p.raw("PurseSaid", r#"{"args":{"here":true,"whole":[1]}}"#).ok);
    s.at("confirm-send", "opened");
    s.until(&["confirm-send.review"]);
    assert_eq!(s.p.text("confirm-send", "feeGate/state"), "short");
    assert_eq!(s.p.step("tg-gas", r#"{"way":"ext"}"#).goto.as_deref(), Some("fee-gate.ext"));
    s.fits();
    s.p.step("fee-ext-ask", "{}");
    s.p.passes(3_000);
    for _ in 0..3 {
        assert!(!s.p.step("fee-ext-ask", "{}").ok);
        s.p.passes(1_000);
    }
    assert_eq!(s.purses(), 1, "victim: a buyer who signs two transfers for one fee");
    s.fits();
    s.net.is(|n| (n.balance, n.mines) = (10_000_000_000_000_000_000, (0..3).map(|i| (i, 1)).collect()));
    s.p.passes(40_000);
    assert_eq!(s.raws().len(), 1, "{}", s.p.state());
    assert_eq!(s.p.state(), "confirm-send.done");
}

#[test]
fn a_wallet_on_another_account_is_told_apart_from_one_on_another_chain() {
    for (why, state) in [("account", "fee-gate.ext-account"), ("chain", "fee-gate.ext-wrong-chain"), ("refused", "fee-gate.ext-refused")] {
        let mut s = shop(&["opened"]);
        s.net.is(|n| n.balance = 0);
        s.p.purse_says = Some(format!(r#"{{"sent":[],"why":"{why}"}}"#));
        assert!(s.p.raw("PurseSaid", r#"{"args":{"here":true,"whole":[1]}}"#).ok);
        s.at("confirm-send", "opened");
        s.until(&["confirm-send.review"]);
        s.p.step("tg-gas", r#"{"way":"ext"}"#);
        s.p.step("fee-ext-ask", "{}");
        s.p.passes(1_000);
        assert_eq!(s.p.state(), state, "victim: a buyer who changes the network over and over when it is the account");
        s.fits();
        assert!(s.p.step("fee-ext-ask", "{}").ok, "and it may be asked again");
        s.p.passes(500);
        assert_eq!(s.purses(), 2);
    }
}

#[test]
fn a_litigation_fee_already_moved_is_not_moved_twice() {
    let mut s = shop(&["opened"]);
    let me = s.m.fact("buyer");
    let at = s.m.fact("opened.instance");
    s.m.holds(&at, 12_500_000_000_000_000_000);
    s.m.holds(&me, 5_000_000_000_000_000_000);
    s.at("refund", "opened");
    s.until(&["refund.lf-from-key"]);
    s.p.step("bo-dispute", "{}");
    s.p.passes(3_000);
    assert_eq!(s.raws().len(), 1);
    s.net.is(|n| {
        let tx = n.holds.values().flatten().next().cloned().expect("it is known");
        n.receipts.insert(tx, (0..3).map(|i| (i, 1)).collect());
        (n.latest, n.pending) = (5, 5);
    });
    s.m.holds(&at, 50_000_000_000_000_000_000);
    s.again();
    s.at("refund", "opened");
    s.until(&["refund.lf-arrived"]);
    s.net.is(|n| n.mines = (0..3).map(|i| (i, 1)).collect());
    s.p.step("bo-dispute", "{}");
    s.p.passes(30_000);
    assert_eq!(s.p.state(), "refund.done", "{}", s.said("tx-run"));
    let sent = s.raws();
    assert_eq!(sent.len(), 2, "victim: a buyer who pays the litigation fee twice");
    assert_eq!(sent.iter().filter(|r| r.contains("a9059cbb")).count(), 1);
}

#[test]
fn two_steps_on_one_chain_take_two_places() {
    let mut s = shop(&["opened", "unpaid"]);
    s.at("confirm-send", "opened");
    s.until(&["confirm-send.review"]);
    s.p.step("bo-confirm", "{}");
    s.p.passes(3_000);
    s.at("cancel", "unpaid");
    s.until(&["cancel.review"]);
    s.p.step("bo-cancel", "{}");
    s.p.passes(140_000);
    let places: Vec<u8> = s.raws().iter().map(|r| nonce_of(r)).collect();
    let mut all = places.clone();
    all.sort_unstable();
    all.dedup();
    assert!(all.len() == places.len() && places.len() >= 2, "victim: a buyer whose second step pushes out the first: {places:?}");
}

#[test]
fn one_node_that_says_it_was_turned_back_does_not_make_it_so() {
    let mut s = shop(&["opened"]);
    s.net.is(|n| n.mines = [(0, 0)].into());
    s.at("confirm-send", "opened");
    s.until(&["confirm-send.review"]);
    s.p.step("bo-confirm", "{}");
    s.p.passes(70_000);
    assert_eq!(s.p.state(), "tx-run.unknown", "victim: a buyer told his step failed, who sends it again: {}", s.said("tx-run"));
    s.net.is(|n| {
        let tx = n.receipts.keys().next().cloned().expect("it is known");
        n.receipts.insert(tx, (0..3).map(|i| (i, 0)).collect());
        n.mines.clear();
    });
    s.p.step("refresh", "{}");
    s.p.passes(20_000);
    assert_eq!(s.raws().len(), 1);
    assert_eq!(s.p.state(), "tx-run.reverted", "{}", s.said("tx-run"));
    s.fits();
}

#[test]
fn a_cancel_the_seller_was_ahead_of_says_the_case_is_open() {
    let mut s = shop(&["opened", "unpaid"]);
    let (ours, other) = (s.m.fact("unpaid.instance").to_ascii_lowercase(), s.m.fact("opened.instance").to_ascii_lowercase());
    let runtime = eravon_standard::order::hex_of(&eravon_terms::derive::runtime(&s.p.web.orders_here()[0].pack.listing.logic));
    let (net, mut old) = (s.net.clone(), s.p.net.take().expect("the nodes"));
    s.net.is(|n| n.mines = (0..3).map(|i| (i, 1)).collect());
    s.p.net = Some(Box::new(move |url, body| {
        let asked = String::from_utf8_lossy(body).to_ascii_lowercase();
        let sent: BTreeSet<String> = net.now().sent.iter().map(|(_, r)| r.clone()).collect();
        if asked.contains("eth_sendrawtransaction") && sent.len() == 1 && !sent.iter().any(|r| asked.contains(r.as_str())) {
            net.is(|n| n.mines = (0..3).map(|i| (i, 0)).collect());
        }
        let opened = net.now().mines.values().all(|v| *v == 0);
        if asked.contains(&ours) && asked.contains("eth_getcode") && !sent.is_empty() {
            let id = json::read(body).expect("json").get("id").map_or("null".into(), world::text);
            return (0, 200, format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":\"{runtime}\"}}").into_bytes());
        }
        if opened && asked.contains("eth_call") {
            return old(url, asked.replace(&ours, &other).as_bytes());
        }
        old(url, body)
    }));
    s.at("cancel", "unpaid");
    s.until(&["cancel.review"]);
    s.p.step("bo-cancel", "{}");
    s.p.passes(140_000);
    assert_eq!(s.raws().len(), 2, "the contract is deployed and the cancel goes out");
    assert_eq!(s.p.state(), "cancel.barred-opened", "victim: a buyer who cancels as the seller opens the case, is told the step failed and tries again: {}", s.said("tx-run"));
    s.fits();
}

#[test]
fn a_confirmation_handed_over_stops_a_refund_even_after_the_browser_was_cleared() {
    let mut s = shop(&["opened"]);
    s.at("confirm-hand", "opened");
    s.until(&["confirm-hand.review"]);
    assert_eq!(s.p.step("bo-confirm-hand", "{}").goto.as_deref(), Some("confirm-hand.signed"));
    assert_eq!(s.p.text("confirm-hand", "handed/sig").len(), 132);
    s.fits();
    assert_eq!(s.p.open("backup-file"), "backup-file.stale-hand", "victim: a buyer whose file does not know what he signed");
    let (_, file) = s.p.export();
    s.p.open("wipe");
    s.p.step("Wipe", &format!(r#"{{"pin":"{PIN}"}}"#));
    assert!(s.p.kept.is_empty(), "{:?}", s.p.kept.keys());
    s.p.open("restore-file");
    s.p.password("PeekBackup", &file, PIN);
    s.p.step("RestoreBackup", "{}");
    s.lists();
    s.at("refund", "opened");
    s.until(&["refund.handed"]);
    s.p.step("bo-dispute", "{}");
    s.p.passes(20_000);
    assert!(s.raws().is_empty(), "victim: a seller holding a confirmation for an order that is then disputed");
    s.at("set-move-app", "opened");
    s.fits();
    assert_eq!(s.p.state(), "set-move-app.normal");
    assert!(!s.p.text("set-move-app", "move/handed").is_empty());
}

fn picks(s: &mut Shop, files: &[(&str, usize)]) -> eravon_web_core::Reply {
    let all: Vec<String> = files.iter().map(|(n, size)| format!(r#"{{"name":"{n}","size":{size},"file":{}}}"#, s.p.web.file(n, vec![7; *size]))).collect();
    s.p.step("ev-pick", &format!(r#"{{"files":[{}]}}"#, all.join(",")))
}

fn names(s: &Shop) -> Vec<String> {
    s.p.at("evidence", "evidence/files").as_arr().unwrap_or_default().iter().map(|f| f.get("name").and_then(In::as_str).unwrap_or_default().to_string()).collect()
}

#[test]
fn several_files_at_once_are_listed_together_and_the_one_that_does_not_fit_is_named() {
    let mut s = shop(&["opened"]);
    s.at("evidence", "opened");
    assert_eq!(picks(&mut s, &[("a.txt", 3), ("\u{5f00}\u{7bb1}.jpg", 3), ("b.txt", 4)]).goto.as_deref(), Some("evidence.name-bad"));
    assert_eq!((names(&s), s.p.text("evidence", "evidence/bad")), (vec!["a.txt".to_string(), "b.txt".to_string()], "\u{5f00}\u{7bb1}.jpg".to_string()), "victim: a buyer who chose three files and lodges one");
    s.fits();
    assert_eq!(picks(&mut s, &[("c.txt", 5), ("big.bin", (16 << 20) + 1)]).goto.as_deref(), Some("evidence.too-big"));
    assert_eq!((names(&s).len(), s.p.text("evidence", "evidence/bad")), (3, "big.bin".to_string()));
}

#[test]
fn evidence_is_kept_before_it_is_lodged_and_lodged_once() {
    let mut s = shop(&["opened"]);
    s.at("evidence", "opened");
    picks(&mut s, &[("a.txt", 3), ("b.txt", 4)]);
    assert_eq!(s.p.step("bo-evidence-open", r#"{"note":"a dent"}"#).goto.as_deref(), Some("evidence.review"));
    s.p.passes(3_000);
    s.fits();
    s.p.store_most = Some(0);
    s.p.step("bo-commit", "{}");
    s.p.passes(5_000);
    assert!(s.raws().is_empty(), "victim: a buyer whose list is on the chain and whose files are gone: {}", s.p.state());
    (s.p.store_most, s.p.stores) = (None, true);
    s.net.is(|n| n.mines = (0..3).map(|i| (i, 1)).collect());
    s.at("evidence", "opened");
    s.p.step("bo-evidence-open", r#"{"note":"a dent"}"#);
    s.p.passes(3_000);
    s.p.step("bo-commit", "{}");
    s.until(&["evidence.done-not-queued", "evidence.done"]);
    assert_eq!(s.raws().len(), 1);
    s.at("evidence-outbox", "opened");
    s.fits();
    assert_eq!(s.p.at("evidence-outbox", "outbox").as_arr().map(<[In]>::len), Some(1));
    s.again();
    s.at("evidence-seal", "opened");
    s.p.passes(20_000);
    s.fits();
    assert_ne!(s.p.state(), "evidence-seal.nothing", "the files are still here to hand to the judge");
    s.at("dispute-tab", "opened");
    s.p.passes(2_000);
    s.fits();
    s.at("complaint", "opened");
    s.p.passes(20_000);
    s.fits();
    s.at("export", "opened");
    s.p.step("ex-run", "{}");
    for _ in 0..200 {
        if s.p.state() != "export.busy" {
            break;
        }
        s.p.passes(500);
    }
    s.fits();
}
