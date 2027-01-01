mod common;

use common::*;
use eravon_literals::json::In;
use std::sync::Arc;

fn shown(e: &eravon_mobile::Engine, page: &str) -> In {
    snap(e, page).get("shown").cloned().unwrap_or(In::Null)
}

fn no_null(v: &In, at: &str) {
    match v {
        In::Obj(m) => {
            for (k, x) in m {
                assert!(!matches!(x, In::Null), "victim: a phone user reading \"null\" where {at}.{k} has no value");
                no_null(x, &format!("{at}.{k}"));
            }
        }
        In::Arr(a) => {
            for (i, x) in a.iter().enumerate() {
                no_null(x, &format!("{at}[{i}]"));
            }
        }
        _ => {}
    }
}

fn word(e: &eravon_mobile::Engine, key: &str) -> String {
    e.word("zh".into(), key.into()).expect("word")
}

#[test]
fn the_phone_faces_carry_no_empty_value_and_an_unnamed_identity_is_named_by_its_buyer_key() {
    let r = root("plain");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    assert!(ok(&family(&e, &format!(r#"{{"do":"SetPin","pin":"{PIN}","again":"{PIN}"}}"#))));
    settle(&e);
    assert!(ok(&family(&e, &format!(r#"{{"do":"ImportIdentity","words":"{WORDS}","label":""}}"#))));
    settle(&e);
    assert!(ok(&act(&e, "set-way", r#"{"to":"http://127.0.0.1:9"}"#)));
    settle(&e);
    for page in ["home", "alerts", "orders", "paylink", "wallet", "queue", "export", "settings"] {
        assert!(ok(&act(&e, "page", &format!(r#"{{"to":"{page}"}}"#))), "{page}");
        settle(&e);
        no_null(&shown(&e, page), page);
    }
    no_null(&snap(&e, "vault"), "vault");
    no_null(&snap(&e, "wizard"), "wizard");

    let st = shown(&e, "settings");
    assert_eq!(st.get("selfCheck").and_then(In::as_str), Some(word(&e, "PhoneSelfCheckNone").as_str()), "victim: a phone user who never ran the self-check and reads \"null\"");
    let buyer = match snap(&e, "vault").get("identities") {
        Some(In::Arr(a)) => a[0].get("buyer").and_then(In::as_str).expect("the buyer key").to_string(),
        other => panic!("identities: {other:?}"),
    };
    let name = match st.get("identities").and_then(|i| i.get("rows")) {
        Some(In::Arr(rows)) => rows[0].get("name").and_then(In::as_str).expect("a name").to_string(),
        other => panic!("rows: {other:?}"),
    };
    assert_eq!(name, eravon_ui::card::short(&buyer), "victim: a phone buyer whose identity is named by the seller key while payments come to the buyer key");
    let _ = std::fs::remove_dir_all(&r);
}
