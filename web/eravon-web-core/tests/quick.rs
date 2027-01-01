mod common;
#[path = "common/shaped.rs"]
mod shaped;

use common::{Page, OTHER_PIN, PHRASE, PIN};
use eravon_literals::json::In;
use eravon_web_core::Host;
use std::collections::BTreeSet;

const ID: &str = "00ff10ab";

fn able() -> Page {
    let mut p = Page::cold(Default::default(), Host::real());
    p.quick = true;
    p.start(r#"{"state":"none","pointer":null}"#);
    p
}

fn secret(n: u8) -> String {
    format!("[{}]", vec![n.to_string(); 32].join(","))
}

fn made(n: u8) -> String {
    format!(r#"{{"id":"{ID}","salt":"{}","secret":{}}}"#, "07".repeat(32), secret(n))
}

fn fits(p: &Page) {
    shaped::check(p, &mut BTreeSet::new());
}

fn with_quick() -> Page {
    let mut p = able();
    assert_eq!(p.from_words(PHRASE, "words").goto.as_deref(), Some("passcode-set"));
    assert_eq!(p.pin("RecoverWords", PIN, PIN).goto.as_deref(), Some("quick-unlock"));
    fits(&p);
    assert_eq!(p.step("QuickEnable", "{}").goto.as_deref(), Some("quick-unlock.busy"));
    assert_eq!(p.step("QuickMade", &made(9)).goto.as_deref(), Some("quick-unlock.done"));
    fits(&p);
    assert_eq!(p.step("QuickNext", "{}").goto.as_deref(), Some("restore-scan.scanning"));
    p.open("backup-file");
    p.export();
    p
}

fn locked(p: &mut Page) {
    p.open("settings");
    p.step("Lock", "{}");
}

#[test]
fn the_right_face_opens_and_a_wrong_one_opens_nothing() {
    let mut p = with_quick();
    assert_eq!((p.text("vault", "quick"), p.text("vault", "sealed/id")), ("on".into(), ID.into()));
    locked(&mut p);
    assert_eq!(p.state(), "unlock.quick");
    fits(&p);
    assert_eq!(p.step("QuickUnlock", "{}").goto.as_deref(), Some("unlock.quick-busy"));
    assert_eq!(p.step("QuickSecret", &format!(r#"{{"secret":{}}}"#, secret(9))).goto.as_deref(), Some("home"));
    assert_ne!(p.at("vault", "anchor"), In::Null);
    locked(&mut p);
    p.step("QuickUnlock", "{}");
    assert_eq!(p.step("QuickSecret", &format!(r#"{{"secret":{}}}"#, secret(8))).goto.as_deref(), Some("unlock.quick-gone"), "victim: a buyer whose sealed key another credential opens");
    fits(&p);
    assert!(!p.kept.contains_key("quick"), "what opens nothing is not offered again");
    assert_eq!(p.text("vault", "quick"), "off");
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("home"), "the passcode is as it was");
}

#[test]
fn a_face_not_taken_and_a_browser_that_gives_no_key_are_told_apart() {
    let mut p = with_quick();
    locked(&mut p);
    p.step("QuickUnlock", "{}");
    assert_eq!(p.step("QuickRefused", r#"{"why":"missed"}"#).goto.as_deref(), Some("unlock.quick-fail"));
    assert!(p.kept.contains_key("quick"));
    assert_eq!(p.step("UsePin", "{}").goto.as_deref(), Some("unlock"));
    p.open("unlock");
    p.step("QuickUnlock", "{}");
    assert_eq!(p.step("QuickRefused", r#"{"why":"no-seal"}"#).goto.as_deref(), Some("unlock.quick-gone"));
    assert!(!p.kept.contains_key("quick"));
    let mut p = able();
    p.from_words(PHRASE, "words");
    p.pin("RecoverWords", PIN, PIN);
    p.step("QuickEnable", "{}");
    assert_eq!(p.step("QuickRefused", r#"{"why":"no-seal"}"#).goto.as_deref(), Some("quick-unlock.fail"));
    assert!(!p.kept.contains_key("quick"));
    assert_eq!(p.step("QuickSkip", "{}").goto.as_deref(), Some("restore-scan.scanning"));
}

#[test]
fn five_wrong_passcodes_shut_the_face_out_too() {
    let mut p = with_quick();
    locked(&mut p);
    for _ in 0..5 {
        p.unlock(OTHER_PIN);
    }
    assert_eq!(p.state(), "unlock.dead");
    assert_eq!(p.at("vault", "sealed"), In::Null);
    p.step("QuickUnlock", "{}");
    p.step("QuickSecret", &format!(r#"{{"secret":{}}}"#, secret(9)));
    assert_eq!(p.open("home"), "unlock.dead", "victim: one whose lost phone opens to a face after the passcode was guessed away");
}

#[test]
fn turned_off_cleared_or_made_anew_nothing_of_it_is_left() {
    let mut p = with_quick();
    p.open("set-security");
    p.step("DropQuick", "{}");
    assert!(!p.kept.contains_key("quick"));
    assert!(!p.step("SetQuick", &format!(r#"{{"on":true,"pin":"{OTHER_PIN}"}}"#)).ok);
    assert!(!p.step("QuickMade", &made(9)).ok || !p.kept.contains_key("quick"), "victim: one whose page was left open and given another's face");
    assert!(p.step("SetQuick", &format!(r#"{{"on":true,"pin":"{PIN}"}}"#)).ok);
    assert!(p.step("QuickMade", &made(5)).ok);
    assert!(p.kept.contains_key("quick"));
    fits(&p);
    p.open("set-passcode");
    p.step("ChangePin", &format!(r#"{{"old":"{PIN}","next":"{OTHER_PIN}","again":"{OTHER_PIN}"}}"#));
    locked(&mut p);
    p.step("QuickUnlock", "{}");
    assert_eq!(p.step("QuickSecret", &format!(r#"{{"secret":{}}}"#, secret(5))).goto.as_deref(), Some("home"), "a new passcode leaves it as it is");
    p.open("wipe");
    p.step("Wipe", &format!(r#"{{"pin":"{OTHER_PIN}"}}"#));
    assert!(p.kept.is_empty(), "{:?}", p.kept.keys());
}

#[test]
fn a_browser_that_cannot_is_not_asked() {
    let p = Page::known();
    assert_eq!((p.text("vault", "quick"), p.at("vault", "sealed")), ("none".into(), In::Null));
}
