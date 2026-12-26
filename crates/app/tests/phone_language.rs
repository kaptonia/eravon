use std::path::Path;
use std::sync::Arc;

use app::house::handset::{boot, Hand, Start};
use app::lang::Tongue;
use eravon_literals::json::In;

fn started(root: &Path, system: Option<&str>) -> Hand {
    let start = Start { home: root.join("home").display().to_string(), data: Some(root.join("data").display().to_string()), lang: system.map(Tongue::of_system), url: None, now_ms: 0, open: Arc::new(|_: &str| Ok(())) };
    boot(&start, Arc::new(|| {})).unwrap_or_else(|e| panic!("the phone engine boots: {e}"))
}

fn read(bytes: &[u8]) -> In {
    eravon_literals::json::read(bytes).unwrap_or_else(|e| panic!("{e:?}"))
}

fn spoken(h: &mut Hand) -> String {
    let snap = read(&eravon_literals::json::write(&h.snapshot("vault").expect("the vault page")));
    let In::Obj(m) = &snap else { panic!("{snap:?}") };
    match m.iter().find(|(k, _)| k.as_str() == "lang").map(|(_, v)| v) {
        Some(In::Str(s)) => s.clone(),
        other => panic!("{other:?}"),
    }
}

fn choose(h: &mut Hand, name: &str) -> bool {
    h.family_in(&read(format!(r#"{{"do":"SetLang","lang":"{name}"}}"#).as_bytes())).is_ok()
}

#[test]
fn a_phone_opens_in_its_own_language_and_keeps_the_one_chosen_in_settings() {
    let root = std::env::temp_dir().join(format!("ev-phone-lang-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for d in ["home", "data"] {
        std::fs::create_dir_all(root.join(d)).expect("folders");
    }
    for (system, shown) in [("es-MX", "es"), ("ar-EG", "ar"), ("fr-CA", "fr"), ("id-ID", "id"), ("in-ID", "id"), ("zh-CN", "zh"), ("en-GB", "en"), ("pt-BR", "en")] {
        assert_eq!(spoken(&mut started(&root, Some(system))), shown, "victim: a buyer on a {system} phone who first opens Eravon in a language they cannot read");
    }
    for t in Tongue::ALL {
        let mut h = started(&root, Some("fr-FR"));
        assert!(choose(&mut h, t.as_str()));
        assert_eq!(spoken(&mut h), t.as_str());
        drop(h);
        assert_eq!(spoken(&mut started(&root, Some("fr-FR"))), t.as_str(), "victim: a buyer who chose {t:?} and finds another language the next day");
    }
    let mut h = started(&root, Some("fr-FR"));
    assert!(!choose(&mut h, "pt") && !choose(&mut h, ""), "a language the phone does not offer is refused by name");
    assert_eq!(spoken(&mut h), Tongue::ALL[5].as_str(), "and the one in use stays");
    drop(h);
    for old in ["en", "zh"] {
        assert!(choose(&mut started(&root, Some("ar-EG")), old));
        std::fs::remove_file(root.join("home/phone-language")).expect("an earlier version wrote no such file");
        assert_eq!(spoken(&mut started(&root, Some("ar-EG"))), old, "victim: a buyer who had chosen {old} and is moved to another language by an update");
    }
    let _ = std::fs::remove_dir_all(&root);
}
