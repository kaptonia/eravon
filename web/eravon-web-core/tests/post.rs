mod common;

use common::{on_chain, quoted, Page, PIN};
use eravon_literals::json::{read, In};
use eravon_shipto::{Address, Field, Words};
use eravon_web_core::say::Lang;
use eravon_web_core::What;
use eravon_web_post::ship::Says;

fn fields(line1: &str, phone: &str, label: &str) -> String {
    format!(r#"{{"fields":{{"label":{},"country":"GB","name":"Xiaoman Lin","phone":{},"line1":{},"city":"London","postcode":"SW1A 1AA"}},"default":true}}"#, quoted(label), quoted(phone), quoted(line1))
}

fn rows(p: &Page) -> Vec<String> {
    p.at("ship-book", "ship/rows").as_arr().expect("rows").iter().map(|r| r.get("label").and_then(In::as_str).expect("a label").to_string()).collect()
}

fn inside() -> Page {
    Page::known()
}

fn bought() -> Page {
    let mut p = inside();
    assert!(p.place("judge").ok);
    p
}

#[test]
fn an_address_is_kept_only_when_the_browser_took_it_and_none_of_it_lies_open_there() {
    let mut p = inside();
    assert_eq!(p.open("ship-book"), "ship-book.empty");
    assert_eq!(p.open("ship-form"), "ship-form.new-first");
    assert_eq!(p.step("shipto-add", &fields("", "7700 900123", "Home")).goto.as_deref(), Some("ship-form.bad"));
    assert!(!p.text("ship-form", "form/bad/line1").is_empty() && !p.text("ship-form", "form/fields/name").is_empty(), "victim: one who left a cell empty and has to fill the whole sheet again");
    p.stores = false;
    assert_eq!(p.step("shipto-add", &fields("1 Example Street", "7700 900123", "Home")).goto.as_deref(), Some("ship-form.save-fail"));
    assert!(p.web.house().expect("open").ship_book().rows.is_empty(), "victim: a buyer shown an address that is gone with the page");
    p.stores = true;
    assert_eq!(p.step("shipto-add", &fields("1 Example Street", "7700 900123", "Home")).goto.as_deref(), Some("ship-book.ok"));
    assert_eq!(p.open("ship-form"), "ship-form.new");
    assert_eq!(p.step("shipto-add", &fields("2 Example Street", "7700 900123", "Home")).goto.as_deref(), Some("ship-form.named"));
    assert_eq!(p.step("shipto-add", &fields("2 Example Street", "7700 900123", "Work")).goto.as_deref(), Some("ship-book.ok"));
    assert_eq!(rows(&p), ["Home", "Work"]);
    assert_eq!(p.open_with("ship-form", r#"{"i":0}"#), "ship-form.edit");
    assert_eq!(p.text("ship-form", "form/fields/line1"), "1 Example Street");
    assert_eq!(p.step("shipto-edit", &fields("3 Example Street", "7700 900123", "Flat")).goto.as_deref(), Some("ship-book.ok"));
    assert_eq!(rows(&p), ["Flat", "Work"]);
    assert_eq!(p.step("shipto-auto", r#"{"on":true}"#).goto.as_deref(), Some("ship-book.auto-on"));
    for (k, v) in &p.kept {
        for word in ["Example", "Xiaoman", "SW1A", "900123", "Flat"] {
            assert!(!k.contains(word) && !v.windows(word.len()).any(|w| w == word.as_bytes()), "victim: one whose browser store is read by another: {word} under {k}");
        }
    }
    p.reload();
    assert!(p.unlock(PIN).ok);
    assert_eq!(p.open("ship-book"), "ship-book.auto-on");
    assert_eq!(rows(&p), ["Flat", "Work"]);
    p.open_with("ship-form", r#"{"i":0}"#);
    assert_eq!(p.step("shipto-remove", "{}").goto.as_deref(), Some("ship-book.ok"));
    assert_eq!(rows(&p), ["Work"]);
}

#[test]
fn a_country_picked_for_a_new_address_changes_its_cells_and_keeps_what_was_typed() {
    let mut p = inside();
    p.open("ship-form");
    let cells = |p: &Page| p.at("ship-form", "form/cells").as_arr().expect("cells").iter().map(|c| c.get("field").and_then(In::as_str).expect("a field").to_string()).collect::<Vec<_>>();
    assert!(cells(&p).contains(&"district".to_string()));
    p.open("ship-country");
    assert!(p.at("ship-country", "countries").as_arr().expect("countries").len() > 200);
    let typed = fields("1 Example Street", "7700 900123", "Home");
    let pick = |field: &str, value: &str| format!(r#"{{"field":"{field}","value":"{value}",{}"#, &typed[1..]);
    assert_eq!(p.step("shipto-pick", &pick("country", "JP")).how, Some(eravon_web_core::web::How::Back));
    assert_eq!((p.text("ship-form", "form/dial"), p.text("ship-form", "form/fields/name")), ("81".to_string(), "Xiaoman Lin".to_string()));
    assert!(!cells(&p).contains(&"district".to_string()));
    assert_eq!(p.open("ship-form"), "ship-form.new-first", "coming back from the list of countries does not start the sheet over");
    assert_eq!(p.text("ship-form", "form/fields/country"), "JP");
}

#[test]
fn an_address_reads_word_for_word_as_the_app_sends_it_in_every_language() {
    let v = read(include_bytes!("fixtures/ship-letters.json")).expect("reads");
    let said = |v: &In, k: &str, i: usize| v.get(k).and_then(In::as_arr).expect("six")[i].as_str().expect("a text").to_string();
    for (i, l) in [Lang::Zh, Lang::En, Lang::Es, Lang::Ar, Lang::Fr, Lang::Id].into_iter().enumerate() {
        for a in v.get("addresses").and_then(In::as_arr).expect("addresses") {
            let f = a.get("fields").expect("fields");
            let text = |k: &str| f.get(k).and_then(In::as_str).unwrap_or_default().to_string();
            let mut at = Address { dial: text("dial"), ..Address::default() };
            for x in Field::ALL {
                *at.slot(x) = text(x.word());
            }
            for (k, again) in [("first", false), ("again", true)] {
                let made = eravon_shipto::write(&at, &Words { tongue: l.tongue(), head: l.head(again), label: &|x| l.label(x) }, again);
                assert_eq!(made, said(a, k, i), "victim: a seller who gets an address the page wrote otherwise than the app: {l:?}");
                assert_eq!(eravon_shipto::read(&made).expect("reads back").line1, at.line1);
            }
        }
        use eravon_casepost::hidden::Of;
        for (of, m) in [Of::Address, Of::File, Of::Message].into_iter().zip(v.get("marks").and_then(In::as_arr).expect("marks")) {
            let want: Vec<&str> = m.as_arr().expect("six")[i].as_arr().expect("two").iter().map(|x| x.as_str().expect("a text")).collect();
            let b = l.before(of);
            assert_eq!([b.sign.as_str(), b.print.as_str()], want[..], "{l:?}");
        }
    }
}

#[test]
fn messages_are_off_until_turned_on_and_a_station_is_asked_only_then() {
    let mut p = bought();
    assert_eq!(p.open("msg-inbox"), "msg-inbox.not-set-up");
    assert_eq!(p.open("set-stations"), "set-stations.off");
    assert!(!p.asked.iter().any(|a| matches!(a.what, eravon_web_core::What::Open { .. } | eravon_web_core::What::Put { .. } | eravon_web_core::What::Get { .. } | eravon_web_core::What::Head { .. })), "victim: one who never turned messages on and whose page talks to stations");
    assert!(p.step("set-messages", r#"{"on":true}"#).ok);
    p.rests();
    assert!(p.asked.iter().any(|a| matches!(&a.what, What::Open { url, .. } if url.starts_with("wss://"))));
    assert_eq!(p.state(), "set-stations.unreachable", "victim: one who waits before a page that says it is still looking");
    assert_eq!(p.open("set-stations"), "set-stations.unreachable");
    p.open_with("set-station-add", r#"{"kind":"inbox"}"#);
    assert_eq!(p.step("set-inbox-add", r#"{"url":"relay-d"}"#).goto.as_deref(), Some("set-station-add.bad"));
    assert_eq!(p.text("set-station-add", "stationAdd/url"), "relay-d");
    assert!(p.step("set-inbox-add", r#"{"url":"wss://relay-d.example"}"#).ok);
    assert_eq!(p.step("set-inbox-add", r#"{"url":"wss://relay-d.example"}"#).goto, None, "the sheet closed");
    p.reload();
    assert!(p.unlock(PIN).ok);
    p.open("set-stations");
    let urls: Vec<String> = p.at("set-stations", "shown/post/inbox").as_arr().expect("stations").iter().map(|r| r.get("url").and_then(In::as_str).expect("a url").to_string()).collect();
    assert!(urls.contains(&"wss://relay-d.example".to_string()), "{urls:?}");
    assert!(p.step("set-messages", r#"{"on":false}"#).ok);
    assert_eq!(p.open("msg-inbox"), "msg-inbox.master-off");
}

#[test]
fn a_chat_whose_case_was_not_read_says_so_and_one_that_was_sends_what_it_stored() {
    let mut p = bought();
    p.open("set-stations");
    p.step("set-messages", r#"{"on":true}"#);
    assert_eq!(p.open_with("chat", r#"{"n":0}"#), "chat.fail-chain-unread");
    assert!(!p.text("chat", "shown/lines/said").is_empty());
    assert_eq!(p.open_with("chat", r#"{"n":7}"#), "chat.fail-no-case");
    on_chain(&p, 1);
    p.open_with("chat", r#"{"n":0}"#);
    p.stores = false;
    assert_eq!(p.step("msg-send", r#"{"hidden":false,"text":"never kept"}"#).goto.as_deref(), Some("chat.msg-unsent"));
    assert_eq!(p.text("chat", "shown/unsent"), "never kept", "victim: one whose words are gone from the sheet and were never sent");
    p.stores = true;
    assert!(p.step("msg-send", r#"{"hidden":false,"text":"kept first"}"#).ok);
    let said = |p: &Page| p.at("chat", "shown/list/messages").as_arr().expect("messages").iter().map(|m| m.get("text").and_then(In::as_str).unwrap_or_default().to_string()).collect::<Vec<_>>();
    assert_eq!(said(&p), ["kept first"]);
    assert!(!p.asked.iter().any(|a| matches!(&a.what, What::Say { text, .. } if text.contains("never kept"))));
    assert!(p.kept.keys().any(|k| k.starts_with("post/")) && !p.kept.values().any(|v| v.windows(5).any(|w| w == b"first")), "victim: one whose browser store is read by another");
    p.reload();
    assert!(p.unlock(PIN).ok);
    on_chain(&p, 1);
    p.open_with("chat", r#"{"n":0}"#);
    assert_eq!(said(&p), ["kept first"]);
    p.open("settings");
    let open = p.asked.iter().filter(|a| matches!(a.what, What::Open { .. })).count();
    p.step("Lock", "{}");
    p.now_ms += 600_000;
    p.rests();
    assert_eq!(p.asked.iter().filter(|a| matches!(a.what, What::Open { .. })).count(), open, "victim: one who locked the page and left the seat");
}

#[test]
fn an_address_waits_for_a_judge_and_goes_hidden_from_the_judge() {
    let mut p = bought();
    p.open("set-stations");
    p.step("set-messages", r#"{"on":true}"#);
    p.open("ship-form");
    p.step("shipto-add", &fields("1 Example Street", "7700 900123", "Home"));
    on_chain(&p, 0);
    assert_eq!(p.open_with("ship-send", r#"{"n":0}"#), "ship-send.not-ready");
    on_chain(&p, 1);
    assert_eq!(p.open_with("ship-send", r#"{"n":0}"#), "ship-send.ok");
    assert_eq!(p.step("shipto-send", r#"{"label":"Home"}"#).goto.as_deref(), Some("chat.ship-card"));
    let list = p.at("chat", "shown/list/messages");
    let m = &list.as_arr().expect("messages")[0];
    assert_eq!(m.get("shipTo").and_then(|s| s.get("current")), Some(&In::Bool(true)));
    assert_eq!(m.get("hidden").and_then(|h| h.get("of")).and_then(In::as_str), Some("address"), "victim: a buyer whose street the judge reads");
    assert_eq!(p.open_with("ship-send", r#"{"n":0}"#), "ship-send.replaces");
}

#[test]
fn evidence_is_listed_and_stops_where_the_chain_begins() {
    let mut p = bought();
    assert_eq!(p.open_with("evidence", r#"{"n":0}"#), "evidence.empty");
    let pick = |p: &mut Page, name: &str, bytes: &[u8]| {
        let f = p.pick(name, bytes);
        p.step("ev-pick", &format!(r#"{{"files":[{{"name":{},"size":{},{f}}}]}}"#, quoted(name), bytes.len())).goto.unwrap_or_default()
    };
    assert_eq!(pick(&mut p, "照片.png", b"x"), "evidence.name-bad");
    assert_eq!(p.text("evidence", "evidence/bad"), "照片.png");
    assert_eq!(pick(&mut p, "photo.png", &[7; 900]), "evidence.picked");
    assert_eq!(p.step("bo-evidence-open", r#"{"note":"the box was torn"}"#).goto.as_deref(), Some("evidence.review"));
    let r = p.step("bo-commit", "{}");
    assert!(!r.ok || r.goto.as_deref() != Some("evidence.done"), "victim: a party told the evidence is on the chain when nothing was sent: {r:?}");
    assert_eq!(p.open_with("evidence-outbox", r#"{"n":0}"#), "evidence-outbox.empty");
}

#[test]
fn the_page_locks_while_a_station_is_still_being_asked() {
    let mut p = inside();
    p.open("set-stations");
    p.step("set-messages", r#"{"on":true}"#);
    for by_itself in [false, true] {
        let asked = r#"{"args":{},"at":{"screen":"set-stations","state":"","args":{}}}"#.as_bytes();
        assert!(p.web.step("msg-status", asked, p.now_ms).more);
        let t = p.web.tick(p.now_ms);
        assert!(t.done == eravon_web_core::Done::No && !t.ask.is_empty(), "a file server is asked and has not answered");
        let dropped: Vec<u64> = if by_itself {
            p.now_ms += 24 * 3_600_000;
            (0..2).flat_map(|_| p.web.tick(p.now_ms).drop).collect()
        } else {
            assert!(p.web.step("Lock", b"{}", p.now_ms).reply.ok);
            p.web.tick(p.now_ms).drop
        };
        assert!(t.ask.iter().all(|a| dropped.contains(&a.ticket)), "{dropped:?}");
        assert!(p.web.house().is_none(), "victim: one who pressed Lock while a file server kept them waiting, and left the seat");
        assert!(p.unlock(PIN).ok);
        p.open("set-stations");
    }
}
