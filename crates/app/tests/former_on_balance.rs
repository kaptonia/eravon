#![cfg(unix)]

mod common;

use common::{node, Home, Scene};

#[test]
fn a_former_key_with_coin_on_a_chain_added_after_the_rotation_is_listed_and_one_with_nothing_is_not() {
    let h = Home::new("former-on");
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let data = h.data_s();
    let me = h.address.to_ascii_lowercase();
    let mut s = eravon_vault::session::Session::locked(data);
    s.unlock(common::PIN).expect("the vault opens in this process");
    let (rich, poor) = ("0x00000000000000000000000000000000000000a1".to_string(), "0x00000000000000000000000000000000000000a2".to_string());
    eravon_vault::store::change_identity(data, &me, |t| t.former = vec![rich.clone(), poor.clone()]).expect("the formers laid");
    let n = node();
    n.set(Scene { chain: Some(10), call: Some("0".repeat(64)), natives: vec![(rich.clone(), "\"0x1\"".into()), (poor.clone(), "\"0x0\"".into())], ..Scene::default() });
    let held = eravon_cli::vaultverbs::rotate::former_on_ask(data, &me, 10, Some(std::slice::from_ref(&n.url))).expect("the chain reads");
    assert_eq!(held, vec![rich.clone()], "victim: a person whose former key holds coin on a chain added after the rotation, with no record there");
    n.set(Scene { chain: Some(10), call: Some("0".repeat(64)), natives: vec![(rich.clone(), "\"0x0\"".into()), (poor.clone(), "\"0x0\"".into())], ..Scene::default() });
    assert!(eravon_cli::vaultverbs::rotate::former_on_ask(data, &me, 10, Some(std::slice::from_ref(&n.url))).expect("the chain reads").is_empty(), "no record and no coin: nothing listed");
}
