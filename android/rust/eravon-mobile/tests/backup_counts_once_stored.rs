mod common;

use common::*;
use eravon_literals::json::In;
use std::sync::Arc;

fn export(e: &eravon_mobile::Engine, dir: &std::path::Path) -> String {
    std::fs::create_dir_all(dir).expect("dir");
    let a = family(e, &format!(r#"{{"do":"ExportBackup","pin":"{PIN}","password":"backup-pass-1","again":"backup-pass-1","dir":"{}"}}"#, dir.display()));
    assert!(ok(&a), "{a:?}");
    settle(e);
    e.backup_waiting().expect("waiting").expect("the landed backup waits for the host to store it")
}

fn made(e: &eravon_mobile::Engine) -> Option<String> {
    match snap(e, "wizard").get("backup") {
        Some(In::Str(p)) => Some(p.clone()),
        _ => None,
    }
}

fn step_done(e: &eravon_mobile::Engine) -> bool {
    match snap(e, "wizard").get("steps") {
        Some(In::Arr(steps)) => steps.iter().any(|s| s.get("name").and_then(In::as_str) == Some("backup") && matches!(s.get("done"), Some(In::Bool(true)))),
        other => panic!("steps: {other:?}"),
    }
}

#[test]
fn a_backup_is_recorded_only_once_the_host_stored_it() {
    let r = root("backup");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    set_up(&e);
    assert!(ok(&act(&e, "set-way", r#"{"to":"http://127.0.0.1:9"}"#)));
    assert!(ok(&act(&e, "network", r#"{"test":"on"}"#)));
    settle(&e);
    assert_eq!(text(&snap(&e, "wizard"), "at"), "backup", "pin, key and network are done; the backup step is next");
    assert!(e.backup_stored(true).is_err(), "nothing waits before an export");
    let first = export(&e, &r.join("out/1"));
    assert!(std::path::Path::new(&first).exists(), "the staged file is there for the host to store");
    assert_eq!(made(&e), None, "landed but not stored: no backup is recorded");
    assert!(!step_done(&e), "the first-run backup step stays open until the host says it stored the file");
    assert_eq!(text(&snap(&e, "wizard"), "at"), "backup", "landed but not stored: the wizard still stands at the backup step");
    e.backup_stored(true).expect("stored");
    assert_eq!(made(&e).as_deref(), Some(first.as_str()), "stored: now it is the last backup");
    assert!(step_done(&e), "and the step is done");
    assert!(text(&snap(&e, "wizard"), "at").is_empty(), "nothing is left in the phone walk");
    assert!(ok(&act(&e, "page", r#"{"to":"settings"}"#)));
    settle(&e);
    let set = snap(&e, "settings");
    let rows = set.get("settings").expect("settings rows");
    let at = match rows.get("lastBackupAt") {
        Some(In::Int(n)) => u64::try_from(*n).expect("a backup time after 1970"),
        other => panic!("a backup time: {other:?}"),
    };
    assert_eq!(text(rows, "lastBackupShown"), app::when::when(at), "victim: a phone user reading the last backup in UTC while the rest of the app is in the chosen zone");
    heard.turned.lock().unwrap().clear();
    let dropped = export(&e, &r.join("out/2"));
    assert_eq!(made(&e).as_deref(), Some(first.as_str()), "a second export that has not been stored leaves the last stored one");
    e.backup_stored(false).expect("cancelled");
    assert_eq!(made(&e).as_deref(), Some(first.as_str()), "a cancelled store records nothing");
    assert!(!std::path::Path::new(&dropped).exists(), "the staged copy is not left behind");
    let _ = e.turn(now_ms());
    let said = heard.turned.lock().unwrap().join("\n");
    assert!(said.contains(app::lang::t(app::lang::Key::BackupNotStored)), "the cancel is said: {said}");
    assert!(e.backup_stored(false).is_err(), "taken once");
    let _ = std::fs::remove_dir_all(&r);
}
