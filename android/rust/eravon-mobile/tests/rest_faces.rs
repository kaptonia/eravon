mod common;

use common::*;
use eravon_literals::json::In;
use std::sync::Arc;

fn shown(e: &eravon_mobile::Engine, page: &str) -> In {
    snap(e, page).get("shown").cloned().unwrap_or(In::Null)
}

fn backed_file(e: &eravon_mobile::Engine) -> bool {
    let s = shown(e, "settings");
    match s.get("identities").and_then(|i| i.get("rows")) {
        Some(In::Arr(rows)) => rows.iter().any(|r| matches!(r.get("current"), Some(In::Bool(true))) && matches!(r.get("backedFile"), Some(In::Bool(true)))),
        other => panic!("identity rows: {other:?}"),
    }
}

#[test]
fn the_wallet_queue_export_and_settings_faces_carry_their_words_and_the_key_file_counts_once_stored() {
    let r = root("rest");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    set_up(&e);
    assert!(ok(&act(&e, "set-way", r#"{"to":"http://127.0.0.1:9"}"#)));
    assert!(ok(&act(&e, "network", r#"{"test":"on"}"#)));
    settle(&e);

    for (page, keys) in [("wallet", &["balance", "chains", "formers", "receive", "txsSection"][..]), ("export", &["search", "tabs", "picks", "runnable"][..])] {
        assert!(ok(&act(&e, "page", &format!(r#"{{"to":"{page}"}}"#))), "{page}");
        settle(&e);
        let s = shown(&e, page);
        for k in keys {
            assert!(s.get(k).is_some(), "victim: a phone buyer whose {page} page lacks {k}: {s:?}");
        }
    }
    let ex = shown(&e, "export");
    assert_eq!(ex.get("search").and_then(In::as_str), Some(app::lang::both(app::lang::Key::BoSearchHint).0), "the buyer searches by seller");
    assert!(ok(&act(&e, "page", r#"{"to":"queue"}"#)), "the queue opens by its page step");
    settle(&e);
    let q = shown(&e, "queue");
    assert!(matches!(q.get("rows"), Some(In::Arr(_))) && q.get("empty").is_some(), "{q:?}");

    assert!(ok(&act(&e, "page", r#"{"to":"settings"}"#)));
    settle(&e);
    let st = shown(&e, "settings");
    let ids: Vec<String> = match st.get("sections") {
        Some(In::Arr(groups)) => groups.iter().filter_map(|g| match g { In::Arr(a) => Some(a.clone()), _ => None }).flatten().filter_map(|x| x.get("id").and_then(In::as_str).map(str::to_string)).collect(),
        other => panic!("sections: {other:?}"),
    };
    assert!(ids.contains(&"security".to_string()) && ids.contains(&"network".to_string()) && !ids.iter().any(|x| x == "company" || x == "zikaron" || x == "cli"), "{ids:?}");
    assert!(st.get("version").is_some() && st.get("identities").is_some(), "{st:?}");

    assert!(!backed_file(&e), "a fresh identity has no key file yet");
    let dir = r.join("out/key-1");
    std::fs::create_dir_all(&dir).expect("dir");
    assert!(e.key_stored(true).is_err(), "nothing waits before an export");
    let a = family(&e, &format!(r#"{{"do":"BackupKey","pin":"{PIN}","password":"key-pass-11","again":"key-pass-11","dir":"{}"}}"#, dir.display()));
    assert!(ok(&a), "{a:?}");
    settle(&e);
    let waiting = e.key_waiting().expect("waiting").expect("the key file waits for the host to store it");
    assert!(std::path::Path::new(&waiting).exists(), "the staged key file is there for the host");
    assert!(!backed_file(&e), "victim: a phone user who cancelled the store is told the key file is backed up and may delete the identity");
    e.key_stored(false).expect("cancelled");
    assert!(!backed_file(&e) && !std::path::Path::new(&waiting).exists(), "a cancelled store marks nothing and leaves no copy");
    let dir = r.join("out/key-2");
    std::fs::create_dir_all(&dir).expect("dir");
    assert!(ok(&family(&e, &format!(r#"{{"do":"BackupKey","pin":"{PIN}","password":"key-pass-11","again":"key-pass-11","dir":"{}"}}"#, dir.display()))));
    settle(&e);
    let second = e.key_waiting().expect("waiting").expect("waits again");
    e.key_stored(true).expect("stored");
    assert!(backed_file(&e), "stored: now the identity is backed by its key file");
    assert!(!std::path::Path::new(&second).exists(), "the staged copy is gone once stored");

    assert!(ok(&act(&e, "set-section", r#"{"s":"identity"}"#)));
    assert!(ok(&act(&e, "set-rotate", "")), "the rotation card opens");
    assert!(matches!(snap(&e, "settings").get("setCard"), Some(In::Obj(_))), "open");
    e.close_card().expect("closes");
    assert!(matches!(snap(&e, "settings").get("setCard"), Some(In::Null) | None), "victim: a phone user who cannot close the rotation sheet");

    let said = e.word("zh".into(), "FaultNextHandedOver".into()).expect("word");
    assert!(said.contains("设备") && !said.contains("电脑"), "{said}");
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn the_phone_licences_are_what_the_phone_library_links() {
    let t = eravon_mobile::third_party();
    for has in ["uniffi ", "ring ", "rquickjs ", "rquickjs-sys", "QuickJS-LICENSE.txt", "OFL-Inter.txt", "OFL-JetBrainsMono.txt", "OFL-NotoSansSC.txt"] {
        assert!(t.contains(has), "victim: a phone user not told of {has} in the app: the notices list it");
    }
    for not in ["winit ", "eframe ", "wgpu ", "clap "] {
        assert!(!t.lines().any(|l| l.starts_with(not)), "the phone library does not carry {not}");
    }
}
