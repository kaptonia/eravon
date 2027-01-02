mod common;

use common::{Page, PIN};
use eravon_literals::json::In;
use eravon_web_core::Host;

const SITE: &str = r#"{"v":"eravon.web.site/1","chains":{"1":{"name":"Ethereum","rpc":["https://a.example"]}},"trading":true,"back":["https://shop.example/"],"api":{"notifyBind":"https://shop.example/notify/bind?from=ew"}}"#;

fn on_site(site: &str) -> Page {
    let mut p = Page::known();
    p.site = site.into();
    again(&mut p, "");
    p
}

fn again(p: &mut Page, entry: &str) {
    p.web = eravon_web_core::Web::new(p.kept.clone(), "0.0.0", Host::real());
    p.start(&format!(r#"{{"state":"none","pointer":null{entry}}}"#));
    assert!(p.unlock(PIN).ok);
}

fn comes_back(p: &mut Page, says: &str, state: &str) -> String {
    again(p, &format!(r#","notify":{{"says":"{says}","state":"{state}"}}"#));
    p.open("home");
    p.open("set-notify")
}

fn leaves(p: &mut Page) -> String {
    p.open("set-notify");
    let r = p.step("notify-bind", "{}");
    assert_eq!(r.goto.as_deref(), Some("set-notify.binding"));
    let to = r.leave.expect("an address of the site");
    let me = p.web.house().expect("open").me.clone();
    let rest = to.strip_prefix(&format!("https://shop.example/notify/bind?from=ew&address={me}&state=")).unwrap_or_else(|| panic!("{to}"));
    let (state, back) = rest.split_once("&back=").expect("where to come back to");
    assert_eq!((state.len(), back), (32, "https%3A%2F%2Feravon.shop.example%2F"));
    state.to_string()
}

fn says(p: &mut Page) -> (String, String, In) {
    p.open("home");
    let away = p.text("home", "away/notify");
    p.open("settings");
    (away, p.open("set-notify"), p.at("settings", "shown/notify/bound"))
}

#[test]
fn a_site_says_that_its_notifications_are_on_and_the_page_keeps_it() {
    let mut p = on_site(SITE);
    assert_eq!(says(&mut p), ("off".into(), "set-notify.unbound".into(), In::Bool(false)));
    let state = leaves(&mut p);
    assert_eq!(comes_back(&mut p, "on", &state), "set-notify.bound");
    again(&mut p, "");
    assert_eq!(says(&mut p), ("on".into(), "set-notify.bound".into(), In::Bool(true)), "victim: a buyer told each time that the notifications are off");
    assert_eq!(comes_back(&mut p, "no", &state), "set-notify.bound", "an answer counts once");
}

#[test]
fn a_site_that_says_no_and_a_visitor_who_does_not_come_back_leave_it_off() {
    let mut p = on_site(SITE);
    let state = leaves(&mut p);
    assert_eq!(comes_back(&mut p, "no", &state), "set-notify.bind-fail");
    p.open("settings");
    assert_eq!(p.open("set-notify"), "set-notify.unbound", "what went wrong is said once");
    leaves(&mut p);
    assert_eq!(p.open("set-notify"), "set-notify.unbound", "victim: one who came back with the browser's own key and waits before a wheel");
    again(&mut p, "");
    assert_eq!(says(&mut p), ("off".into(), "set-notify.unbound".into(), In::Bool(false)));
}

#[test]
fn an_answer_to_a_question_the_page_did_not_ask_is_not_taken() {
    let mut p = on_site(SITE);
    assert_eq!(comes_back(&mut p, "on", ""), "set-notify.bind-fail");
    let state = leaves(&mut p);
    for other in ["", "00000000000000000000000000000000"] {
        assert_eq!(comes_back(&mut p, "on", other), "set-notify.bind-fail", "victim: a buyer who waits for notifications that nobody sends, because a link of a stranger said they were on");
    }
    p.now_ms += 2 * 3_600_000;
    assert_eq!(comes_back(&mut p, "on", &state), "set-notify.bind-fail", "asked too long ago");
}

#[test]
fn a_site_without_notifications_or_with_an_address_it_may_not_send_to_offers_none() {
    for site in [SITE.replace("https://shop.example/notify/bind?from=ew", ""), SITE.replace("https://shop.example/notify/bind?from=ew", "https://elsewhere.example/bind")] {
        let mut p = on_site(&site);
        assert_eq!(says(&mut p), ("none".into(), "set-notify.site-none".into(), In::Bool(false)));
        assert_eq!(p.at("set-notify", "shown/site/notifyUrl"), In::Null);
        assert!(!p.step("notify-bind", "{}").ok);
    }
}

#[test]
fn nothing_is_asked_of_the_site_when_the_browser_did_not_keep_the_question() {
    let mut p = on_site(SITE);
    p.open("set-notify");
    p.stores = false;
    let r = p.step("notify-bind", "{}");
    assert!(r.leave.is_none() && r.goto.as_deref() == Some("set-notify.unbound"), "victim: one sent to the site and back for an answer that the page cannot know again: {r:?}");
}
