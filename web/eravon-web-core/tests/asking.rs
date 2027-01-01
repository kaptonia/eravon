mod common;
#[path = "common/shaped.rs"]
mod shaped;

use common::{Page, NOW, PHRASE, PIN};
use eravon_literals::json::{self, In};
use eravon_web_core::Host;
use std::collections::BTreeSet;

const SAID: &str = include_str!("../../../crates/eravon-buyer/tests/fixtures/site-asks.json");

fn site(back: &str) -> String {
    format!(r#"{{"v":"eravon.web.site/1","chains":{{"1":{{"name":"Ethereum","rpc":["https://a.example"]}}}},"back":["{back}"],"trading":true}}"#)
}

fn came(query: &str, back: &str, known: bool) -> Page {
    let mut p = Page::cold(Default::default(), Host::real());
    p.site = site(back);
    let entry = format!(r#"{{"state":"none","pointer":null,"query":{}}}"#, common::quoted(query));
    p.start(&entry);
    if known {
        p.from_words(PHRASE, "words");
        p.pin("RecoverWords", PIN, PIN);
        p.export();
    }
    p
}

fn rows() -> Vec<In> {
    json::read(SAID.as_bytes()).expect("reads").as_arr().expect("rows").to_vec()
}

fn of(r: &In, k: &str) -> String {
    r.get(k).and_then(In::as_str).unwrap_or_else(|| panic!("{k}")).to_string()
}

#[test]
fn the_page_signs_what_the_app_does_and_goes_back_the_same_way() {
    for r in rows() {
        let link = of(&r, "link");
        let (kind, rest) = link.strip_prefix("eravon://").and_then(|l| l.split_once('?')).expect("a link");
        let page = format!("ask-{kind}");
        let mut p = came(&format!("?ask={kind}&{rest}"), "https://shop.example/", true);
        assert_eq!(p.open(&page), page);
        shaped::check(&p, &mut BTreeSet::new());
        assert_eq!(p.text(&page, "ask/site"), "shop.example");
        assert!(p.step("web-answer", r#"{"v":"go"}"#).leave.is_none());
        assert_eq!(p.state(), format!("{page}.back"));
        shaped::check(&p, &mut BTreeSet::new());
        assert_eq!(p.step("ask-return", "{}").leave.as_deref(), Some(of(&r, "back").as_str()), "victim: a buyer a site knows by other bytes than the app gives it");
    }
}

#[test]
fn what_is_late_malformed_or_from_elsewhere_is_not_signed() {
    let link = of(&rows()[0], "link");
    let rest = link.split_once('?').expect("a link").1.to_string();
    let late = rest.replace(&format!("x={}", NOW + 600), &format!("x={}", NOW - 1));
    let far = rest.replace(&format!("x={}", NOW + 600), &format!("x={}", NOW + 9_000));
    let plain = eravon_terms::form::b64url_encode(b"http://shop.example/in");
    let secure = rest.split('&').find(|p| p.starts_with("back=")).expect("a way back").to_string();
    for (q, back, known, state, code) in [
        (late.as_str(), "https://shop.example/", true, "ask-login.expired", "E_LOGIN_EXPIRED"),
        (far.as_str(), "https://shop.example/", true, "ask-login.bad", "E_LOGIN_LINK_FORM"),
        (rest.as_str(), "https://other.example/", true, "ask-login.stranger", "E_WEB_BACK_NOT_LISTED"),
        (rest.as_str(), "https://shop.example/elsewhere", true, "ask-login.stranger", "E_WEB_BACK_NOT_LISTED"),
        (rest.replace(&secure, &format!("back={plain}")).as_str(), "https://shop.example/", true, "ask-login.bad", "E_LOGIN_LINK_FORM"),
        ("n=short&x=1", "https://shop.example/", true, "ask-login.bad", "E_LOGIN_LINK_FORM"),
        (format!("{rest}&a=0x{}", "1".repeat(40)).as_str(), "https://shop.example/", true, "ask-login.not-held", "E_LOGIN_NOT_HELD"),
        (rest.as_str(), "https://shop.example/", false, "ask-login.no-wallet", ""),
    ] {
        let mut p = came(&format!("ask=login&{q}"), back, known);
        assert_eq!(p.open("ask-login"), state, "{q}");
        shaped::check(&p, &mut BTreeSet::new());
        let r = p.step("web-answer", r#"{"v":"go"}"#);
        assert_eq!(r.fault.map(|f| f.code).unwrap_or_default(), code);
        assert!(p.step("ask-return", "{}").leave.is_none(), "victim: a buyer signed in somewhere by a link he did not ask for: {q}");
    }
}

#[test]
fn a_locked_page_and_one_without_a_wallet_come_back_to_the_question() {
    let link = of(&rows()[0], "link");
    let q = format!("ask=login&{}", link.split_once('?').expect("a link").1);
    let mut p = came(&q, "https://shop.example/", true);
    p.open("settings");
    p.step("Lock", "{}");
    assert_eq!(p.open("ask-login"), "ask-login.locked");
    assert!(!p.step("web-answer", r#"{"v":"go"}"#).ok);
    p.open("unlock");
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("ask-login"));
    p.step("web-back-site", "{}");
    assert_eq!(p.at("vault", "pending"), In::Null);
    let mut p = came(&q, "https://shop.example/", false);
    assert_eq!((p.open("start"), p.text("vault", "pending/kind"), p.text("vault", "pending/title")), ("start.pending".into(), "login".into(), "shop.example".into()));
    p.from_words(PHRASE, "words");
    p.pin("RecoverWords", PIN, PIN);
    assert_eq!(p.open("ask-login"), "ask-login");
}

#[test]
fn a_locked_page_does_not_say_whose_address_it_is() {
    let row = rows().into_iter().find(|r| of(r, "link").starts_with("eravon://prove?")).expect("an address to prove");
    let rest = of(&row, "link").split_once('?').expect("a link").1.to_string();
    let mine = rest.split('&').find_map(|p| p.strip_prefix("a=")).expect("an address").to_string();
    let other = rest.replace(&mine, &format!("0x{}", "1".repeat(40)));
    let mut p = came("", "https://shop.example/", true);
    p.site = site("https://shop.example/").replacen('{', r#"{"market":"https://shop.example","#, 1);
    p.start(&format!(r#"{{"state":"none","pointer":null,"query":{}}}"#, common::quoted(&format!("ask=prove&{other}"))));
    p.open("settings");
    p.step("Lock", "{}");
    assert_eq!(p.open("ask-prove"), "ask-prove.locked", "victim: one whose Grok Bot key it is, told that this device does not hold it");
    shaped::check(&p, &mut BTreeSet::new());
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("ask-prove.not-held"));
}
