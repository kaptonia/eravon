mod common;

use common::*;
use eravon_literals::json::In;
use std::sync::Arc;

fn n(v: &In, k: &str) -> i64 {
    match v.get(k) {
        Some(In::Int(x)) => *x,
        other => panic!("{k}: {other:?}"),
    }
}

#[test]
fn the_wizard_the_host_shows_holds_a_link_and_the_phone_walk_has_four_steps() {
    let r = root("wizard");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    let wz = snap(&e, "wizard");
    assert_eq!(text(&wz, "at"), "pin");
    assert!(matches!(wz.get("steps"), Some(In::Arr(a)) if a.len() == 4), "pin, key, network, backup: the seat step is the library's");
    assert!(e.wizard(Some("nowhere".into())).is_err(), "a step the wizard does not have is refused");
    e.wizard(Some("pin".into())).expect("the wizard is up");
    assert_eq!(text(&snap(&e, "shell"), "wizard"), "pin");
    e.push_url("eravon://open?e=AAAA".into());
    let _ = e.turn(now_ms());
    assert_eq!(n(&snap(&e, "wizard"), "pendingUrls"), 1, "a link that comes while the wizard is up waits");
    set_up(&e);
    let v = snap(&e, "vault");
    assert_eq!(text(&v, "primaryKind"), "words");
    assert_eq!(text(&v, "lang"), "zh");
    assert_eq!(text(&snap(&e, "wizard"), "at"), "network");
    assert!(!e.wiz_chain_landed(vec!["".into(); 14]).expect("asked"), "no check has stood for these cells");
    e.wizard(None).expect("down");
    assert_eq!(text(&snap(&e, "shell"), "wizard"), "");
    let plan = e.aside_plan().expect("plan");
    assert!(plan.contains("\"moves\""), "{plan}");
    assert_eq!(eravon_mobile::strangers(vec!["abandon".into(), "notaword".into()]), vec![false, true]);
    assert_eq!(eravon_mobile::pin_trouble("11111111".into()).as_deref(), Some("PinTooSimple"));
    assert_eq!(eravon_mobile::pin_trouble("short".into()).as_deref(), Some("PinRules"));
    assert_eq!(eravon_mobile::pin_trouble(PIN.into()), None);
    let _ = std::fs::remove_dir_all(&r);
}
