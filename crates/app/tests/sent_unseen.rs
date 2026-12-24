mod common;

use common::*;
use eravon_cli::deskops::{direct, underway};
use eravon_wallet::send::{Ask, Held};
use eravon_wallet::tx::{self, Keep};

const TO: &str = "0x00000000000000000000000000000000000000b0";

fn wire(nodes: &[&Node]) -> eravon_cli::shared::Wire {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    eravon_cli::shared::Wire {
        t: eravon_chain::transport::Auto::web_roots().expect("a transport"),
        table: eravon_chain::table::Table::new(31_337, nodes.iter().map(|n| n.url.clone()).collect()).expect("a table"),
        source: eravon_cli::home::Source::Inline,
        chain_id: 31_337,
        logic: String::new(),
        registries: Vec::new(),
    }
}

#[test]
fn a_payment_no_node_took_is_listed_as_not_sent_and_never_as_waiting() {
    let h = Home::new("sent-unseen");
    // SAFETY: this test is the only one in its process; every read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let s = eravon_vault::session::Session::borrowed(h.data_s()).expect("open");
    let k = Keep { data: h.data_s(), writer: "t", owner: &h.address };
    let (a, b) = (node(), node());
    let on = |scene: fn() -> Scene| [&a, &b].iter().for_each(|n| n.set(Scene { chain: Some(31_337), ..scene() }));
    on(|| Scene { refuse: true, ..Scene::default() });
    let w = wire(&[&a, &b]);
    let f = eravon_cli::shared::Flags::named(&[("to", TO), ("amount", "5"), ("send", "true"), ("wait", "0")]);
    let again = || Ok(wire(&[&a, &b]));
    let got = eravon_wallet::send::send_out(&k, &again, &s, &h.address, &Ask { flags: &f, seller: false, vouched: true, held: &|_| Ok(Held::default()), all_shown: false }, &|| true);
    assert!(got.is_err(), "no node took it");
    let hash = a.hash(0);
    let listed = || tx::list(h.data_s(), &h.address).expect("the list").into_iter().map(|t| (t.hash.clone(), t.kind.clone(), t.amount.clone(), t.payee.clone(), t.lost())).collect::<Vec<_>>();
    let row = |lost| vec![(hash.clone(), "send".to_string(), "5".to_string(), TO.to_string(), lost)];
    assert_eq!(listed(), row(false), "written down before it was handed over");
    assert_eq!(direct::gone(&w, &hash), Ok(true), "held by no node, its nonce unused");
    on(|| Scene { latest: 1, pending: Some(1), ..Scene::default() });
    assert_eq!(direct::gone(&w, &hash), Ok(true), "victim: a person whose payment lost its nonce to another and waits for it for ever");
    assert_eq!(listed(), row(true), "and that is kept: nobody asks a node about it again");
    let asked = a.asked("eth_getTransactionReceipt");
    assert!(tx::fill(&k, &w).is_ok_and(|(n, _)| n == 0));
    assert_eq!((a.asked("eth_getTransactionReceipt"), listed()), (asked, row(true)));
    underway::kept(&hash);
    assert!(listed().is_empty());
}

#[test]
fn every_road_that_moves_money_from_the_wallet_names_what_it_sends() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../eravon-wallet/src");
    let mut roads = 0;
    for f in std::fs::read_dir(src).expect("the wallet's source") {
        let at = f.expect("a file").path();
        let text = std::fs::read_to_string(&at).unwrap_or_default();
        for l in text.split("\n#[cfg(test)]\nmod tests").next().unwrap_or_default().lines() {
            if ["deliver_key(", "direct_ours(", "direct_noted("].iter().any(|c| l.contains(&format!("eravon_cli::send::{c}"))) && !l.contains("self.o") {
                roads += 1;
                assert!(l.contains("named(k, "), "victim: a payment cut off that wallet-tx never lists: {}: {l}", at.display());
            }
        }
        for (i, _) in text.match_indices("Direct { key: &key, o: &o,") {
            roads += 1;
            assert!(text[..i].contains("let o = tx::named(k, "), "{}", at.display());
        }
    }
    assert_eq!(roads, 8, "a new road is looked at here");
}
