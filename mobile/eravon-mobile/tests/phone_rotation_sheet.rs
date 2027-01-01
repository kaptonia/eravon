mod common;

use common::*;
use eravon_literals::json::In;
use std::sync::Arc;

fn shown(e: &eravon_mobile::Engine, page: &str) -> In {
    snap(e, page).get("shown").cloned().unwrap_or(In::Null)
}

fn word(e: &eravon_mobile::Engine, key: &str) -> String {
    e.word("zh".into(), key.into()).expect("word")
}

#[test]
fn the_phone_rotation_sheet_keeps_its_switch_in_the_house_and_says_each_thing_in_its_own_cell() {
    let r = root("rotsheet");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    set_up(&e);
    assert!(ok(&act(&e, "network", r#"{"test":"on"}"#)));
    assert!(ok(&act(&e, "set-way", r#"{"to":"http://127.0.0.1:9"}"#)));
    settle(&e);
    assert!(ok(&act(&e, "page", r#"{"to":"settings"}"#)));
    assert!(ok(&act(&e, "set-section", r#"{"s":"identity"}"#)));
    assert!(ok(&act(&e, "set-rotate", "")));
    settle(&e);
    let rot = || shown(&e, "settings").get("rotate").cloned().unwrap_or(In::Null);
    let first = rot();
    let said = |v: &In| match v.get("refused") {
        Some(In::Arr(a)) => a.iter().filter_map(In::as_str).map(str::to_string).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let why = said(&first);
    assert!(first.get("fault").is_none() && first.get("blocked") == Some(&In::Bool(true)), "{first:?}");
    let short = word(&e, "IdRotateUnread");
    let short = short.rsplit('}').next().expect("the words after the chain");
    assert!(why.len() == 2 && why[0].contains("Sepolia") && why[0].contains(short), "victim: a phone user whose key's records could not be read, not told on which chain the nodes fell short, or told nothing for one of the two seats: {first:?}");
    assert_eq!(first.get("keep"), Some(&In::Bool(false)));

    assert!(ok(&act(&e, "set-rotate", r#"{"keep":"on"}"#)), "the switch is one step to the house");
    settle(&e);
    assert_eq!(rot().get("keep"), Some(&In::Bool(true)), "victim: a phone user whose switch the house never heard");
    assert!(ok(&act(&e, "set-rotate", r#"{"keep":"off"}"#)));
    settle(&e);
    assert_eq!(rot().get("keep"), Some(&In::Bool(false)));

    assert!(ok(&act(&e, "set-rotate-go", r#"{"v":"off"}"#)));
    settle(&e);
    let done = rot();
    assert_eq!(done.get("fresh").and_then(In::as_str), Some(word(&e, "IdRotateFreshDone").as_str()), "victim: a phone user who turned keeping off and got a new identity without being told: {done:?}");
    assert!(done.get("txs").is_none() && done.get("chains").is_none(), "keeping off sends nothing: no transactions or chains are drawn: {done:?}");
    assert!(matches!(snap(&e, "vault").get("identities"), Some(In::Arr(a)) if a.len() == 2), "a new identity, switched to");
    let _ = std::fs::remove_dir_all(&r);
}
