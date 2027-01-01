#![cfg(unix)]

mod common;

use common::{Home, PIN};

const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn driven(h: &Home, tag: &str, steps: &str) -> String {
    let script = h.root.join(format!("{tag}.json"));
    std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}},{steps}]}}"#)).expect("a script");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", h.data_s(), "--script", script.to_str().expect("utf-8"), "--now", "1758412800"])
        .env(eravon_os::HOME_VAR, &h.home)
        .env("LANG", "en_US.UTF-8")
        .output()
        .expect("the window's driver runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(0), "{tag}: {text}");
    text
}

fn line(out: &str) -> Option<(String, bool)> {
    let v = eravon::json::parse_tests_1_3(out.as_bytes()).unwrap_or_else(|_| panic!("not one value: {out}"));
    let k = v.member("agentKeys")?;
    let said = k.member("said").and_then(|s| if let eravon::json::Value::Str(s) = s { Some(s.clone()) } else { None })?;
    Some((said, matches!(k.member("again"), Some(eravon::json::Value::Bool(true)))))
}

#[test]
fn twelve_words_imported_at_the_window_start_the_search_and_what_was_not_read_is_said() {
    let h = Home::new("agent-seek");
    let none = driven(&h, "before", r#"{"do":"page","to":"settings"}"#);
    assert_eq!(line(&none), None, "nothing is said to one who brought no words");
    let out = driven(&h, "import", &format!(r#"{{"do":"set-way","to":"http://127.0.0.1:9"}},{{"do":"page","to":"settings"}},{{"do":"set-import","words":"{WORDS}","label":"second"}}"#));
    let (said, again) = line(&out).unwrap_or_else(|| panic!("victim: a shop owner whose agent's key was looked for, not found, and who is told nothing: {out}"));
    assert!(again && said.contains("以太坊主网、") && said.contains("Base") && said.contains("Grok Bot"), "{said}");
    let later = driven(&h, "later", r#"{"do":"page","to":"settings"}"#);
    assert_eq!(line(&later), Some((said.clone(), true)), "it is still said after the program was closed");
    let more = driven(&h, "again", r#"{"do":"page","to":"settings"},{"do":"set-agents"}"#);
    assert_eq!(line(&more), Some((said, true)), "looked for once more, with the nodes still down");
}
