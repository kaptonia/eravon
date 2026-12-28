mod common;

use common::board::shop;
use common::PIN;

const VAULT: &str = "0x00000000000000000000000000000000000000f7";

#[test]
fn a_vault_that_never_registered_and_holds_nothing_says_so_and_gives_the_one_call_that_registers() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    let mut open = eravon_vault::session::Session::locked(&data);
    open.unlock(PIN).expect("the vault opens");
    eravon_vault::store::change_home(&data, &me, |h| {
        eravon_vault::chains::only(h, eravon_seal::ground::Chain { nodes: vec![s.url.clone()], log_indexes: vec![s.url.clone()], ..eravon_seal::ground::Chain::new(1, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) });
    })
    .expect("the chain");
    eravon_payways::ways::save(&data, "t", 1_758_500_000, &me, &eravon_payways::ways::Edit { fund: Some(VAULT.into()), ..Default::default() }).expect("the vault is set");
    let mut w = app::house::wallet::Wallet::open(&open, &data, &me, true);
    w.read_vault(&data, &me);
    let v = w.vaults.first().expect("one chain").1.clone().expect("read");
    assert!(v.rows.is_empty() && v.bound == Some(false), "victim: a seller whose buyers cannot pay and whose wallet neither says why nor has a key for it: {:?}", v.bound);
    w.vault_setup(&open, &data, &me, "", 1_758_500_000, 1, "", "", "", &|| true);
    let set = w.vault_set.clone().expect("worked out");
    let app::house::wallet::Setup::Calls(calls) = set.calls.expect("calls") else { panic!("calls to sign elsewhere") };
    assert_eq!(calls.len(), 1, "the registration and nothing else: no allowance is asked for");
    assert_eq!(calls[0].data, eravon_standard::call::accept_funding(eravon_literals::constants::STANDARD_TABLE.logic, &me).expect("a call").data);
    s.board.lock().unwrap().registered = true;
    w.read_vault(&data, &me);
    assert_eq!(w.vaults[0].1.as_ref().expect("read").bound, Some(true), "read again after the vault sent it");
}
