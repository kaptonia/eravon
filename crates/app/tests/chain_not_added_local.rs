#![cfg(unix)]

mod common;

use common::{Home, PHRASE, PIN};

const NOW: &str = "1758412800";
const SEPOLIA: &str = "11155111";
const SEPOLIA_USDC: &str = "0x1c7d4b196cb0c7b01d743fbc6116a902379c7238";

#[test]
fn a_chain_the_home_has_not_added_is_refused_before_any_verb_runs_and_product_show_answers_the_piece_on_the_chain_asked() {
    let mut h = Home::bare("chain-unadded");
    let made = h.run(&["seller-vault-init", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE, "--chain", SEPOLIA], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    let draft = h.root.join("draft.json");
    std::fs::write(&draft, format!(r#"{{"cands":[],"deliveryNote":"","description":"一件","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}],"name":"Sepolia 的货","price":"1","t1":"7","t2":"3","token":"{SEPOLIA_USDC}","v":"eravon.goods.draft/1"}}"#)).expect("a draft");
    let draft = draft.to_str().expect("utf-8").to_string();
    let new = h.run(&["seller-product-new", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", SEPOLIA, "--id", "p-sep", "--draft-file", &draft], |_| {});
    assert_eq!(new.code, 0, "{} {}", new.text, new.err);
    let read = |verb: &str, more: &[&str]| {
        let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN];
        args.extend_from_slice(more);
        h.run(&args, |_| {})
    };
    let mut failed: Vec<String> = Vec::new();
    for (verb, more) in [("seller-product-list", vec!["--chain", "1"]), ("seller-product-show", vec!["--id", "p-sep", "--chain", "1"])] {
        let r = read(verb, &more);
        if r.code == 0 || r.get("downToken") != "E_CHAIN_NOT_ADDED" {
            failed.push(format!("victim: a script asking {verb} on mainnet, which this Sepolia home never added, is told so by name and not answered from Sepolia: {} {}", r.code, r.text));
        }
    }
    let plain = read("seller-product-show", &["--id", "p-sep"]);
    if plain.code != 0 {
        failed.push(format!("no --chain answers as before: {} {}", plain.code, plain.text));
    }
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |home| {
        let c = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_seal::ground::Chain::new(10, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
        eravon_vault::chains::put(home, c, eravon_vault::chains::Measured::default());
    })
    .expect("a second chain");
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    let on_sepolia = read("seller-product-show", &["--id", "p-sep", "--chain", SEPOLIA]);
    let chain_of = |r: &common::Ran| r.out.member("product").and_then(|p| p.member("chainId")).and_then(|x| x.as_int());
    if on_sepolia.code != 0 || chain_of(&on_sepolia) != Some(11_155_111) {
        failed.push(format!("--chain on an added chain answers the piece on that chain: {} {}", on_sepolia.code, on_sepolia.text));
    }
    let on_op = read("seller-product-show", &["--id", "p-sep", "--chain", "10"]);
    if on_op.code == 0 || chain_of(&on_op).is_some() {
        failed.push(format!("victim: a script asking for the item on an added chain where the group has no piece is told so, not handed the Sepolia piece: {} {}", on_op.code, on_op.text));
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
