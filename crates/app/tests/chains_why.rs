mod common;

use common::{Home, PIN};

#[test]
fn a_list_of_several_chains_says_at_the_top_why_a_chain_was_not_read() {
    let h = Home::new("chains-why");
    // SAFETY: this test is the only one in its process; the in-process write below reads the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let list = |nodes: [&str; 2]| {
        eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
            eravon_vault::chains::set_nodes(s, 1, vec![nodes[0].to_string()]);
            let c = eravon_seal::ground::Chain { nodes: vec![nodes[1].to_string()], ..eravon_seal::ground::Chain::new(10, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
            eravon_vault::chains::put(s, c, eravon_vault::chains::Measured::default());
        })
        .expect("two chains");
        eravon_store::writer::let_go(h.data_s());
        h.run(&["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412900", "--passcode", PIN], |_| {})
    };
    let down = "http://127.0.0.1:9";
    let r = list([down, down]);
    assert_eq!((r.code, r.get("reason"), r.get("downToken")), (4, "E_UNCHECKED".to_string(), "E_CHAIN_TRANSPORT".to_string()), "victim: an agent that reads the top of the answer and cannot tell no connection from another cause: {} {}", r.text, r.err);
    let other = common::node();
    other.set(common::Scene { chain: Some(777), ..common::Scene::default() });
    let r = list([down, &other.url]);
    assert_eq!((r.code, r.get("reason"), r.get("downToken")), (4, "E_UNCHECKED".to_string(), "E_SOME_UNDONE".to_string()), "two causes: each is in its chain's answer: {} {}", r.text, r.err);
}
