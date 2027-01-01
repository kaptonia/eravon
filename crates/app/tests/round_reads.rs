mod common;

use app::house::shell::Seat;
use common::{node, Home, Node, Scene, PIN};
use eravon_store::record::Kind;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const NOW: u64 = 1_758_412_900;
const ORDERS: usize = 24;

fn put_orders(h: &Home, me: &str, chains: &[u64]) {
    let s = eravon_vault::store::open_write(h.data_s(), "t", NOW).expect("writable");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let pack = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/packs/p001_ok.json")).expect("a pack");
    for n in 0..ORDERS {
        let chain = chains[n % chains.len()].to_string();
        s.put(me, Kind::OrderFile, &format!("o-{n:04}"), &[f("instance", &format!("0x{:040x}", n + 1)), f("mode", "key"), f("chainId", &chain), f("caseId", &format!("0x{:064x}", n + 1))], &[("pack.json".into(), pack.clone())], NOW).expect("the order");
    }
    drop(s);
    eravon_store::writer::let_go(h.data_s());
}

fn scene(chain: u64, head: u64) -> Scene {
    Scene { chain: Some(chain), logs: Some("[]".into()), call: Some(format!("{:064x}", 0)), head: common::ok(&format!("\"0x{head:x}\"")), ..Scene::default() }
}

fn put_goods(h: &Home, me: &str) {
    let s = eravon_vault::store::open_write(h.data_s(), "t", NOW).expect("writable");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let draft = eravon_goods::draft::Draft::default().seal();
    for n in 0..3 {
        let id = format!("p-{n:04}");
        s.put(me, Kind::TermsDocument, &format!("terms-{id}-v1"), &[f("termsHash", "0x01")], &[(eravon_goods::goods::PART_TERMS.into(), b"{}".to_vec())], NOW).expect("the terms");
        s.put(me, Kind::Payload, &eravon_goods::goods::listing_id(&id, 1), &[f("expiry", "1958412900"), f("version", "1"), f("link", "eravon://pay"), f("postedTx", "0x02"), f("postedHash", "0x03")], &[], NOW).expect("the listing");
        let fields = [f("title", "p"), f("draft", "false"), f("version", "1"), f("listed", "true"), f("chainId", "31337"), f("termsHash", "0x01"), f("termsId", &format!("terms-{id}-v1")), f("pending", "payout")];
        s.put(me, Kind::Product, &id, &fields, &[(eravon_goods::goods::PART_DRAFT.into(), draft.clone())], NOW).expect("the product");
    }
    drop(s);
    eravon_store::writer::let_go(h.data_s());
}

fn round(h: &Home, s: &eravon_vault::session::Session, me: &str, seat: Seat, nodes: &[(u64, Node)], turn: u64) {
    let data = h.data_s();
    let now = NOW + turn * 60;
    for (c, n) in nodes {
        n.set(scene(*c, 0x40 + turn));
    }
    let legs = nodes
        .iter()
        .map(|(c, n)| {
            let table = eravon_chain::endpoints::Table::new(*c, vec![n.url.clone()]).expect("a table");
            let plan = app::house::refresh::plan(s, data, me, seat, app::house::refresh::Cause::Period, None, now, app::house::Ticket::standing()).expect("a plan");
            app::house::refresh::Leg { table, refresh: Some((plan, None)), name: c.to_string() }
        })
        .collect::<Vec<_>>();
    let mut sh = app::house::shell::Shell::default();
    let mut landed = 0;
    app::house::refresh::trip(legs, std::time::Duration::from_secs(60), Arc::new(Mutex::new(Vec::new())), me.to_string(), Arc::new(Mutex::new(Vec::new())), &|| true, |chain, name, tick, failed, late| {
        let why = tick.as_ref().and_then(|t| t.pass.as_ref()).and_then(|p| p.failed.clone());
        assert!(!late && failed.is_none() && why.is_none(), "chain {chain}: {failed:?} {why:?}");
        assert!(app::house::sync::land(&mut sh, data, chain, &name, tick, None));
        landed += 1;
    });
    assert_eq!(landed, nodes.len());
    eravon_vault::round::within(&eravon_vault::round::Round::begin(), || {
        for (c, _) in nodes {
            match seat {
                Seat::Buyer => drop(app::house::buyer_home::BHome::open_on(s, data, me, *c)),
                Seat::Seller => drop(app::house::home::Home::open_on(data, me, *c)),
            }
        }
    });
    if seat == Seat::Seller {
        let mut g = app::house::seller::Goods::local(data, me, 0);
        let field = app::house::seller::Field { registries: Vec::new(), home: String::new() };
        g.sweep(data, me, &field, now, &eravon_goods::sign::Signer::of(Some(s), me), &[]);
        assert!(!g.swept.is_empty(), "the products owing a new signature were gone through: {:?}", g.said);
    }
}

