mod common;

use common::{Home, Node, PIN, Ran, Scene};

const NOW: &str = "1758412900";
const SEPOLIA: u64 = 11_155_111;

fn on(n: &Node, chain: u64) {
    n.set(Scene { chain: Some(chain), call: Some(format!("{:064x}", 0)), logs: Some("[]".into()), ..Scene::default() });
}

fn looked(n: &Node) -> bool {
    let opened = eravon_standard::order::hex_of(&eravon_standard::sol::OPENED.topic0());
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(m, p)| m == "eth_getLogs" && p.contains(&opened))
}

fn chains(r: &Ran) -> Vec<(u64, bool)> {
    let Some(eravon::json::Value::Arr(v)) = r.out.member("chains") else { return Vec::new() };
    v.iter().map(|c| (c.member("chainId").and_then(|x| x.as_int()).unwrap_or(0), matches!(c.member("ok"), Some(eravon::json::Value::Bool(true))))).collect()
}

#[test]
fn a_scan_without_a_chain_looks_on_every_trade_chain_and_names_the_one_it_could_not_read() {
    let mut h = Home::bare("watch-chains");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    let (n1, n2) = (common::node(), common::node());
    // SAFETY: this test is the only one in its process; the in-process write below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let main = eravon_seal::ground::Chain { nodes: vec![n1.url.clone()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_MAINNET) };
        eravon_vault::chains::only(s, main);
        let sepolia = eravon_seal::ground::Chain { nodes: vec![n2.url.clone()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA) };
        eravon_vault::chains::put(s, sepolia, eravon_vault::chains::Measured::default());
    })
    .expect("two chains");
    eravon_store::writer::let_go(h.data_s());
    let scan = |more: &[&str]| {
        on(&n1, 1);
        on(&n2, SEPOLIA);
        let mut args = vec!["seller-watch", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--scan", "true"];
        args.extend(more);
        h.run(&args, |_| {})
    };
    let r = scan(&[]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(looked(&n1) && looked(&n2), "victim: a seller whose paid order on the second chain is neither opened nor reported, the answer reading as if there were none: {}", r.text);
    assert_eq!(chains(&r), vec![(1, true), (SEPOLIA, true)], "{}", r.text);

    let r = scan(&["--chain", "1"]);
    assert_eq!((r.code, looked(&n1), looked(&n2)), (0, true, false), "a chain named is the only one read: {}", r.text);

    on(&n1, 1);
    n2.set(Scene { chain: Some(SEPOLIA + 1), ..Scene::default() });
    let r = h.run(&["seller-watch", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--scan", "true"], |_| {});
    assert!(r.code != 0 && looked(&n1), "victim: a timer told all is well while one chain was not read: {}", r.text);
    assert_eq!(chains(&r), vec![(1, true), (SEPOLIA, false)], "{}", r.text);
}
