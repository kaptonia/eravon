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
    let kept = eravon_os::machine::of(&eravon_os::machine::pointer_dir(&h.home)).expect("the machine folder").0.join(underway::ROW_DIR).join(&hash);
    let bytes = std::fs::read(&kept).expect("the row on disk");
    let plain = |b: &[u8]| String::from_utf8_lossy(b).to_ascii_lowercase().contains(TO.trim_start_matches("0x"));
    assert!(!plain(&bytes), "victim: a person whose machine is read by another while it is locked, who learns whom they paid and how much");
    let known = eravon_vault::kept::of(&kept);
    let first = underway::of(std::slice::from_ref(&h.address)).into_iter().next().expect("read back");
    assert_eq!((first.hash.as_str(), eravon_vault::kept::of(&kept)), (hash.as_str(), known), "reading it writes nothing");
    a.set(Scene { chain: Some(31_337), pending: Some(1), holds: true, ..Scene::default() });
    b.set(Scene { chain: Some(31_337), pending: Some(0), ..Scene::default() });
    let next = |ours: &[(u64, String)]| eravon_chain::sending::next_nonce(&w.t, &w.table, &h.address, ours).expect("a nonce");
    let flying = underway::flying(31_337, &h.address);
    assert_eq!((flying.clone(), next(&flying), next(&[])), (vec![(0, hash.clone())], 1, 0), "victim: a person whose payment, cut off on its way and held by one node only, is replaced by the next one they make");
    on(|| Scene { refuse: true, ..Scene::default() });
    assert_eq!(direct::gone(&w, &hash), Ok(true), "held by no node, its nonce unused");
    on(|| Scene { latest: 1, pending: Some(1), ..Scene::default() });
    assert_eq!(direct::gone(&w, &hash), Ok(true), "victim: a person whose payment lost its nonce to another and waits for it for ever");
    assert_eq!(listed(), row(true), "and that is kept: nobody asks a node about it again");
    assert!(underway::flying(31_337, &h.address).is_empty(), "one never sent holds no nonce");
    let asked = a.asked("eth_getTransactionReceipt");
    assert!(tx::fill(&k, &w).is_ok_and(|(n, _)| n == 0));
    assert_eq!((a.asked("eth_getTransactionReceipt"), listed()), (asked, row(true)));
    underway::kept(&hash);
    assert!(listed().is_empty());

    let machine = eravon_store::writer::machine_dir().expect("the machine folder");
    let calls = || tree(&machine.join(direct::CALL_DIR)).into_iter().map(|(at, _)| at).collect::<Vec<_>>();
    let send = |amount: &str| {
        let f = eravon_cli::shared::Flags::named(&[("to", TO), ("amount", amount), ("send", "true"), ("wait", "0")]);
        eravon_wallet::send::send_out(&k, &again, &s, &h.address, &Ask { flags: &f, seller: false, vouched: true, held: &|_| Ok(Held::default()), all_shown: false }, &|| true)
    };
    let left = calls();
    on(|| Scene { latest: 1, pending: Some(1), ..Scene::default() });
    assert!(send("6").is_ok(), "taken, its receipt not waited for");
    let new: Vec<_> = calls().into_iter().filter(|c| !left.contains(c)).collect();
    assert_eq!(new.len(), 1, "its call is kept for a resend");
    on(|| Scene { latest: 2, pending: Some(2), receipt: Some("{\"blockNumber\":\"0x40\",\"effectiveGasPrice\":\"0x1\",\"gasUsed\":\"0x5208\",\"status\":\"0x1\"}".into()), ..Scene::default() });
    assert!(tx::fill(&k, &w).is_ok_and(|(n, _)| n == 1), "the wallet reads it landed");
    assert!(!new[0].exists(), "victim: a person whose payment landed long ago, whose call stays on the disk because nobody asked after that send again");

    on(|| Scene { latest: 2, pending: Some(2), refuse: true, ..Scene::default() });
    assert!(send("7").is_err(), "no node took it");
    let secret = s.key_for(&h.address).expect("the key");
    let d = direct::open(&h.address, &secret).expect("the sends").into_iter().find(|d| calls().iter().any(|c| !left.contains(c) && c.file_name() == std::path::Path::new(&d.dir).file_name())).expect("on its way");
    let dir = std::path::Path::new(&d.dir);
    assert_eq!(direct::call_of(&machine, dir).expect("read").expect("there").value, "7");
    let on_disk = || tree(&machine).into_iter().filter(|(at, _)| at.to_string_lossy().contains("sent-direct")).collect::<Vec<_>>();
    let (was, sent) = (on_disk(), a.broadcasts() + b.broadcasts());
    app::keybox::lock();
    let locked = |n: &eravon_cli::deskops::No| n.name == "E_VAULT_LOCKED";
    assert!(direct::call_of(&machine, dir).is_err_and(|n| locked(&n)), "locked is not the same as never kept");
    assert!(direct::resend(h.data_s(), &h.address, &w, &d, &secret, true).is_err_and(|n| locked(&n)), "victim: a person whose wallet locks as they send again, told the call was never kept and to void the payment");
    let asked = eravon_cli::shared::commit_in_flight(&w, &h.address, &secret, TO, &[0; 32], &|_| true);
    assert!(asked.is_err_and(|e| e.detail().contains("E_VAULT_LOCKED")), "victim: a party whose evidence is on its way, sent a second time because the first could not be read");
    let call = eravon_standard::call::Call { to: TO.into(), data: Vec::new() };
    let o = eravon_cli::send::Opts { wait: Some(0), ..Default::default() };
    assert!(eravon_cli::send::direct(&|| Ok(secret), &o, &w, eravon_cli::send::Sender { data: h.data_s(), who: &h.address }, &call, "8").is_err(), "locked: refused");
    assert_eq!((on_disk().len(), a.broadcasts() + b.broadcasts()), (was.len() + 1, sent), "nothing handed over; only the chain of the refused one is written");
    assert!(was.iter().all(|f| on_disk().contains(f)), "nothing that was there is changed or taken away");
    app::keybox::unlock(PIN).expect("open again");
    std::fs::remove_file(machine.join(direct::CALL_DIR).join(dir.file_name().expect("a name"))).expect("taken away");
    assert_eq!(direct::call_of(&machine, dir), Ok(None), "never kept is said as never kept");
}

#[test]
fn every_road_that_moves_money_from_the_wallet_names_what_it_sends() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../eravon-wallet/src");
    let mut roads = 0;
    for f in std::fs::read_dir(src).expect("the wallet's source") {
        let at = f.expect("a file").path();
        let text = std::fs::read_to_string(&at).unwrap_or_default();
        for l in text.split("\n#[cfg(test)]\nmod tests").next().unwrap_or_default().lines() {
            if ["deliver_key(", "direct(", "direct_noted("].iter().any(|c| l.contains(&format!("eravon_cli::send::{c}"))) && !l.contains("self.o") {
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
