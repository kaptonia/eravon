mod common;

use common::*;
use eravon_web_core::web::Standing;
use eravon_web_core::{Done, Host, Web};

fn holds(p: &Page, secret: &[u8]) -> bool {
    p.kept.iter().any(|(k, b)| [k.as_bytes(), b].iter().any(|b| b.windows(secret.len()).any(|w| w == secret)))
}

#[test]
fn an_identity_made_here_is_closed_on_arrival_and_nothing_secret_lies_in_the_browser() {
    let mut p = Page::fresh();
    let words = p.made();
    assert!(p.seen.contains(&"passcode-set.busy".to_string()), "something is shown while the passcode is worked on: {:?}", p.seen);
    let entropy = eravon_galeed::words::entropy(&words.join(" ")).expect("words");
    let buyer = eravon_web_core::safe::buyer_of(&entropy).expect("a buyer");
    let b64 = eravon_terms::form::b64url_encode;
    for (what, secret) in [("the passcode", PIN.as_bytes().to_vec()), ("a word", format!("{} {}", words[0], words[1]).into_bytes()), ("the words' bytes", entropy.clone()), ("the same as text", b64(&entropy).into_bytes()), ("the key", buyer.key.to_vec()), ("the key as text", b64(&*buyer.key).into_bytes())] {
        assert!(!holds(&p, &secret), "victim: a buyer whose browser storage is read and gives {what}");
    }
    assert_eq!(p.text("vault", "anchor"), buyer.address);
    p.reload();
    assert_eq!(p.open("backup-file"), "unlock");
    let r = p.unlock("Wr0ngOne");
    assert_eq!((r.goto.as_deref(), r.args.left, r.ok), (Some("unlock.wrong"), Some(4), false));
    p.reload();
    assert_eq!(p.web.standing(), Standing::Locked);
    assert_eq!(p.at("vault", "triesLeft"), eravon_literals::json::In::Int(4), "a reload gives no try back");
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("home"));
    assert_eq!((p.web.standing(), p.at("vault", "triesLeft")), (Standing::Open, eravon_literals::json::In::Int(5)));
    p.open("set-words");
    assert_eq!(p.step("RevealWords", &format!(r#"{{"pin":"{PIN}"}}"#)).goto.as_deref(), Some("set-words.shown"));
    let said: Vec<String> = p.at("set-words", "words").as_arr().expect("words").iter().map(|w| w.as_str().expect("w").to_string()).collect();
    assert_eq!(said, words);
    assert_eq!(p.step("HideWords", "{}").how, Some(eravon_web_core::web::How::Back));
    assert_eq!(p.at("set-words", "words"), eravon_literals::json::In::Null);
}

#[test]
fn no_random_bytes_no_words() {
    let mut p = Page::on(Default::default(), Host { random: |_| None, ..Host::real() });
    p.open("start");
    let r = p.step("NewIdentity", "{}");
    assert_eq!((r.goto.as_deref(), r.ok), (Some("new-words.fail-entropy"), false));
    assert_eq!(p.at("new-words", "shownWords"), eravon_literals::json::In::Null, "victim: a buyer handed twelve words anyone can guess");
    assert_eq!(p.step("ShownWords", "{}").applied, "");
    assert!(p.kept.is_empty());
}

#[test]
fn the_words_are_asked_back_before_a_passcode_is_taken() {
    let mut p = Page::fresh();
    let words = p.to_check();
    let right = p.answers(&words);
    let mut off = words.clone();
    off.iter_mut().for_each(|w| *w = "zoo".into());
    let wrong = p.answers(&off);
    let r = p.step("ConfirmIdentity", &wrong);
    assert_eq!((r.goto.as_deref(), r.ok), (Some("new-check.wrong"), false));
    assert_eq!(p.at("new-check", "fresh/bad"), p.at("new-check", "fresh/picks"));
    assert_eq!(p.step("ConfirmIdentity", r#"{"answers":[]}"#).goto.as_deref(), Some("new-check.wrong"));
    assert_eq!(p.open("passcode-set"), "start", "the words were not given back");
    p.open("new-check");
    let eravon_literals::json::In::Int(at) = p.at("new-check", "fresh/picks").as_arr().expect("picks")[0] else { panic!("a pick") };
    for (word, hit) in [(words[at as usize].as_str(), true), ("zoo", false)] {
        assert_eq!(p.step("CheckWord", &format!(r#"{{"at":{at},"word":"{word}"}}"#)).hit, Some(hit));
    }
    assert_eq!(p.step("ConfirmIdentity", &right).goto.as_deref(), Some("passcode-set"));
    for (pin, again, says) in [("abc", "abc", "fail-shape"), ("11111111", "11111111", "fail-simple"), ("19900101", "19900101", "fail-simple"), (PIN, OTHER_PIN, "fail-differ")] {
        assert_eq!(p.pin("SetPin", pin, again).goto, Some(format!("passcode-set.{says}")));
    }
    p.open("new-words");
    assert_eq!(p.step("DropFresh", "{}").goto.as_deref(), Some("start"));
    assert_eq!(p.open("new-check"), "start");
}

#[test]
fn an_identity_the_browser_did_not_store_was_not_made() {
    let mut p = Page::fresh();
    let words = p.to_check();
    let answers = p.answers(&words);
    p.step("ConfirmIdentity", &answers);
    p.stores = false;
    let r = p.pin("SetPin", PIN, PIN);
    assert_eq!((r.goto.as_deref(), r.ok), (Some("passcode-set.fail-store"), false));
    assert_eq!((p.web.standing(), p.kept.len()), (Standing::Absent, 0), "victim: a buyer who pays from an identity that is gone after a reload");
    p.stores = true;
    assert_eq!(p.pin("SetPin", PIN, PIN).goto.as_deref(), Some("backup-file"));
    p.reload();
    assert_eq!(p.web.standing(), Standing::Locked);
}

#[test]
fn five_wrong_passcodes_leave_the_words_and_the_file_and_keep_the_orders() {
    let mut p = Page::known();
    assert!(p.place("judge").ok);
    let id = p.web.placed().expect("placed").id.clone();
    p.open("settings");
    assert_eq!(p.step("Lock", "{}").goto.as_deref(), Some("unlock"));
    assert!(p.web.placed().is_none() && p.web.order(&id).is_none(), "nothing is read while locked");
    assert_eq!(p.unlock("x").goto.as_deref(), Some("unlock.wrong"));
    assert_eq!(p.at("vault", "triesLeft"), eravon_literals::json::In::Int(5), "what cannot be a passcode costs no try");
    for left in ["unlock.wrong", "unlock.wrong", "unlock.wrong", "unlock.last", "unlock.dead"] {
        assert_eq!(p.unlock("Wr0ngOne").goto.as_deref(), Some(left));
    }
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("unlock.dead"), "victim: a buyer whose device is in someone else's hands");
    p.reload();
    assert_eq!((p.web.standing(), p.open("settings")), (Standing::Dead, "unlock.dead".to_string()));
    assert_eq!(p.open("forgot"), "forgot");
    assert_eq!(p.open("wipe"), "wipe.locked");
    assert_eq!(p.from_words(STRANGER, "forgot").goto.as_deref(), Some("restore-words.fail-other-identity"));
    assert_eq!(p.from_words(PHRASE, "forgot").goto.as_deref(), Some("passcode-set"));
    assert_eq!(p.pin("RecoverWords", OTHER_PIN, OTHER_PIN).goto.as_deref(), Some("forgot.done"));
    assert_eq!(p.open("forgot.done"), "forgot.done");
    assert_eq!(p.web.order(&id).expect("the order is still here").pack, answer("judge", "pack"), "victim: a buyer who forgot the passcode and lost the order file of an order paid for");
    p.reload();
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("unlock.wrong"));
    assert_eq!(p.unlock(OTHER_PIN).goto.as_deref(), Some("home"));
}

#[test]
fn a_try_that_cannot_be_counted_is_not_taken() {
    let mut p = Page::known();
    p.reload();
    p.stores = false;
    let r = p.unlock(PIN);
    assert_eq!(r.fault.map(|f| f.code).as_deref(), Some("E_WEB_STORE"), "victim: a buyer whose passcode is tried without end by one who keeps the storage from being written");
    assert_eq!(p.web.standing(), Standing::Locked);
}

#[test]
fn a_browser_without_the_memory_says_so_and_costs_no_try() {
    let mut p = Page::known();
    let kept = p.kept.clone();
    let mut q = Page::on(kept.clone(), Host { room: |_| false, ..Host::real() });
    let r = q.unlock(PIN);
    assert_eq!((r.ok, r.toast, r.fault.map(|f| f.code)), (false, true, Some("E_WEB_MEMORY".to_string())), "victim: a buyer on a phone whose page dies without a word");
    assert_eq!((q.web.standing(), q.kept), (Standing::Locked, kept));
    assert_eq!(q.web.page("unlock").is_some(), true);
    let mut n = Page::on(Default::default(), Host { room: |_| false, ..Host::real() });
    n.from_words(PHRASE, "words");
    assert_eq!(n.pin("RecoverWords", PIN, PIN).fault.map(|f| f.code).as_deref(), Some("E_WEB_MEMORY"));
    assert!(n.kept.is_empty());
    p.open("set-passcode");
}

#[test]
fn the_page_locks_when_nobody_touched_it_for_the_time_set() {
    let mut p = Page::known();
    p.open("set-security");
    assert!(p.step("SetAutoLock", r#"{"mins":"5"}"#).ok);
    assert_eq!(p.at("vault", "autoLockSecs"), eravon_literals::json::In::Int(300));
    assert_eq!(p.step("SetAutoLock", r#"{"mins":"7"}"#).applied, "");
    let t = p.web.tick(p.now_ms);
    assert_eq!((t.done, t.wake_ms), (Done::Yes, Some(p.now_ms + 300_000)));
    p.now_ms += 200_000;
    p.raw("Stay", "{}");
    p.now_ms += 200_000;
    assert_eq!(p.web.tick(p.now_ms).done, Done::Yes);
    p.now_ms += 100_000;
    let Done::Said(r) = p.web.tick(p.now_ms).done else { panic!("victim: a buyer who walked away from an open page") };
    assert_eq!((r.goto.as_deref(), p.web.standing()), (Some("unlock"), Standing::Locked));
    p.reload();
    p.unlock(PIN);
    assert_eq!(p.at("vault", "autoLockSecs"), eravon_literals::json::In::Int(300), "kept");
    p.open("set-security");
    p.step("SetAutoLock", r#"{"on":false}"#);
    assert_eq!(p.web.tick(p.now_ms + 86_400_000).wake_ms, None);
}

#[test]
fn clearing_takes_everything_and_asks_the_passcode_of_one_who_is_in() {
    let mut p = Page::known();
    assert_eq!(p.open("set-wipe"), "set-wipe.ask");
    let r = p.step("wipe", r#"{"pin":"Wr0ngOne"}"#);
    assert_eq!((r.goto.as_deref(), p.kept.is_empty()), (Some("set-wipe.wrong"), false));
    p.stores = false;
    assert!(!p.step("wipe", &format!(r#"{{"pin":"{PIN}"}}"#)).ok);
    assert_eq!(p.web.standing(), Standing::Open, "what the browser did not clear is not said to be gone");
    p.stores = true;
    assert_eq!(p.open("wipe"), "wipe");
    assert_eq!(p.step("Wipe", r#"{"pin":"Wr0ngOne"}"#).goto.as_deref(), Some("wipe"));
    assert_eq!(p.at("wipe", "pinLeft"), eravon_literals::json::In::Int(3), "the right one did not count back while nothing was stored");
    assert_eq!(p.step("Wipe", &format!(r#"{{"pin":"{PIN}"}}"#)).goto.as_deref(), Some("wipe.done"));
    assert_eq!((p.web.standing(), p.kept.len()), (Standing::Absent, 0));
    assert_eq!(p.step("NewIdentity", "{}").goto.as_deref(), Some("new-words"));
    let mut q = Page::known();
    q.reload();
    assert_eq!(q.open("wipe.locked"), "wipe.locked");
    assert_eq!(q.step("Wipe", "{}").goto.as_deref(), Some("wipe.done"));
    assert!(q.kept.is_empty());
}

#[test]
fn a_store_that_does_not_read_is_named_and_not_written_over() {
    let kept = [("vault".to_string(), b"{\"v\":2}".to_vec())].into_iter().collect();
    let mut p = Page::on(kept, Host::real());
    for s in ["start", "settings", "restore-words", "restore-file", "new-words"] {
        assert_eq!(p.open(s), "unlock.damaged", "{s}");
    }
    assert!(!p.text("unlock", "damaged/next").is_empty());
    assert_eq!(p.step("Unlock", &format!(r#"{{"pin":"{PIN}"}}"#)).applied, "");
    p.open("wipe");
    assert_eq!(p.step("Wipe", "{}").goto.as_deref(), Some("wipe.done"));
}

#[test]
fn what_is_not_here_yet_is_named_and_shows_nothing() {
    let mut p = Page::known();
    for s in ["wallet-send", "nothing"] {
        let r = p.raw("Open", &format!(r#"{{"args":{{"screen":"{s}","args":{{}},"by":"go"}}}}"#));
        assert_eq!((r.applied.as_str(), r.ok, r.fault.map(|f| f.code)), ("", false, Some("E_WEB_NO_PAGE".to_string())), "{s}");
        assert!(p.web.page(s).is_none());
    }
    for s in ["pl-stop", "QuickEnable", "SetQuick", "TakeOver"] {
        let r = p.step(s, "{}");
        assert_eq!((r.applied.as_str(), r.fault.map(|f| f.code)), ("", Some("E_WEB_NO_STEP".to_string())), "{s}");
    }
    assert_eq!(p.text("vault", "quick"), "none");
    assert!(Web::new([], "0.0.0", Host::real()).page("settings").is_none());
}

#[test]
fn a_payment_link_is_told_apart_before_any_node_is_asked() {
    let link = |v: &str, chain: u64, hash: &str| format!(r#"{{"state":"ok","pointer":{{"v":"{v}","chainId":{chain},"hash":"{hash}","tx":"0x{}"}},"count":1}}"#, "ab".repeat(32));
    let hash = format!("0x{}", "cd".repeat(32));
    for (entry, says) in [
        (link("eravon.link/1", 1, &hash), "entry.need-key"),
        (link("eravon.link/1", 10, &hash), "entry.fail-chain"),
        (link("eravon.link/1", 1, "0x12"), "entry.fail-link"),
        (link("eravon.settle/1", 1, &hash), "entry.fail-notpay"),
        (link("else", 1, &hash), "entry.fail-link"),
        (r#"{"state":"ok","pointer":null}"#.to_string(), "entry.fail-link"),
    ] {
        let mut p = Page::cold(Default::default(), Host::real());
        p.start(&entry);
        assert_eq!(p.open("entry"), says);
    }
    let mut p = Page::cold(Page::known().kept, Host::real());
    p.start(&link("eravon.link/1", 1, &hash));
    assert_eq!(p.open("entry"), "unlock.pending");
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("entry.opening"), "victim: a buyer who came to pay and is left on the home page");
    assert_eq!(p.text("vault", "pending/title"), "0xcdcd…cdcd");
    assert_eq!(p.step("pl-open", "{}").goto.as_deref(), Some("entry.fail-down"), "victim: one left looking at a page that never opens when no node answers");
}
