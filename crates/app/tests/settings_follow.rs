mod common;

use common::Home;

fn member<'a>(v: &'a eravon::json::Value, k: &str) -> &'a eravon::json::Value {
    v.member(k).unwrap_or(&eravon::json::Value::Null)
}

fn face(s: &app::house::settings::Settings) -> eravon::json::Value {
    eravon::json::parse_tests_1_3(&eravon_literals::json::write(&s.rows())).expect("the settings face is JSON")
}

fn chains_of(v: &eravon::json::Value) -> Vec<u64> {
    match member(v, "chains") {
        eravon::json::Value::Arr(a) => a.iter().filter_map(|x| x.as_int()).collect(),
        _ => Vec::new(),
    }
}

fn token_chains(v: &eravon::json::Value) -> Vec<u64> {
    match member(member(v, "tokens"), "rows") {
        eravon::json::Value::Arr(a) => a.iter().filter_map(|r| r.member("chainId").and_then(|x| x.as_int())).collect(),
        _ => Vec::new(),
    }
}

fn nodes(v: &eravon::json::Value) -> Vec<String> {
    match member(v, "endpoints") {
        eravon::json::Value::Arr(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn the_settings_page_reads_the_homes_chain_from_disk_on_every_reload() {
    let h = Home::new("settings-follow");
    // SAFETY: this test is the only one in its process; the settings page below reads the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(common::PIN).expect("the vault opens in this process");
    let data = h.data_s().to_string();
    let env = app::house::settings::Env { home: h.home.display().to_string() };
    let mut s = app::house::settings::Settings::open(&data, app::house::shell::Seat::Buyer, &env);
    let before = face(&s);
    let main = eravon_literals::constants::NETWORK_MAINNET;
    let sep = eravon_literals::constants::NETWORK_SEPOLIA;
    assert_eq!(chains_of(&before), vec![main.chain_id], "a new home stands on the default chain");
    assert!(token_chains(&before).iter().all(|c| *c == main.chain_id) && !token_chains(&before).is_empty(), "the token rows are the home chain's");
    eravon_vault::store::change_home(&data, &h.address, |x| eravon_vault::chains::only(x, eravon_vault::chains::factory(&sep))).expect("the home's chain is changed on disk");
    s.reload(&data, &env);
    let after = face(&s);
    assert_eq!(chains_of(&after), vec![sep.chain_id], "the same key, reloaded: the chain on disk");
    assert_eq!(member(member(&after, "pinned"), "chainId").as_int(), Some(sep.chain_id), "the pinned row names the chain on disk");
    let rows = token_chains(&after);
    assert!(!rows.is_empty() && rows.iter().all(|c| *c == sep.chain_id), "the token rows are the new chain's: {rows:?}");
    assert_eq!(nodes(&after), eravon_literals::constants::factory_of(&sep).iter().map(|x| x.to_string()).collect::<Vec<_>>(), "the node column is the new chain's");
}
