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
use eravon_buyer::agent::{self as ag, Do, Errand, Handed, Pair, Terms, Top, Topup};
use eravon_literals::json::In;
use eravon_terms::u256::U256;
use eravon_web_core::agent_calls::deep;
use shop::*;
use std::collections::BTreeSet;
use std::rc::Rc;

const REFUND: &str = "0x00000000000000000000000000000000000000a7";
const NEXT: &str = "0x00000000000000000000000000000000000000a8";

fn paired(p: &Page, seat: ag_seat::Seat) -> ([u8; 32], String) {
    let secret = [0x77; 32];
    let pair = Pair { half: ag::half(&secret).expect("a half"), id: "0123456789abcdef".into(), seat, until: p.now_ms / 1_000 + 3_000 };
    (secret, pair.link("https://eravon.shop.example").split_once('#').map(|x| format!("#{}", x.1)).expect("a fragment"))
}

mod ag_seat {
    pub use eravon_buyer::vault::Seat;
}
use ag_seat::Seat;

fn with_market(p: &mut Page) {
    if !p.site.contains("\"market\"") {
        p.site = p.site.replacen('{', r#"{"market":"https://shop.example","#, 1);
    }
}

fn arrives(p: &mut Page, more: &str) {
    p.start(&format!(r#"{{"state":"none","pointer":null{more}}}"#));
}

type Kept = Rc<std::cell::RefCell<Vec<In>>>;

fn takes_keys(m: &Market, status: u16) -> Kept {
    let seen: Kept = Rc::default();
    let put = seen.clone();
    m.answers(move |url, q| {
        if !url.ends_with("/api/agent-keys") {
            return (404, "{}".into());
        }
        put.borrow_mut().push(q.clone());
        let s = |k: &str| q.get(k).and_then(In::as_str).unwrap_or_default().to_string();
        (status, if status == 200 { format!(r#"{{"address":"{}","payout":"{}"}}"#, s("address"), s("payout")) } else { r#"{"error":{"code":"E_X"}}"#.into() })
    });
    seen
}

fn makes(p: &mut Page) -> String {
    assert_eq!(p.open("agent-link"), "agent-link");
    shaped::check(p, &mut BTreeSet::new());
    assert_eq!(p.step("agent-link-go", "{}").goto.as_deref(), Some("agent-make.buyer"));
    for (typed, state) in [("0x12", "agent-make.buyer-bad"), (&*p.text("vault", "anchor"), "agent-make.buyer-own"), (REFUND, "agent-make.buyer-filled")] {
        p.step("agent-addr", &format!(r#"{{"a":"{typed}"}}"#));
        assert_eq!(p.state(), state, "{typed}");
        shaped::check(p, &mut BTreeSet::new());
    }
    assert_eq!(p.step("agent-next", r#"{"nets":[1]}"#).goto.as_deref(), Some("agent-pass.ask"));
    assert_eq!(p.step("agent-build", r#"{"pin":"nope1234"}"#).goto.as_deref(), Some("agent-pass.wrong"));
    p.step("agent-build", &format!(r#"{{"pin":"{PIN}"}}"#)).goto.unwrap_or_default()
}

fn opened(p: &Page, secret: &[u8; 32], page: &str, at: &str) -> Handed {
    ag::opened(&p.text(page, at), secret).expect("the other computer opens it")
}

#[test]
fn a_key_is_made_registered_handed_over_changed_and_comes_back_from_the_file() {
    let (mut p, m) = market(Set::default());
    with_market(&mut p);
    let (secret, pair) = paired(&p, Seat::Buyer);
    arrives(&mut p, &format!(r#","pair":"{pair}""#));
    let seen = takes_keys(&m, 409);
    assert_eq!(makes(&mut p), "agent-register");
    p.until("it is told", |p| p.state() == "agent-register.fail");
    assert_eq!(p.text("agent-register", "why"), "taken", "victim: one told only that it failed");
    shaped::check(&p, &mut BTreeSet::new());
    assert!(p.text("agent-done", "line").is_empty(), "no line before the site has it");
    let seen2 = takes_keys(&m, 200);
    p.step("agent-reg-again", "{}");
    p.until("the site has it", |p| p.here == "agent-done");
    assert_eq!(p.state(), "agent-done.buyer");
    shaped::check(&p, &mut BTreeSet::new());
    let Handed::Key { terms, key, id, owner, site } = &opened(&p, &secret, "agent-done", "line") else { panic!("a key") };
    assert_eq!((terms.payout.as_str(), terms.chains.as_slice(), id.as_str(), site.as_str()), (REFUND, &[1u64][..], "0123456789abcdef", "shop.example"));
    assert_eq!(p.text("agent-done", "address"), terms.address);
    let sent = seen2.borrow()[0].clone();
    let s = |k: &str| sent.get(k).and_then(In::as_str).unwrap_or_default().to_string();
    let said = terms.register_text("shop.example", owner);
    assert!(ag::signed_by(&said, &s("sig"), &terms.address) && ag::signed_by(&said, &s("ownerSig"), owner), "both keys sign the same lines");
    assert_ne!(owner, &p.text("vault", "anchor"), "the person's own buyer key is not shown to anyone");
    assert!(!seen.borrow().is_empty() && !sent.get("key").is_some_and(|k| k.as_str().is_some()));
    let (address, key, had_owner) = (terms.address.clone(), *key, owner.clone());
    let to = p.step("agent-to-grok", "{}");
    assert!(to.leave.is_some_and(|l| l.starts_with("grokbot://app/v1/prompt?text=eravon.key")), "the line goes back with it");
    assert_eq!(p.state(), "agent-done.sent");

    p.reload();
    with_market(&mut p);
    arrives(&mut p, "");
    p.unlock(PIN);
    p.open("agent-keys");
    assert_eq!(p.at("agent-keys", "keys").as_arr().map(<[In]>::len), Some(1));
    assert_eq!(p.text("agent-keys", "keys/0/to"), "", "a list is read by place");
    p.step("agent-open", r#"{"seat":"buyer","what":"change"}"#);
    assert_eq!(p.state(), "agent-change.buyer");
    shaped::check(&p, &mut BTreeSet::new());
    p.step("agent-save-to", &format!(r#"{{"to":"{NEXT}","pin":"{PIN}"}}"#));
    p.until("it is changed", |p| p.state() == "agent-change.done");
    shaped::check(&p, &mut BTreeSet::new());
    let Handed::Change { terms: new, sig } = &opened(&p, &secret, "agent-change", "change/line") else { panic!("a change with no key in it") };
    let before = Terms { address: address.clone(), seat: Seat::Buyer, payout: REFUND.into(), fund: None, chains: vec![1], at: new.at - 1 };
    assert_eq!((new.payout.as_str(), ag::fits_after(new, sig, &had_owner, &before)), (NEXT, Ok(true)), "victim: one whose agent refuses his own change");
    assert!(ag::fits_after(new, &ag::signed(&key, &new.change_text()).expect("signed"), &had_owner, &before).is_err(), "the agent's own key cannot make one");

    let (name, file) = p.export();
    let mut q = Page::fresh();
    with_market(&mut q);
    arrives(&mut q, "");
    q.open("restore-file");
    assert_eq!(q.password(&name, &file, PIN).goto.as_deref(), Some("restore-file.opened"));
    q.step("RestoreBackup", "{}");
    q.open("agent-keys");
    let held = eravon_literals::json::write(&q.web.page("agent-keys").expect("a page"));
    let held = String::from_utf8_lossy(&held);
    assert!(held.contains(&address) && held.contains(NEXT), "victim: one who changed browsers and whose agent's key is gone: {held}");
}

#[test]
fn what_is_wrong_with_a_pairing_link_is_said_and_a_site_without_a_market_offers_none() {
    let (mut p, _) = market(Set::default());
    let (_, pair) = paired(&p, Seat::Buyer);
    arrives(&mut p, &format!(r#","pair":"{pair}""#));
    assert_eq!(p.open("agent-link"), "agent-link.no-site");
    let sections = |p: &Page| String::from_utf8_lossy(&eravon_literals::json::write(&p.web.page("settings").expect("settings"))).into_owned();
    p.open("settings");
    assert!(!sections(&p).contains("\"agent\""));
    with_market(&mut p);
    for (bad, state) in [(pair.replace("&seat=buyer", "&seat=judge"), "agent-link.bad-seat"), (pair.replace("&x=", "&x=1&y="), "agent-link.expired")] {
        arrives(&mut p, &format!(r#","pair":"{bad}""#));
        assert_eq!(p.open("agent-link"), state, "{bad}");
        shaped::check(&p, &mut BTreeSet::new());
    }
    p.open("settings");
    assert!(sections(&p).contains("\"agent\""));
    let mut q = Page::fresh();
    with_market(&mut q);
    arrives(&mut q, &format!(r#","pair":"{pair}""#));
    assert_eq!(q.open("agent-link"), "agent-link.no-wallet");
    assert_eq!(q.step("NewIdentity", "{}").goto.as_deref(), Some("new-words"), "and a wallet may be made from there");
}

#[test]
fn every_way_a_registration_fails_has_a_reason_of_its_own() {
    for (status, why) in [(400u16, "chain"), (409, "taken"), (403, "order"), (500, "down")] {
        let (mut p, m) = market(Set::default());
        with_market(&mut p);
        let (_, pair) = paired(&p, Seat::Buyer);
        arrives(&mut p, &format!(r#","pair":"{pair}""#));
        takes_keys(&m, status);
        makes(&mut p);
        p.until("it is told", |p| p.state().starts_with("agent-register."));
        assert_eq!(p.text("agent-register", "why"), why, "{status}");
    }
}

#[test]
fn a_link_to_the_wallets_own_page_carries_no_secret_and_a_strangers_is_not_acted_on() {
    let key = format!("0x{}", "ab".repeat(20));
    let e = Errand { key: key.clone(), seat: Seat::Seller, made: true, on: vec![(1, vec![Do::Zero, Do::Limit(U256::from_u64(200_000_000))])] };
    let link = e.link("https://eravon.shop.example");
    let (mut p, m) = market(Set::default());
    with_market(&mut p);
    arrives(&mut p, &format!(r#","wallet":"{}""#, link.split_once("#wallet=").expect("a fragment").1));
    assert_eq!(p.open("agent-wallet"), "agent-wallet.no-wallet");
    shaped::check(&p, &mut BTreeSet::new());
    assert!(p.raw("PurseSaid", r#"{"args":{"here":true,"whole":[1]}}"#).ok);
    assert_eq!(p.open("agent-wallet"), "agent-wallet.connect");
    p.step("agent-wp-connect", &format!(r#"{{"a":"{NEXT}"}}"#));
    assert_ne!(p.state(), "agent-wallet.ready", "victim: one sent a link that gives somebody else's shop key his deposit: the chain does not say his wallet is registered for it");
    let r = p.step("agent-wp-go", "{}");
    assert!(!r.ok && !p.asked.iter().any(|a| matches!(a.what, eravon_web_core::What::Purse { .. })), "the wallet is not asked");
    assert_eq!((p.state().as_str(), p.text("agent-wallet", "wp/strange").as_str()), ("agent-wallet.stranger", "wallet"));
    shaped::check(&p, &mut BTreeSet::new());
    m.registers(&key, NEXT);
    let (mut q, n) = market(Set::default());
    n.registers(&key, NEXT);
    with_market(&mut q);
    arrives(&mut q, &format!(r#","wallet":"{}""#, link.split_once("#wallet=").expect("a fragment").1));
    assert!(q.raw("PurseSaid", r#"{"args":{"here":true,"whole":[1]}}"#).ok);
    q.open("agent-wallet");
    q.step("agent-wp-connect", &format!(r#"{{"a":"{NEXT}"}}"#));
    assert_eq!(q.state(), "agent-wallet.have");
    shaped::check(&q, &mut BTreeSet::new());
    assert!(q.step("agent-wp-go", "{}").ok);
    for app in eravon_web_core::agent_calls::APPS {
        assert!(deep(app, &link, "Shop").is_some_and(|u| u.len() > link.len() / 2), "{app}");
    }
    assert!(deep("metamask", &link, "Shop").is_some_and(|u| u.starts_with("https://link.metamask.io/dapp/eravon.shop.example/#wallet=")));
}

#[test]
fn a_top_up_for_a_key_that_is_not_ours_is_not_known() {
    let (mut p, _) = market(Set::default());
    with_market(&mut p);
    let t = Topup { what: Top::Fee, chain: 1, key: format!("0x{}", "cd".repeat(20)), order: None };
    arrives(&mut p, &format!(r#","topup":"{}""#, t.link("https://eravon.shop.example").split_once('/').and_then(|x| x.1.rsplit_once('/')).map(|x| x.1).expect("a fragment")));
    assert_eq!(p.open("agent-topup"), "agent-topup.unknown");
    shaped::check(&p, &mut BTreeSet::new());
}

const WALLET: &str = "0x00000000000000000000000000000000000000b7";

fn purses(p: &Page) -> Vec<(usize, Option<String>)> {
    p.asked.iter().filter_map(|a| if let eravon_web_core::What::Purse { moves, from, .. } = &a.what { Some((moves.len(), from.clone())) } else { None }).collect()
}

fn a_shop() -> (Page, Market, String) {
    let (mut p, m) = market(Set::default());
    with_market(&mut p);
    let (_, pair) = paired(&p, Seat::Seller);
    arrives(&mut p, &format!(r#","pair":"{pair}""#));
    assert!(p.raw("PurseSaid", r#"{"args":{"here":true,"whole":[1]}}"#).ok);
    let seen = takes_keys(&m, 200);
    p.open("agent-link");
    assert_eq!(p.step("agent-link-go", "{}").goto.as_deref(), Some("agent-make.shop"));
    p.step("agent-addr", &format!(r#"{{"a":"{WALLET}"}}"#));
    assert_eq!(p.state(), "agent-make.shop-filled");
    shaped::check(&p, &mut BTreeSet::new());
    assert!(!p.step("agent-next", r#"{"nets":[1],"limit":"none","fee":"5"}"#).ok);
    assert_eq!(p.state(), "agent-make.shop-limit");
    p.step("agent-next", r#"{"nets":[1],"limit":"200","fee":"5"}"#);
    let at = p.step("agent-build", &format!(r#"{{"pin":"{PIN}"}}"#)).goto.unwrap_or_default();
    assert_eq!(at, "agent-grant.once");
    shaped::check(&p, &mut BTreeSet::new());
    p.step("agent-send", "{}");
    p.passes(6_000);
    assert_eq!(purses(&p), [(3, Some(WALLET.to_string()))], "registered for, a fee and a limit, in one request and from that wallet");
    assert!(seen.borrow().is_empty() && p.state() != "agent-grant.done", "victim: a shop the market locks before its deposit wallet agreed");
    assert!(!p.step("agent-granted", "{}").ok);
    let key = p.web.page("agent-grant").map(|v| String::from_utf8_lossy(&eravon_literals::json::write(&v)).into_owned()).and_then(|t| t.split("\"id\":\"fee\"").next()?.rsplit("\"addr\":\"").next().map(|x| x[..42].to_string())).expect("the key's address");
    m.registers(&key, WALLET);
    m.allows(WALLET, 200_000_000);
    p.passes(6_000);
    assert_ne!(p.state(), "agent-grant.done", "the fee has not come");
    m.holds(&key, 5_000_000);
    p.until("all three are read", |p| p.state() == "agent-grant.done");
    shaped::check(&p, &mut BTreeSet::new());
    assert_eq!(purses(&p).len(), 1, "the wallet is asked once");
    p.step("agent-granted", "{}");
    p.until("the site has it", |p| p.here == "agent-done");
    assert_eq!(p.state(), "agent-done.shop");
    shaped::check(&p, &mut BTreeSet::new());
    let sent = seen.borrow()[0].clone();
    assert_eq!((sent.get("fund").and_then(In::as_str), sent.get("payout").and_then(In::as_str)), (Some(WALLET), Some(WALLET)));
    (p, m, key)
}

#[test]
fn a_shops_key_waits_for_the_wallet_and_a_top_up_for_new_money() {
    let (mut p, m, key) = a_shop();
    let url = p.step("agent-bind", "{}").leave.expect("the market's page");
    assert_eq!(url, format!("https://shop.example/agent-key.html?eravon_status=agent-key&eravon_address={key}&eravon_seat=seller"));
    p.open("agent-keys");
    p.passes(3_000);
    p.step("agent-open", r#"{"seat":"shop","what":"fee"}"#);
    p.until("it is read", |p| p.state() == "agent-topup.fee");
    shaped::check(&p, &mut BTreeSet::new());
    p.passes(6_000);
    assert_eq!(p.state(), "agent-topup.fee", "victim: one whose key already holds five and who is told that nothing more is needed");
    p.step("agent-pay", "{}");
    p.passes(3_000);
    assert_eq!(purses(&p).len(), 2);
    m.holds(&key, 6_000_000);
    let net = p.net.take();
    p.reload();
    p.net = net;
    arrives(&mut p, &format!(r##","topup":"#topup=fee&chain=1&key={key}""##));
    p.unlock(PIN);
    p.open("agent-topup");
    p.until("it came while the page was closed", |p| p.state() == "agent-topup.arrived");
    shaped::check(&p, &mut BTreeSet::new());
}

#[test]
fn a_shop_is_not_stopped_before_its_limit_reads_zero() {
    let (mut p, m, key) = a_shop();
    p.open("agent-keys");
    p.passes(3_000);
    p.step("agent-open", r#"{"seat":"shop","what":"stop"}"#);
    assert_eq!(p.state(), "agent-stop.shop");
    shaped::check(&p, &mut BTreeSet::new());
    p.step("agent-stop-go", &format!(r#"{{"pin":"{PIN}"}}"#));
    assert_eq!(p.state(), "agent-stopping.limit");
    shaped::check(&p, &mut BTreeSet::new());
    p.step("agent-send", "{}");
    p.passes(30_000);
    assert_eq!(p.state(), "agent-stopping.limit-waiting", "victim: a shop told it is stopped while its agent can still draw on the deposit");
    arrives(&mut p, &format!(r##","topup":"#topup=limit&chain=1&key={key}""##));
    assert_eq!(p.open("agent-topup"), "agent-topup.unknown", "victim: a shop in the middle of a stop, asked by an old message to give the deposit back to the key");
    arrives(&mut p, "");
    p.open("agent-keys");
    p.step("agent-stop-on", "{}");
    assert!(p.state().starts_with("agent-stopping.limit"));
    m.allows(WALLET, 0);
    p.until("it goes on", |p| !p.state().starts_with("agent-stopping.limit"));
    shaped::check(&p, &mut BTreeSet::new());
}

#[test]
fn the_same_key_is_handed_to_another_computer_and_the_site_is_not_told_again() {
    let (mut p, m) = market(Set::default());
    with_market(&mut p);
    let (first, pair) = paired(&p, Seat::Buyer);
    arrives(&mut p, &format!(r#","pair":"{pair}""#));
    let seen = takes_keys(&m, 200);
    makes(&mut p);
    assert_eq!(p.open("agent-register"), "agent-keys.loading", "nothing is under way there once the site has it");
    assert_eq!(p.open("agent-done"), "agent-done.buyer");
    let Handed::Key { terms, key, .. } = &opened(&p, &first, "agent-done", "line") else { panic!("a key") };
    arrives(&mut p, &format!(r#","pair":"{pair}""#));
    assert_eq!(p.open("agent-link"), "agent-link.used");
    let secret = [0x55; 32];
    let pair = Pair { half: ag::half(&secret).expect("a half"), id: "fedcba9876543210".into(), seat: Seat::Buyer, until: p.now_ms / 1_000 + 3_000 }.link("https://eravon.shop.example");
    arrives(&mut p, &format!(r##","pair":"#{}""##, pair.split_once('#').expect("a fragment").1));
    assert_eq!(p.open("agent-link"), "agent-link.have");
    shaped::check(&p, &mut BTreeSet::new());
    assert_eq!(p.step("agent-have-go", r#"{"v":"same"}"#).goto.as_deref(), Some("agent-pass.ask"));
    p.step("agent-build", &format!(r#"{{"pin":"{PIN}"}}"#));
    assert_eq!(p.state(), "agent-done.again");
    shaped::check(&p, &mut BTreeSet::new());
    let Handed::Key { terms: t, key: k, id, .. } = &opened(&p, &secret, "agent-done", "line") else { panic!("a key") };
    assert_eq!((&t.address, &t.payout, k, id.as_str()), (&terms.address, &terms.payout, key, "fedcba9876543210"), "victim: one whose agent's computer was replaced with money in an order");
    assert!(ag::opened(&p.text("agent-done", "line"), &first).is_err(), "the computer before cannot read it");
    assert_eq!(seen.borrow().len(), 1);
}

#[test]
fn a_network_is_only_ever_added_and_the_line_for_it_has_no_key_in_it() {
    let (mut p, m) = market(Set::default());
    with_market(&mut p);
    p.site = p.site.replacen(r#""chains":{"#, r#""chains":{"8453":{"name":"Base","rpc":["https://n0.example/a","https://n1.example/a","https://n2.example/a"]},"#, 1);
    let (secret, pair) = paired(&p, Seat::Buyer);
    arrives(&mut p, &format!(r#","pair":"{pair}""#));
    let seen = takes_keys(&m, 200);
    makes(&mut p);
    p.open("agent-keys");
    p.step("agent-open", r#"{"seat":"buyer","what":"net"}"#);
    assert_eq!(p.state(), "agent-net.buyer");
    shaped::check(&p, &mut BTreeSet::new());
    assert!(!p.step("agent-net-save", &format!(r#"{{"nets":[1],"pin":"{PIN}"}}"#)).ok);
    assert_eq!(p.state(), "agent-net.none");
    p.step("agent-net-save", &format!(r#"{{"nets":[8453],"pin":"{PIN}"}}"#));
    assert_eq!(p.state(), "agent-net.done");
    shaped::check(&p, &mut BTreeSet::new());
    let Handed::Change { terms, .. } = &opened(&p, &secret, "agent-net", "net/line") else { panic!("a change with no key in it") };
    assert_eq!((terms.chains.as_slice(), terms.payout.as_str()), (&[1u64, 8453][..], REFUND));
    assert!(seen.borrow()[1].get("sig").is_none(), "an update is signed by the owner alone");
}

type Up = Rc<std::cell::Cell<bool>>;

fn keeps_receipts(m: &Market) -> Up {
    let up: Up = Rc::new(std::cell::Cell::new(true));
    let at = up.clone();
    m.answers(move |url, q| {
        let s = |k: &str| q.get(k).and_then(In::as_str).unwrap_or_default().to_string();
        match url.rsplit('/').next() {
            Some("agent-keys") => (200, format!(r#"{{"address":"{}","payout":"{}"}}"#, s("address"), s("payout"))),
            _ if !at.get() => (503, "{}".into()),
            Some("challenge") => (200, format!(r#"{{"nonce":"{}","expires":{}}}"#, "ab".repeat(16), 4_000_000_000u64)),
            _ => (200, r#"{"receipts":[],"more":false}"#.into()),
        }
    });
    up
}

fn rounds(m: &Market, key: &str) -> usize {
    m.asked.borrow().iter().filter(|(u, b)| u.ends_with("/challenge") && b.contains(key)).count()
}

fn a_buyer() -> (Page, Market, Up, String) {
    let (mut p, m) = market(Set::default());
    with_market(&mut p);
    let (_, pair) = paired(&p, Seat::Buyer);
    arrives(&mut p, &format!(r#","pair":"{pair}""#));
    let up = keeps_receipts(&m);
    makes(&mut p);
    assert_eq!(p.open("agent-done"), "agent-done.buyer");
    let inner = std::cell::RefCell::new(p.net.take().expect("a net"));
    p.net = Some(Box::new(move |url, body| {
        let q = eravon_literals::json::read(body).expect("json");
        let said = match q.get("method").and_then(In::as_str) {
            Some("eth_gasPrice") => "0x3b9aca00",
            Some("eth_estimateGas") => "0x5208",
            _ => return (inner.borrow_mut())(url, body),
        };
        let In::Int(id) = q.get("id").cloned().unwrap_or(In::Int(0)) else { return (2, 0, Vec::new()) };
        (0, 200, format!(r#"{{"id":{id},"jsonrpc":"2.0","result":"{said}"}}"#).into_bytes())
    }));
    let key = p.text("agent-done", "address");
    (p, m, up, key)
}

fn sends(m: &Market) -> bool {
    m.asked.borrow().iter().any(|(_, b)| b.contains("eth_sendRawTransaction"))
}

fn stops_with_the_site_down() -> (Page, Market, Up, String) {
    let (mut p, m, up, key) = a_buyer();
    p.open("agent-keys");
    p.passes(3_000);
    p.step("agent-open", r#"{"seat":"buyer","what":"stop"}"#);
    assert_eq!(p.state(), "agent-stop.buyer", "victim: one told nothing is open when nobody has asked");
    up.set(false);
    p.step("agent-stop-go", &format!(r#"{{"pin":"{PIN}"}}"#));
    p.until("the site does not say", |p| p.state() == "agent-stopping.stuck-site");
    assert_eq!(p.text("agent-stopping", "stop/stuck"), "site");
    shaped::check(&p, &mut BTreeSet::new());
    (p, m, up, key)
}

#[test]
fn a_site_that_says_nothing_is_asked_again_and_when_it_answers_the_stop_goes_on() {
    let (mut p, m, up, key) = stops_with_the_site_down();
    let had = rounds(&m, &key);
    for _ in 0..8 {
        p.passes(5_000);
        assert_eq!(p.state(), "agent-stopping.stuck-site", "victim: one whose agent paid for an order the chain cannot show yet, and whose old key is retired without a word of it");
    }
    assert!(rounds(&m, &key) >= had + 2 && !sends(&m));
    up.set(true);
    p.step("agent-stop-on", "{}");
    p.until("it goes on by itself", |p| p.state() == "agent-stopped.idle");
}

#[test]
fn a_key_is_stopped_without_the_site_when_its_owner_says_so() {
    let (mut p, m, up, key) = stops_with_the_site_down();
    assert!(p.step("agent-stop-unasked", "{}").ok);
    p.passes(10_000);
    assert_eq!(p.state(), "agent-stopping.stuck-fee", "victim: one whose key got out and who cannot take it back because a website is down: the change of keys itself is reached, and only the fee is short");
    shaped::check(&p, &mut BTreeSet::new());
    assert!(!sends(&m));
    let net = p.net.take();
    p.reload();
    p.net = net;
    with_market(&mut p);
    arrives(&mut p, "");
    p.unlock(PIN);
    p.open("agent-keys");
    p.step("agent-stop-on", "{}");
    p.passes(20_000);
    assert_eq!(p.state(), "agent-stopping.stuck-fee", "what he said holds after the page was loaded again");
    up.set(true);
    let had = rounds(&m, &key);
    p.step("agent-stop-on", "{}");
    p.passes(10_000);
    assert_eq!((p.state().as_str(), rounds(&m, &key)), ("agent-stopping.stuck-fee", had), "the site is not waited for again");
}

#[test]
fn the_sites_receipts_are_fetched_on_opening_and_when_asked_and_not_on_every_round() {
    let (mut p, m, _, key) = a_buyer();
    let net = p.net.take();
    p.reload();
    p.net = net;
    with_market(&mut p);
    arrives(&mut p, "");
    let had = rounds(&m, &key);
    p.unlock(PIN);
    p.open("orders");
    p.passes(20_000);
    assert_eq!(rounds(&m, &key), had + 1);
    p.passes(600_000);
    assert_eq!(rounds(&m, &key), had + 1, "not with every timed round");
    p.step("web-scan", "{}");
    p.passes(20_000);
    assert_eq!(rounds(&m, &key), had + 2);
}

#[test]
fn a_stopped_key_is_topped_up_no_more() {
    let (mut p, _m, _, key) = a_buyer();
    p.open("agent-keys");
    p.passes(3_000);
    p.step("agent-open", r#"{"seat":"buyer","what":"stop"}"#);
    p.step("agent-stop-go", &format!(r#"{{"pin":"{PIN}"}}"#));
    p.passes(10_000);
    assert_eq!(p.open("agent-stopped"), "agent-stopped.idle");
    shaped::check(&p, &mut BTreeSet::new());
    let order = format!("0x{}", "34".repeat(20));
    for more in ["topup=fee".to_string(), "topup=limit".into(), "topup=lf".into()] {
        let tail = if more == "topup=lf" { format!("&order={order}") } else { String::new() };
        arrives(&mut p, &format!(r##","topup":"#{more}&chain=1&key={key}{tail}""##));
        p.open("agent-topup");
        p.passes(8_000);
        assert_eq!(p.state(), "agent-topup.unknown", "victim: a shop that follows an old message and gives a retired key its deposit: {more}");
        shaped::check(&p, &mut BTreeSet::new());
    }
}

fn asked_for(p: &Page) -> Vec<(u64, Vec<Do>)> {
    Errand::read(p.text("agent-topup", "top/link").split_once('#').expect("a fragment").1).expect("an errand").on
}

#[test]
fn the_page_of_the_limit_reads_what_is_left_and_every_way_takes_what_was_typed() {
    let (mut p, m, key) = a_shop();
    let n = |x: u64| U256::from_u64(x * 1_000_000);
    for from in ["keys", "link"] {
        m.allows(WALLET, if from == "keys" { 150_000_000 } else { 200_000_000 });
        if from == "keys" {
            p.open("agent-keys");
            p.passes(3_000);
            p.step("agent-open", r#"{"seat":"shop","what":"limit"}"#);
        } else {
            arrives(&mut p, &format!(r##","topup":"#topup=limit&chain=1&key={key}""##));
            p.open("agent-topup");
        }
        p.until("it is read", |p| p.state() == "agent-topup.limit");
        p.passes(8_000);
        assert_eq!(p.state(), "agent-topup.limit", "victim: one told that the limit arrived when nothing was asked of his wallet: {from}");
        shaped::check(&p, &mut BTreeSet::new());
        assert!(p.text("agent-topup", "top/amt").contains(if from == "keys" { "150" } else { "200" }), "{from}: {}", p.text("agent-topup", "top/amt"));
        assert_eq!(p.text("agent-topup", "top/limit"), "200");
        assert_eq!(asked_for(&p), [(1, vec![Do::Zero, Do::Limit(n(200))])]);
        let before = p.text("agent-topup", "top/link");
        for bad in ["0", "", "-3", "many"] {
            assert!(!p.step("agent-top-limit", &format!(r#"{{"limit":"{bad}"}}"#)).ok, "{bad}");
            assert_eq!(p.text("agent-topup", "top/link"), before);
        }
        let r = p.step("agent-top-limit", r#"{"limit":"500"}"#);
        assert!(r.ok && r.goto.is_none(), "the page stays");
        assert_eq!((asked_for(&p), p.text("agent-topup", "top/limit").as_str()), (vec![(1, vec![Do::Zero, Do::Limit(n(500))])], "500"), "victim: one who typed 500, and whose phone wallet was asked for 200");
        shaped::check(&p, &mut BTreeSet::new());
    }
    assert!(p.raw("PurseSaid", r#"{"args":{"here":false}}"#).ok);
    p.passes(6_000);
    m.allows(WALLET, 500_000_000);
    p.until("the other device did it", |p| p.state() == "agent-topup.arrived");
    shaped::check(&p, &mut BTreeSet::new());
    assert!(p.text("agent-topup", "top/amt").contains("500"));
}

#[test]
fn with_nothing_asked_for_the_page_of_top_ups_is_the_page_of_keys() {
    let (mut p, _, _) = a_shop();
    arrives(&mut p, "");
    assert!(p.open("agent-topup").starts_with("agent-keys"), "victim: one who tops up, loads the page again and waits on a page nobody reads for");
}

#[test]
fn one_without_a_wallet_comes_from_a_pairing_link_and_goes_on_to_the_key() {
    let (q, _) = market(Set::default());
    let (_, pair) = paired(&q, Seat::Buyer);
    let fresh = |more: &str| {
        let mut p = Page::cold(Default::default(), eravon_web_core::Host::real());
        (p.site, p.now_ms) = (q.site.clone(), q.now_ms);
        with_market(&mut p);
        arrives(&mut p, more);
        p
    };
    let mut p = fresh(&format!(r#","pair":"{pair}""#));
    assert_eq!((p.open("start").as_str(), p.text("vault", "pending/kind").as_str()), ("start.pending", "agent"));
    p.from_words(common::STRANGER, "words");
    p.pin("RecoverWords", PIN, PIN);
    p.export();
    assert_eq!(p.open("setup-done"), "setup-done.pending", "victim: one new to it, who makes the wallet and lands on a page that forgot what he came for");
    shaped::check(&p, &mut BTreeSet::new());
    p.open("settings");
    p.step("Lock", "{}");
    assert_eq!(p.open("unlock"), "unlock.pending");
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("agent-link"));
    let mut p = fresh(&format!(r#","pair":"{}""#, pair.replace("&x=", "&x=1&y=")));
    assert_eq!((p.open("start").as_str(), p.at("vault", "pending")), ("start", In::Null), "a link that is over is not waited for");
}
