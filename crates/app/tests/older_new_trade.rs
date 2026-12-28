#![cfg(unix)]

mod common;

use common::board::{shop, ENDS, LATER};
use common::{Home, PHRASE, PIN};
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};

const REFUSED: &str = "E_A1_PAST_LISTING";

#[test]
fn a_new_order_under_a_listing_of_the_last_contract_is_refused_by_one_name_in_the_window_and_over_mcp() {
    let s = shop();
    let v = s.version_on(eravon_literals::constants::FIRST_MAINNET.logic, 1, &s.h.address, ENDS);
    let tx = s.board.lock().unwrap().put(&s.h.address, eravon_terms::doc::terms_hash(&v.terms), v.listing.clone());
    let link = eravon_goods::link::link_of(1, &tx, &v.listing).expect("a link");
    let mut b = Home::bare("older-new-trade");
    let made = b.run(&["buyer-vault-init", "--chain", "1", "--data", b.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    b.address = made.get("address").to_ascii_lowercase();
    let set = b.run(&["buyer-settings-endpoints", "--data", b.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--address", &b.address, "--chain", "1", "--nodes", &s.url], |_| {});
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let sent = || s.board.lock().unwrap().sent.len();

    let script = b.root.join("steps.json");
    let steps = |more: &str| std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}},{{"do":"page","to":"paylink"}},{{"do":"pl-open","link":"{link}"}}{more}]}}"#)).expect("a script");
    let window = || {
        let o = Command::new(env!("CARGO_BIN_EXE_eravon-app")).args(["drive", "--data", b.data_s(), "--now", LATER, "--script", script.to_str().expect("utf-8"), "--budget-ms", "20000"]).env(eravon_os::HOME_VAR, &b.home).output().expect("the window's door runs");
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    steps("");
    let page = window();
    assert!(page.contains(REFUSED), "victim: a buyer who opens an old link in the window and pays into the replaced contract: {page}");
    steps(r#",{"do":"pl-pay"}"#);
    window();
    let orders = b.run(&["buyer-orders", "--data", b.data_s(), "--now", LATER, "--passcode", PIN, "--address", &b.address, "--endpoint", &s.url, "--chain", "1"], |_| {});
    assert!(sent() == 0 && !orders.text.contains(&v.terms_hash), "nothing is signed or sent: {}", orders.text);

    let pass = b.root.join("pc");
    std::fs::write(&pass, PIN).expect("the passcode file");
    std::fs::set_permissions(&pass, std::os::unix::fs::PermissionsExt::from_mode(0o600)).expect("private");
    let mut mcp = Command::new(env!("CARGO_BIN_EXE_eravon")).args(["mcp", "--passcode-file", pass.to_str().expect("utf-8")]).env(eravon_os::HOME_VAR, &b.home).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("mcp starts");
    let ask = format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"buyer-order-sign","arguments":{{"desktop":"{}","now":"{LATER}","address":"{}","chain":"1","candidate":"0","link":"{link}"}}}}}}"#, b.data_s(), b.address);
    let mut stdin = mcp.stdin.take().expect("stdin");
    writeln!(stdin, "{ask}").expect("asked");
    let mut line = String::new();
    std::io::BufReader::new(mcp.stdout.take().expect("stdout")).read_line(&mut line).expect("an answer");
    drop(stdin);
    let _ = mcp.wait();
    assert!(line.contains(REFUSED), "victim: an agent told another reason, or none, for the same link: {line}");
    assert_eq!(sent(), 0);
}
