use eravon_literals::json::{read, In};
use eravon_web_core::say::Lang;
use eravon_web_core::web::{Args, How, Stepped};
use eravon_web_core::{Ask, Done, Give, Reply, Save, Turn, What};
use eravon_web_module::said::{stepped, turn};

#[test]
fn a_turn_names_the_bytes_it_hands_over() {
    let t = Turn {
        wake_ms: Some(12),
        done: Done::No,
        save: Some(Save { id: 3, changes: vec![("a/b".into(), Some(vec![1, 2, 3])), ("c".into(), None)] }),
        ask: vec![Ask { ticket: 7, what: What::Open { url: "wss://a.example".into(), within_ms: 10_000 } }, Ask { ticket: 0, what: What::Say { line: 7, text: "[]".into() } }, Ask { ticket: 8, what: What::Put { url: "https://f.example/upload".into(), headers: vec![("X-SHA-256", "ab".into())], body: vec![5; 4], within_ms: 9 } }],
        drop: vec![6],
        stir: true,
        give: Some(Give { id: 4, name: "x.eravon".into(), kind: "application/octet-stream", bytes: vec![9; 5] }),
    };
    let s = turn(t, Lang::En);
    let v = read(&s.json).expect("json");
    let changes = v.get("save").and_then(|x| x.get("changes")).and_then(In::as_arr).expect("changes");
    assert_eq!(changes[0].get("len"), Some(&In::Int(3)));
    assert_eq!(changes[1].get("at"), Some(&In::Null), "victim: a removed copy the page keeps");
    assert_eq!(s.held, vec![vec![1, 2, 3], vec![9; 5], vec![5; 4]]);
    let asks = v.get("ask").and_then(In::as_arr).expect("asks");
    assert_eq!(asks.iter().map(|a| a.get("do").and_then(In::as_str).expect("a kind")).collect::<Vec<_>>(), ["open", "say", "put"]);
    assert_eq!((asks[0].get("ticket"), asks[1].get("line"), asks[2].get("len")), (Some(&In::Int(7)), Some(&In::Int(7)), Some(&In::Int(4))));
    assert_eq!((v.get("drop"), v.get("stir")), (Some(&In::Arr(vec![In::Int(6)])), Some(&In::Bool(true))));
    assert_eq!(v.get("give").and_then(|g| g.get("name")).and_then(In::as_str), Some("x.eravon"));
    assert_eq!((v.get("done"), v.get("wakeMs")), (Some(&In::Null), Some(&In::Int(12))));
    assert_eq!(turn(Turn { done: Done::Yes, ..Turn::default() }, Lang::En).json, br#"{"ask":[],"done":true,"drop":[],"give":null,"save":null,"stir":false,"wakeMs":null}"#);
}

#[test]
fn a_wallet_is_told_the_chain_the_account_every_transfer_and_whether_they_go_together() {
    let moves = vec![eravon_web_core::Move { to: "0xaa".into(), value: "0".into(), data: "0xa9059cbb".into() }, eravon_web_core::Move { to: "0xbb".into(), value: "7".into(), data: String::new() }];
    let t = Turn { ask: vec![Ask { ticket: 9, what: What::Purse { chain: 8453, moves, whole: true, from: Some("0x01".into()) } }], ..Turn::default() };
    let said = String::from_utf8(turn(t, Lang::En).json).expect("text");
    assert!(said.contains(r#"{"chain":8453,"do":"purse","from":"0x01","moves":[{"data":"0xa9059cbb","to":"0xaa","value":"0"},{"data":"","to":"0xbb","value":"7"}],"ticket":9,"whole":true}"#), "{said}");
}

#[test]
fn an_answer_is_given_whole_or_says_that_more_comes() {
    let r = Reply { applied: "Unlock".into(), ..Reply::to("unlock.wrong".into(), How::Replace, Args { left: Some(4), ..Args::default() }) };
    let want = r#"{"applied":"Unlock","args":{"left":4},"goto":"unlock.wrong","how":"replace","ok":true"#;
    assert_eq!(String::from_utf8(stepped(&Stepped { reply: r.clone(), more: false }, Lang::En).json).expect("text"), want.replacen(",\"ok\"", ",\"more\":false,\"ok\"", 1) + "}");
    let t = String::from_utf8(turn(Turn { done: Done::Said(r), ..Turn::default() }, Lang::En).json).expect("text");
    assert!(t.contains(&format!("\"done\":{want}}}")), "{t}");
}

#[test]
fn the_page_names_the_version_of_the_product_it_is_built_from() {
    let root = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml")).expect("the product's workspace");
    let version = root.split("[workspace.package]").nth(1).and_then(|t| t.split("version = \"").nth(1)).and_then(|t| t.split('"').next()).expect("its version");
    assert_eq!(env!("CARGO_PKG_VERSION"), version, "victim: one who reports a fault with the version the settings show");
}
