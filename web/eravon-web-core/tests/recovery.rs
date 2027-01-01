mod common;

use common::*;
use eravon_literals::json::{In, Raw};
use eravon_web_core::recovery::{self, Refused};
use eravon_web_core::web::Standing;
use eravon_web_core::Host;

fn change(file: &[u8], from: &str, to: &str) -> Vec<u8> {
    let s = std::str::from_utf8(file).expect("text");
    assert!(s.contains(from), "{from}");
    s.replacen(from, to, 1).into_bytes()
}

#[test]
fn the_file_brings_the_identity_and_every_order_to_another_browser() {
    let mut p = Page::known();
    for o in ["judge", "guild", "held-texts"] {
        assert!(p.place(o).ok, "{o}");
    }
    let (name, file) = p.export();
    assert_eq!(name, "eravon-recovery-0x6052-2026-12-31.eravon");
    assert_eq!(p.open_with("backup-file", r#"{"flow":"new"}"#), "backup-file");
    let f = p.pick(&name, &file);
    assert_eq!(p.step("PeekBackup", &format!(r#"{{"name":"x","size":1,{f}}}"#)).goto.as_deref(), Some("backup-file.verify-ok"));
    assert_eq!(p.step("BackupStored", "{}").goto.as_deref(), Some("setup-done"));

    let mut q = Page::fresh();
    q.open_with("restore-file", r#"{"flow":"file"}"#);
    let r = q.password(&name, &file, PIN);
    assert_eq!(r.goto.as_deref(), Some("restore-file.opened"), "{r:?}");
    assert_eq!((q.at("restore-file", "backupPeek/orders"), q.text("restore-file", "backupPeek/created")), (In::Int(3), "2026-12-31 09:30 UTC".to_string()));
    let r = q.step("RestoreBackup", r#"{"how":"first"}"#);
    assert_eq!((r.goto.as_deref(), r.args.n), (Some("restore-scan.scanning"), Some(3)), "the orders are looked for first: {r:?}");
    q.open("backup-file");
    assert_eq!(q.at("backup-file", "backup/stale"), In::Bool(false), "the file it came from holds all of it");
    for o in ["judge", "guild", "held-texts"] {
        assert_eq!(q.web.order(&answer(o, "caseId")).expect("an order").pack, answer(o, "pack"), "victim: a buyer whose browser data was cleared after paying");
    }
    q.reload();
    assert_eq!(q.unlock(PIN).goto.as_deref(), Some("home"), "one passcode opens both");
}

#[test]
fn a_file_that_will_not_do_is_told_apart_and_costs_no_try() {
    let mut p = Page::known();
    let (name, file) = p.export();
    let text = std::str::from_utf8(&file).expect("text");
    let ct = text.find("\"ct\":\"").expect("ct") + 6;
    let mut flipped = file.clone();
    flipped[ct + 10] = if flipped[ct + 10] == b'A' { b'B' } else { b'A' };
    let cases: [(&str, Vec<u8>, &str, &str); 9] = [
        ("wrong password", file.clone(), OTHER_PIN, "fail-password"),
        ("no password", file.clone(), "", "fail-password"),
        ("one character off", flipped, PIN, "fail-shape"),
        ("cut short", file[..file.len() / 2].to_vec(), PIN, "fail-shape"),
        ("a newer form", change(&file, "eravon-web-recovery/1", "eravon-web-recovery/2"), PIN, "fail-newer"),
        ("the app's own backup", b"eravon-backup/1\nxxxx".to_vec(), PIN, "fail-app-backup"),
        ("another program's file", br#"{"v":"other/1"}"#.to_vec(), PIN, "fail-not-ours"),
        ("no file of any kind", b"notes".to_vec(), PIN, "fail-not-ours"),
        ("empty", Vec::new(), PIN, "fail-not-ours"),
    ];
    let mut q = Page::fresh();
    for (what, bytes, pw, says) in &cases {
        q.open_with("restore-file", r#"{"flow":"file"}"#);
        assert_eq!(q.password("x", bytes, pw).goto, Some(format!("restore-file.{says}")), "{what}");
        assert_eq!(q.step("RestoreBackup", "{}").applied, "", "{what}: nothing to take over");
    }
    assert!(q.kept.is_empty());
    let mut stranger = Page::fresh();
    stranger.from_words(STRANGER, "words");
    stranger.pin("RecoverWords", PIN, PIN);
    stranger.reload();
    stranger.open_with("restore-file", r#"{"flow":"locked"}"#);
    assert_eq!(stranger.password(&name, &file, PIN).goto.as_deref(), Some("restore-file.fail-other-identity"));
    assert_eq!(stranger.password(&name, &file, OTHER_PIN).goto.as_deref(), Some("restore-file.fail-password"));
    assert_eq!(stranger.at("vault", "triesLeft"), In::Int(5));
    let mut weak = Page::on(Default::default(), Host { room: |_| false, ..Host::real() });
    weak.open("restore-file");
    assert_eq!(weak.password(&name, &file, PIN).fault.map(|f| f.code).as_deref(), Some("E_WEB_MEMORY"));
    assert_eq!(recovery::shut(&change(&file, "\"logN\":18", "\"logN\":19")).err(), Some(Refused::Shape), "what the file says of its own cost is held by its sum");
}

#[test]
fn a_changed_passcode_leaves_old_files_to_the_old_one_and_says_so() {
    let mut p = Page::known();
    let (_, old) = p.export();
    p.open("set-passcode");
    let ask = |old: &str, next: &str, again: &str| format!(r#"{{"old":"{old}","next":"{next}","again":"{again}"}}"#);
    for (a, says) in [(ask(PIN, "11111111", "11111111"), "simple"), (ask(PIN, OTHER_PIN, PIN), "mismatch"), (ask("Wr0ngOne", OTHER_PIN, OTHER_PIN), "wrong")] {
        assert_eq!(p.step("ChangePin", &a).goto, Some(format!("set-passcode.{says}")));
    }
    p.stores = false;
    assert!(p.step("ChangePin", &ask(PIN, OTHER_PIN, OTHER_PIN)).fault.is_some());
    p.stores = true;
    assert_eq!(p.step("ChangePin", &ask(PIN, OTHER_PIN, OTHER_PIN)).goto.as_deref(), Some("set-passcode.redownload"));
    assert_eq!(p.open("backup-file"), "backup-file.stale-passcode", "victim: a buyer who keeps a file that the passcode now used does not open");
    assert_eq!(p.open("settings"), "settings.stale", "victim: a buyer told his recovery file is in order when no passcode he knows opens it");
    p.open("set-passcode");
    p.open("settings");
    let (_, new) = p.export();
    assert_eq!(p.open("backup-file"), "backup-file");
    let mut q = Page::fresh();
    for (file, pw, says) in [(&old, PIN, "opened"), (&old, OTHER_PIN, "fail-password"), (&new, PIN, "fail-password"), (&new, OTHER_PIN, "opened")] {
        q.open("restore-file");
        assert_eq!(q.password("x", file, pw).goto, Some(format!("restore-file.{says}")));
    }
    p.reload();
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("unlock.wrong"));
    assert_eq!(p.unlock(OTHER_PIN).goto.as_deref(), Some("home"));
}

#[test]
fn an_order_signed_makes_the_file_old_until_one_that_holds_it_is_handed_over() {
    let mut p = Page::known();
    let (_, before) = p.export();
    assert_eq!(p.open("settings"), "settings.backed");
    assert!(p.place("judge").ok);
    let placed = p.web.placed().expect("placed").clone();
    assert_eq!((placed.instance, placed.receipt_text), (answer("judge", "instance"), answer("judge", "receiptText")));
    assert_eq!((p.open("backup-file"), p.at("backup-file", "backup/stale"), p.text("backup-file", "backup/why")), ("backup-file.stale".to_string(), In::Bool(true), "order".to_string()));
    assert_eq!(p.open("settings"), "settings.stale");
    let (_, after) = p.export();
    assert_eq!(p.at("backup-file", "backup/stale"), In::Bool(false));
    let open = |f: &[u8]| {
        let s = recovery::shut(f).expect("ours");
        let key = s.kdf.key(&Host::real(), PIN).expect("memory").expect("a key");
        s.open(&key).expect("opens")
    };
    let packs = |f: &[u8]| open(f).orders.into_iter().map(|o| o.pack).collect::<Vec<_>>();
    assert_eq!((packs(&before), packs(&after)), (vec![], vec![answer("judge", "pack")]), "no passcode was asked");
    p.open("backup-file");
    let f = p.pick("old", &before);
    assert_eq!(p.step("PeekBackup", &format!("{{{f}}}")).goto.as_deref(), Some("backup-file.stale"), "victim: a buyer who checks the older of two files and is told it is whole");
    p.takes = false;
    assert_eq!(p.step("ExportBackup", "{}").goto.as_deref(), Some("backup-file.fail-write"));
    assert_eq!(p.at("backup-file", "backup/stale"), In::Bool(true));
}

#[test]
fn an_order_the_browser_did_not_store_was_not_placed() {
    let mut p = Page::known();
    p.stores = false;
    let r = p.place("judge");
    assert_eq!((r.ok, r.fault.map(|f| f.code)), (false, Some("E_WEB_STORE".to_string())));
    assert!(p.web.placed().is_none() && p.web.order(&answer("judge", "caseId")).is_none(), "victim: a buyer shown where to pay for an order whose file is nowhere");
    p.stores = true;
    let r = p.place("no-such-candidate");
    assert_eq!((r.ok, r.fault.map(|f| f.code).as_deref()), (false, Some("E_OFFER_CANDIDATE")));
    assert!(p.place("judge").ok);
    p.reload();
    assert_eq!(p.place("judge").fault.map(|f| f.code).as_deref(), Some("E_WEB_LOCKED"));
    p.unlock(PIN);
    assert_eq!(p.web.order(&answer("judge", "caseId")).expect("kept").pack, answer("judge", "pack"));
}

#[test]
fn orders_are_added_from_a_file_and_marks_nobody_here_knows_stay_as_they_are() {
    let host = Host::real();
    let mut p = Page::known();
    assert!(p.place("judge").ok);
    let (_, file) = p.export();
    let shut = recovery::shut(&file).expect("ours");
    let key = shut.kdf.key(&host, PIN).expect("memory").expect("a key");
    let mut inside = shut.open(&key).expect("opens");
    let mark = eravon_literals::json::read_raw(br#"{"kind":"of-a-later-day","z":[1.5,null],"a":"\u4e2d"}"#).expect("a mark");
    inside.marks = vec![mark.clone()];
    let marked = recovery::made(&host, &shut.kdf, &key, &inside).expect("made");

    let mut q = Page::known();
    assert!(q.place("guild").ok);
    q.open_with("restore-file", r#"{"flow":"merge"}"#);
    assert_eq!(q.password("x", &marked, PIN).goto.as_deref(), Some("restore-file.opened"));
    q.stores = false;
    let r = q.step("RestoreBackup", r#"{"how":"merge"}"#);
    assert_eq!((r.goto.as_deref(), r.ok), (Some("restore-file.opened"), false));
    q.stores = true;
    let r = q.step("RestoreBackup", r#"{"how":"merge"}"#);
    assert_eq!((r.goto.as_deref(), r.args.n), (Some("restore.merged"), Some(1)));
    q.reload();
    assert_eq!(q.unlock(PIN).goto.as_deref(), Some("home"), "adding orders changes no passcode");
    let (_, out) = q.export();
    let shut = recovery::shut(&out).expect("ours");
    let whole = shut.open(&shut.kdf.key(&host, PIN).expect("memory").expect("a key")).expect("opens");
    assert_eq!(whole.marks, vec![mark], "victim: a seller whose buyer's `confirmation handed over` was dropped by an older page");
    let mut ids: Vec<String> = whole.orders.into_iter().map(|o| o.id).collect();
    ids.sort();
    let mut want = vec![answer("judge", "caseId"), answer("guild", "caseId")];
    want.sort();
    assert_eq!(ids, want);
    assert!(matches!(whole.marks[0], Raw::Obj(_)));
}

#[test]
fn a_forgotten_passcode_gives_way_to_the_files_own_and_the_newer_orders_stay() {
    let mut p = Page::known();
    let (_, file) = p.export();
    p.open("set-passcode");
    p.step("ChangePin", &format!(r#"{{"old":"{PIN}","next":"{OTHER_PIN}","again":"{OTHER_PIN}"}}"#));
    assert!(p.place("judge").ok);
    p.reload();
    p.open_with("restore-file", r#"{"flow":"locked"}"#);
    assert_eq!(p.password("x", &file, PIN).goto.as_deref(), Some("restore-file.opened"));
    assert_eq!(p.step("RestoreBackup", r#"{"how":"locked"}"#).goto.as_deref(), Some("forgot.done"));
    assert!(p.web.order(&answer("judge", "caseId")).is_some());
    assert_eq!(p.open("backup-file"), "backup-file.stale", "the file it came from lacks the newer order");
    p.reload();
    assert_eq!(p.unlock(PIN).goto.as_deref(), Some("home"));
    assert_eq!(p.web.standing(), Standing::Open);
}

#[test]
fn an_order_file_of_ones_own_is_taken_and_anothers_is_not() {
    let mut p = Page::known();
    p.web.bring_order(answer("guild", "pack").into_bytes());
    assert!(p.settle().ok);
    assert!(p.web.order(&answer("guild", "caseId")).is_some());
    p.web.bring_order(answer("guild", "receipt").into_bytes());
    assert!(!p.settle().ok);
    let mut q = Page::fresh();
    q.from_words(STRANGER, "words");
    q.pin("RecoverWords", PIN, PIN);
    q.web.bring_order(answer("guild", "pack").into_bytes());
    assert_eq!(q.settle().fault.map(|f| f.code).as_deref(), Some("E_WEB_ANOTHER_BUYER"));
    for (words, says, at) in [("test test", "", 0), ("zzz ", "fail-strange", 0), ("invalid", "fail-invalid", 0)] {
        let mut f = Page::fresh();
        let phrase = match words {
            "zzz " => PHRASE.replacen("test", "zzz", 3).replacen("zzz", "test", 2),
            "invalid" => PHRASE.replace("junk", "test"),
            w => w.to_string(),
        };
        let r = f.from_words(&phrase, "words");
        assert_eq!(r.goto.unwrap_or_default(), if says.is_empty() { String::new() } else { format!("restore-words.{says}") });
        if says == "fail-strange" {
            assert_eq!(f.at("restore-words", "badWord"), In::Int(2 + at));
        }
    }
}
