mod common;

use common::{Home, PIN};
use eravon_vault::lang::{both, Key};

const ORDERS: &[u8] = include_bytes!("../../eravon-order-form/tests/fixtures/orders.json");

fn on_base() -> String {
    let all = eravon_literals::json::read(ORDERS).expect("the orders read");
    let base = all.get("orders").and_then(|o| o.as_arr()).expect("orders").iter().find(|o| o.get("name").and_then(|n| n.as_str()) == Some("base")).expect("one on Base");
    base.get("answer").and_then(|a| a.get("pack")).and_then(|p| p.as_str()).expect("its file").to_string()
}

#[test]
fn an_order_file_of_a_chain_this_home_has_not_says_so_in_the_readers_language() {
    let h = Home::bare("import-chains");
    let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    let file = h.root.join("order.json");
    std::fs::write(&file, on_base()).expect("the file is laid down");
    let script = h.root.join("import.json");
    let steps = format!(r#"{{"do":"seat","to":"buyer"}},{{"do":"page","to":"paylink"}},{{"do":"pl-tab","v":"import"}},{{"do":"pl-file","path":"{}"}},{{"do":"pl-import"}}"#, file.display().to_string().replace('\\', "\\\\"));
    std::fs::write(&script, format!(r#"{{"steps":[{steps}]}}"#)).expect("a script");
    let said = both(Key::PlChainNotAdded);
    for (word, said) in [("zh", said.0), ("en", said.1)] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
            .args(["drive", "--data", h.data_s(), "--now", "1758412900", "--lang", word, "--passcode", PIN, "--script", script.to_str().expect("utf-8")])
            .env(eravon_os::HOME_VAR, &h.home)
            .output()
            .expect("the drive door runs");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let want = said.replace("{0}", "Base").replace("{1}", "8453");
        assert!(text.contains("E_CHAIN_NOT_ADDED") && text.contains(&want), "victim: a buyer who moves to the app and is told a code: {word} {want}: {}", text.chars().rev().take(3000).collect::<String>().chars().rev().collect::<String>());
    }
}
