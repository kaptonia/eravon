mod common;

use common::{Page, PHRASE, PIN};
use eravon_casepost::table::{set_stations, Stations};
use eravon_literals::json::In;
use eravon_web_core::{Host, What};

#[test]
fn a_site_that_names_its_own_stations_is_heard_there_and_a_bad_name_is_no_site() {
    let site = |relays: &str| format!(r#"{{"v":"eravon.web.site/1","chains":{{"1":{{"name":"Ethereum","rpc":["https://a.example"]}}}},"trading":true,"relays":{relays},"fileHosts":["https://files.shop.example/"]}}"#);
    let mut p = Page::cold(Default::default(), Host::real());
    p.site = site(r#"["wss://relay.shop.example"]"#);
    p.start(r#"{"state":"none","pointer":null}"#);
    p.from_words(PHRASE, "words");
    p.pin("RecoverWords", PIN, PIN);
    p.open("set-stations");
    p.step("set-messages", r#"{"on":true}"#);
    let urls = |p: &Page, k: &str| p.at("set-stations", &format!("shown/post/{k}")).as_arr().expect("a list").iter().map(|r| r.get("url").and_then(In::as_str).expect("one").to_string()).collect::<Vec<_>>();
    assert_eq!((urls(&p, "inbox"), urls(&p, "files")), (vec!["wss://relay.shop.example".to_string()], vec!["https://files.shop.example".to_string()]), "victim: a shop whose buyers are heard nowhere its page may reach");
    p.passes(2_000);
    assert!(p.asked.iter().any(|a| matches!(&a.what, What::Open { url, .. } if url.starts_with("wss://relay.shop.example"))));
    p.open("set-station-add");
    p.step("set-inbox-add", r#"{"url":"wss://mine.example"}"#);
    set_stations(Some(Stations { directory: vec!["wss://own.example".into()], inbox: vec!["wss://own.example".into()], files: vec!["https://own.example".into()] }));
    p.site = site("[]");
    p.reload();
    p.unlock(PIN);
    p.open("set-stations");
    let now = urls(&p, "inbox");
    assert!(now.contains(&"wss://mine.example".to_string()) && now.contains(&"wss://own.example".to_string()) && !now.contains(&"wss://relay.shop.example".to_string()), "{now:?}");
    p.open("settings");
    let all = String::from_utf8(eravon_literals::json::write(&p.web.page("settings").expect("a page"))).expect("text");
    assert!(all.contains("\"stations\"") && all.contains("\"ship\"") && all.contains("\"security\""), "{all}");
    let mut p = Page::cold(Default::default(), Host::real());
    p.site = site(r#"["http://plain.example"]"#);
    let r = p.raw("Start", &format!(r#"{{"args":{{"site":{},"entry":null,"lang":"zh"}}}}"#, p.site.clone()));
    assert!(!r.ok, "a site whose settings do not read");
}
