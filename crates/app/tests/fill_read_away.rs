mod common;

use common::book::Book;
use common::{PIN, Scene, node};
use eravon_literals::constants::{FLOW_GASLESS, NETWORK_MAINNET, Protocol, protocol};
use eravon_store::settings::{Flow, FlowStep};
use eravon_wallet::{ahead, flows, gasless};

const TX: &str = "0xb1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1b1";

fn order(id: &str, me: &str, uid: &str) -> Flow {
    let mut f = Flow { id: id.into(), kind: FLOW_GASLESS.into(), from: 1, to: 1, coin: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48".into(), amount: "1000000".into(), key: me.into(), steps: vec![FlowStep { step: gasless::STEP_ORDER.into(), chain: 1, state: flows::LANDED.into(), tx: String::new() }], began: 1, ..Flow::default() };
    f.put(gasless::KEEP_UID, uid);
    f.put(gasless::KEEP_BLOCK, "1");
    f.put(gasless::KEEP_VALID_TO, "4000000000");
    f
}

fn traded(me: &str, uid: &str) -> String {
    let w = |n: u64| format!("{n:064x}");
    let pad = |a: &str| format!("{:0>64}", a.trim_start_matches("0x"));
    let u = uid.trim_start_matches("0x");
    let data = [pad("a0"), pad("ee"), w(1_000_000), w(777), w(0), w(0xc0), w((u.len() / 2) as u64), format!("{u:0<128}")].concat();
    let at = protocol(1, Protocol::CowSettlement).expect("the settlement contract").to_lowercase();
    format!("[{{\"address\":\"{at}\",\"blockHash\":\"0x{b}\",\"blockNumber\":\"0x20\",\"data\":\"0x{data}\",\"logIndex\":\"0x0\",\"removed\":false,\"topics\":[\"{t}\",\"0x{me}\"],\"transactionHash\":\"{TX}\",\"transactionIndex\":\"0x0\"}}]", b = "ab".repeat(32), t = eravon::hexfmt::encode(&eravon_standard::cow::trade_topic()), me = pad(me))
}

#[test]
fn an_exchange_that_filled_is_a_fill_however_often_the_list_was_read_before_the_step_looked_again() {
    let b = Book::new("read-away");
    let n = node();
    let uid = format!("0x{}", "5a".repeat(56));
    n.set(Scene { chain: Some(1), logs: Some(traded(&b.me, &uid)), time: Some(1_797_333_400), ..Scene::default() });
    b.nodes(&[(&NETWORK_MAINNET, &[n.url.as_str()][..])]);
    let data = b.h.data_s().to_string();
    let mut s = eravon_vault::session::Session::locked(&data);
    s.unlock(PIN).expect("it opens");
    let url = n.url.clone();
    let wires = move |chain: u64| -> Result<eravon_cli::shared::Wire, String> {
        let (table, source) = eravon_cli::home::table(chain, None, std::slice::from_ref(&url), None, None).map_err(|e| e.detail())?;
        let t = eravon_cli::home::transport(None, None, false).map_err(|e| e.detail())?;
        Ok(eravon_cli::shared::Wire { t, table, source, chain_id: chain, logic: eravon_cli::home::logic(None), registries: Vec::new() })
    };
    let k = eravon_wallet::tx::Keep { data: &data, writer: "t", owner: &b.me };
    for reads in 0..=2 {
        let id = format!("g{reads}");
        b.puts(order(&id, &b.me, &uid));
        (0..reads).for_each(|_| drop(b.row(&id)));
        assert_eq!(b.kept(&id).is_some(), reads == 0, "a list that saw the fill lets the record go");
        let cancel = b.run("buyer-wallet-swap-cancel", &["--flow", &id, "--send", "true"]);
        assert_eq!(cancel.get("downToken"), "E_GL_FILLED", "victim: one told there is no such order, or that it still stands, when it filled ({reads} reads): {} {}", cancel.text, cancel.err);
        let got = ahead::turn_on(&k, &wires, &s, &b.me, &id, 0, &|| true).expect("looked");
        eravon_store::writer::let_go(&data);
        assert!(matches!(got, Some(ahead::Got::Filled(_))), "victim: one whose USDC was exchanged, told it was not used, and whose step was never sent ({reads} reads): {got:?}");
    }
    n.set(Scene { chain: Some(1), logs: Some("[]".into()), time: Some(4_000_000_001), ..Scene::default() });
    b.puts(order("late", &b.me, &uid));
    drop(b.row("late"));
    let got = ahead::turn_on(&k, &wires, &s, &b.me, "late", 0, &|| true).expect("looked");
    assert_eq!(got, Some(ahead::Got::Expired), "one that lapsed is still said to have");
}
