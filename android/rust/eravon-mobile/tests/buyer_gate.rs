mod common;

use common::*;
use std::sync::Arc;

#[test]
fn a_seller_step_is_refused_by_name_on_both_entries_and_a_buyer_step_goes_through() {
    let r = root("gate");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    set_up(&e);
    let refused = |v: &eravon_literals::json::In, name: &str| {
        let said = text(v, "said");
        assert!(!ok(v) && said.contains(app::house::handset::buyer::BUYER_ONLY) && said.ends_with(name), "{name}: {said}");
    };
    let not_taken = app::house::i18n::t(app::house::i18n::Key::StepNotTaken);
    for (step, args) in [("pe-new", ""), ("seat", r#"{"to":"seller"}"#), ("role", r#"{"to":"seller"}"#), ("set-cli-path", r#"{"v":"on"}"#), ("pl-bump", ""), ("no-such-step", "")] {
        match e.act(step.into(), args.into()) {
            Err(eravon_mobile::MobileError::Refused { said }) => assert_eq!(said, not_taken, "{step}: the host hears the refusal as an error and says it"),
            Ok(got) => panic!("victim: a phone user pressing a control whose step the library does not take, with nothing said: {step}: {got}"),
        }
    }
    refused(&family(&e, r#"{"do":"SwitchRole","to":"seller"}"#), "SwitchRole");
    refused(&family(&e, r#"{"do":"House","step":"pe-new"}"#), "pe-new");
    refused(&family(&e, r#"{"do":"House","step":"seat","args":{"to":"seller"}}"#), "seat");
    refused(&family(&e, r#"{"do":"TakeWriter"}"#), "TakeWriter");
    refused(&family(&e, r#"{"do":"Quit"}"#), "Quit");
    settle(&e);
    assert_eq!(text(&snap(&e, "shell"), "seat"), "buyer", "nothing refused moved the seat");
    assert!(ok(&act(&e, "page", r#"{"to":"orders"}"#)), "a buyer step goes through");
    assert!(ok(&family(&e, r#"{"do":"SwitchRole","to":"buyer"}"#)), "switching to the buyer seat goes through");
    assert!(e.act("pe-new".into(), "{not json".into()).is_err(), "arguments that are not JSON are refused before the house");
    assert!(text(&family(&e, r#"{"do":"NoSuchAction"}"#), "said").starts_with("not an action"), "an action the family does not know");
    assert!(e.snapshot("nowhere".into()).is_err(), "a page the phone does not have");
    assert_eq!(e.word("en".into(), "NoSuchWord".into()).expect("word"), "⟦NoSuchWord⟧");
    assert_eq!(e.word_misses().expect("misses"), vec!["NoSuchWord".to_string()], "the miss is kept");
    assert!(e.word("fr".into(), "PinLockedTitle".into()).is_err());
    let _ = std::fs::remove_dir_all(&r);
}