fn on_disk(root: &std::path::Path) -> BTreeMap<std::path::PathBuf, (std::time::SystemTime, u64)> {
    let mut out = BTreeMap::new();
    let mut left = vec![root.to_path_buf()];
    while let Some(d) = left.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                left.push(e.path());
            } else {
                out.insert(e.path(), (m.modified().expect("a time"), m.len()));
            }
        }
    }
    out
}

#[test]
fn a_round_opens_each_order_once_whatever_the_chains_and_a_still_round_writes_nothing() {
    let mut h = Home::bare("round-reads");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address");
    // SAFETY: this test is the only one in its process; every read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let buyer = eravon_vault::accounts::other_seat(h.data_s(), &h.address).expect("the identity's buyer seat");
    let seller = h.address.clone();
    let nodes: Vec<(u64, Node)> = [31_337u64, 31_338, 31_339]
        .into_iter()
        .map(|c| {
            let n = node();
            (c, n)
        })
        .collect();
    let lay = |count: usize| {
        for me in [&seller, &buyer] {
            eravon_vault::store::change_home(h.data_s(), me, |s| {
                for (i, (c, n)) in nodes.iter().take(count).enumerate() {
                    let here = eravon_seal::ground::Chain { nodes: vec![n.url.clone()], chain_id: *c, ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_MAINNET) };
                    if i == 0 {
                        eravon_vault::chains::only(s, here);
                    } else {
                        eravon_vault::chains::put(s, here, eravon_vault::chains::Measured::default());
                    }
                }
            })
            .expect("the chains");
        }
        eravon_store::writer::let_go(h.data_s());
    };
    lay(1);
    put_orders(&h, &buyer, &[31_337, 31_338, 31_339]);
    put_goods(&h, &seller);
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens");

    let since = |was: eravon_vault::round::Reads| {
        let now = eravon_vault::round::reads();
        (now.records - was.records, now.boxes - was.boxes)
    };
    let was = eravon_vault::round::reads();
    round(&h, &s, &buyer, Seat::Buyer, &nodes[..1], 0);
    let (opened, listed_on_one) = since(was);
    assert_eq!(opened, ORDERS as u64, "one round opens each order once");
    lay(3);
    eravon_vault::kept::let_go();
    let was = eravon_vault::round::reads();
    round(&h, &s, &buyer, Seat::Buyer, &nodes, 1);
    let (opened, listed_on_three) = since(was);
    assert_eq!(opened, ORDERS as u64, "victim: a buyer whose idle window opens every order again for every chain and every page of every round");
    assert_eq!(listed_on_three, listed_on_one, "the boxes are gone through as often on three chains as on one");

    let was = eravon_vault::round::reads();
    let disk = on_disk(&h.root);
    round(&h, &s, &buyer, Seat::Buyer, &nodes, 2);
    assert_eq!(since(was).0, 0, "nothing on disk moved: no order is opened again");
    let moved = |was: &BTreeMap<_, _>| -> Vec<std::path::PathBuf> { on_disk(&h.root).into_iter().filter(|(p, m)| was.get(p) != Some(m)).map(|(p, _)| p).collect() };
    assert_eq!(moved(&disk), Vec::<std::path::PathBuf>::new(), "victim: a window left open that writes the disk every minute with nothing new on the chain");

    round(&h, &s, &seller, Seat::Seller, &nodes, 3);
    let disk = on_disk(&h.root);
    round(&h, &s, &seller, Seat::Seller, &nodes, 4);
    assert_eq!(moved(&disk), Vec::<std::path::PathBuf>::new(), "the same for a seller");
}
