mod common;
#[path = "common/shaped.rs"]
mod shaped;

use common::*;
use eravon_literals::json::In;
use shaped::{answered, check, shape};
use std::collections::BTreeSet;

#[test]
fn every_page_and_answer_is_of_the_shape_the_screens_were_drawn_for() {
    let mut seen = BTreeSet::new();
    let mut p = Page::fresh();
    let mut go = |p: &mut Page, name: &str, args: &str| {
        let r = p.step(name, args);
        answered(p, &r);
        assert!(!r.applied.is_empty(), "{name}: {r:?}");
        check(p, &mut seen);
        r
    };
    let pin = |a: &str| format!(r#"{{"pin":"{a}","again":"{a}"}}"#);
    for s in ["start", "start.lang", "restore", "restore-words", "restore-file"] {
        p.open(s);
        go(&mut p, "SetLang", r#"{"lang":"ar"}"#);
    }
    p.open("start");
    go(&mut p, "NewIdentity", "{}");
    go(&mut p, "ShownWords", "{}");
    let words: Vec<String> = p.at("new-words", "shownWords").as_arr().expect("words").iter().map(|w| w.as_str().expect("w").to_string()).collect();
    go(&mut p, "HideWords", "{}");
    assert_eq!(p.open("new-words.leave"), "new-words.leave");
    go(&mut p, "SetLang", r#"{"lang":"en"}"#);
    p.open_with("new-check", r#"{"flow":"new"}"#);
    go(&mut p, "ConfirmIdentity", r#"{"answers":[]}"#);
    let right = p.answers(&words);
    go(&mut p, "ConfirmIdentity", &right);
    for bad in ["x", "11111111"] {
        go(&mut p, "SetPin", &pin(bad));
    }
    go(&mut p, "SetPin", &pin(PIN));
    go(&mut p, "ExportBackup", "{}");
    let file = p.given[0].1.clone();
    for (name, bytes) in [("x", b"no".to_vec()), ("y", file.clone())] {
        let f = p.pick(name, &bytes);
        go(&mut p, "PeekBackup", &format!("{{{f}}}"));
    }
    go(&mut p, "BackupStored", "{}");
    p.web.place(wanted("judge"));
    p.settle();
    for s in ["settings", "set-security", "set-passcode", "set-words", "set-recovery", "set-wipe", "wipe", "backup-file", "restore", "setup-done", "vault", "entry"] {
        if s != "vault" {
            p.open(s);
        }
        go(&mut p, "SetLang", r#"{"lang":"zh"}"#);
    }
    p.open("set-words");
    go(&mut p, "RevealWords", r#"{"pin":"Wr0ngOne"}"#);
    go(&mut p, "RevealWords", &pin(PIN));
    p.open("set-recovery");
    go(&mut p, "recovery-download", "{}");
    go(&mut p, "recovery-download", &pin(PIN));
    p.takes = false;
    go(&mut p, "recovery-download", "{}");
    go(&mut p, "recovery-download", &pin(PIN));
    p.takes = true;
    p.open("set-passcode");
    go(&mut p, "ChangePin", &format!(r#"{{"old":"{PIN}","next":"{OTHER_PIN}","again":"{OTHER_PIN}"}}"#));
    assert_eq!(go(&mut p, "recovery-download", "{}").goto.as_deref(), Some("set-recovery.saved"));
    p.open("settings");
    go(&mut p, "Lock", "{}");
    for _ in 0..5 {
        p.open("unlock");
        go(&mut p, "Unlock", r#"{"pin":"Wr0ngOne"}"#);
    }
    for s in ["forgot", "wipe"] {
        p.open(s);
        go(&mut p, "SetLang", r#"{"lang":"zh"}"#);
    }
    p.open_with("restore-file", r#"{"flow":"locked"}"#);
    let f = p.pick("y", &file);
    go(&mut p, "PickBackup", &format!(r#"{{"name":"y","size":1,{f}}}"#));
    go(&mut p, "PeekBackup", r#"{"password":"Wr0ngOne"}"#);
    go(&mut p, "PeekBackup", &format!(r#"{{"password":"{PIN}"}}"#));
    go(&mut p, "RestoreBackup", r#"{"how":"locked"}"#);
    p.open("set-wipe");
    go(&mut p, "wipe", &pin(PIN));
    assert!(seen.len() > 45, "{} states: {seen:?}", seen.len());
}

fn taken(p: &mut Page, name: &str, args: &str) -> eravon_web_core::Reply {
    let (screen, state) = (p.here.clone(), p.state());
    let sub = state.split_once('.').map_or("", |(_, s)| s).to_string();
    let s = shape();
    let step = s.get("pages").and_then(|v| v.get(&screen)).and_then(|v| v.get("steps")).and_then(|v| v.get(name)).unwrap_or_else(|| panic!("{screen} has no step {name}"));
    let fits = step.get("at").is_none_or(|a| a.as_str() == Some("*") || a.as_arr().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(&sub))));
    assert!(fits, "victim: one whose key does nothing there: {name} at {state}");
    let r = p.step(name, args);
    answered(p, &r);
    r
}

#[test]
fn every_page_of_messages_addresses_and_evidence_is_of_the_shape_the_screens_were_drawn_for() {
    let mut seen = BTreeSet::new();
    let mut p = Page::known();
    assert!(p.place("judge").ok);
    let all = ["set-stations", "set-station-add", "ship-book", "ship-form", "ship-country", "ship-region", "ship-send", "msg-inbox", "chat", "chat-member", "chat-delivery", "chat-close", "evidence", "evidence-outbox"];
    let look = |p: &mut Page, seen: &mut BTreeSet<String>, m: &str| {
        for s in all {
            let args = match s {
                "chat-delivery" => format!(r#"{{"n":0,"m":"{m}"}}"#),
                "set-station-add" => r#"{"kind":"files"}"#.to_string(),
                _ => r#"{"n":0}"#.to_string(),
            };
            p.open_with(s, &args);
            check(p, seen);
        }
    };
    look(&mut p, &mut seen, "");
    p.open("set-stations");
    taken(&mut p, "set-messages", r#"{"on":true}"#);
    look(&mut p, &mut seen, "");
    common::on_chain(&p, 1);
    p.open("ship-form");
    let f = r#"{"fields":{"label":"Home","country":"CN","name":"Lin","phone":"13800138000","region":"","line1":"1 Road"},"default":true}"#;
    for f in [f.to_string(), f.replace(r#""region":"""#, r#""region":"广东省 Guangdong","city":"深圳市","district":"南山区""#)] {
        taken(&mut p, "shipto-add", &f);
        check(&p, &mut seen);
    }
    p.open_with("ship-send", r#"{"n":0}"#);
    check(&p, &mut seen);
    taken(&mut p, "shipto-send", r#"{"label":"Home"}"#);
    for hidden in ["false", "true"] {
        p.open_with("chat", r#"{"n":0}"#);
        taken(&mut p, "msg-send", &format!(r#"{{"hidden":{hidden},"text":"when does it come"}}"#));
        check(&p, &mut seen);
    }
    let f = p.pick("photo.png", &[7; 90]);
    taken(&mut p, "msg-send-file", &format!(r#"{{"name":"photo.png","size":90,{f}}}"#));
    let id = p.at("chat", "shown/list/messages").as_arr().expect("messages")[1].get("id").and_then(In::as_str).expect("an id").to_string();
    look(&mut p, &mut seen, &id);
    for (step, args) in [("msg-line", r#"{"line":"judge"}"#), ("msg-mute", r#"{"on":true}"#), ("msg-pick", "{}"), ("msg-pick", r#"{"off":true}"#)] {
        p.open_with("chat", r#"{"n":0}"#);
        taken(&mut p, step, args);
        check(&p, &mut seen);
    }
    for (screen, on) in [("chat-close", false), ("chat", true)] {
        p.open_with(screen, r#"{"n":0}"#);
        taken(&mut p, "msg-receiving", &format!(r#"{{"on":{on}}}"#));
        check(&p, &mut seen);
    }
    p.open_with("evidence", r#"{"n":0}"#);
    let f = p.pick("photo.png", &[7; 90]);
    for (step, args) in [("ev-pick", format!(r#"{{"files":[{{"name":"photo.png","size":90,{f}}}]}}"#)), ("bo-evidence-open", r#"{"note":""}"#.to_string())] {
        taken(&mut p, step, &args);
        check(&p, &mut seen);
    }
    p.open_with("evidence", r#"{"n":0}"#);
    taken(&mut p, "ev-pick", r#"{"remove":0}"#);
    check(&p, &mut seen);
    for s in ["chat.fail-chain-unread", "chat.relay-down", "msg-inbox.relay-down", "ship-send.ok", "evidence.review", "ship-form.bad", "chat-delivery.failed", "set-stations.unreachable"] {
        assert!(seen.contains(s), "{s} was not seen: {seen:?}");
    }
}
