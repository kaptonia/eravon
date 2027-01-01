mod common;
#[path = "common/fragile.rs"]
mod fragile;
#[path = "common/shelf.rs"]
mod shelf;

use common::board::shop;
use eravon_literals::constants::{FLOW_GASLESS, NETWORK_MAINNET, Protocol, protocol};
use eravon_store::settings::{Flow, FlowStep};
use eravon_wallet::{ahead, flows, gasless};
use fragile::Act;
use shelf::{drive, drive_whole, has, homes, up};

fn waiting(s: &common::board::Shop, id: &str, uid: &str, ids: &[&str]) {
    let me = s.h.address.clone();
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_secs();
    let mut f = Flow { id: id.into(), kind: FLOW_GASLESS.into(), from: 1, to: 1, coin: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48".into(), amount: "1000000".into(), key: me.clone(), steps: vec![FlowStep { step: gasless::STEP_ORDER.into(), chain: 1, state: flows::LANDED.into(), tx: String::new() }], began: wall, ..Flow::default() };
    f.put(gasless::KEEP_UID, uid);
    f.put(gasless::KEEP_BLOCK, "1");
    f.put(gasless::KEEP_VALID_TO, "4000000000");
    f.put(ahead::KEEP_FOR, "revoke");
    f.put(ahead::KEEP_ERRAND, &format!("{{\"ids\":[{}]}}", ids.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(",")));
    eravon_vault::store::change_identity(s.h.data_s(), &me, |t| t.flows.push(f)).expect("the exchange, on record");
    eravon_store::writer::let_go(s.h.data_s());
}

fn traded(me: &str, uids: &[String]) -> String {
    let w = |n: u64| format!("{n:064x}");
    let pad = |a: &str| format!("{:0>64}", a.trim_start_matches("0x"));
    let at = protocol(1, Protocol::CowSettlement).expect("the settlement contract").to_lowercase();
    let logs: Vec<String> = uids
        .iter()
        .enumerate()
        .map(|(i, uid)| {
            let u = uid.trim_start_matches("0x");
            let data = [pad("a0"), pad("ee"), w(1_000_000), w(777), w(0), w(0xc0), w((u.len() / 2) as u64), format!("{u:0<128}")].concat();
            format!("{{\"address\":\"{at}\",\"blockHash\":\"0x{b}\",\"blockNumber\":\"0x110\",\"data\":\"0x{data}\",\"logIndex\":\"0x{i:x}\",\"removed\":false,\"topics\":[\"{t}\",\"0x{me}\"],\"transactionHash\":\"0x{x}\",\"transactionIndex\":\"0x0\"}}", b = "ab".repeat(32), t = eravon::hexfmt::encode(&eravon_standard::cow::trade_topic()), me = pad(me), x = "b1".repeat(32))
        })
        .collect();
    format!("[{}]", logs.join(","))
}

#[test]
fn a_take_down_of_two_cut_off_while_its_fee_was_being_got_goes_on_by_itself_and_names_the_one_that_did_not_go() {
    let s = shop();
    let me = s.h.address.clone();
    let uid = |b: &str| format!("0x{}", b.repeat(56));
    let logs = traded(&me, &[uid("5a"), uid("5b")]);
    let topic = eravon::hexfmt::encode(&eravon_standard::cow::trade_topic());
    let (a, b) = (up(&s, "lamp", 1, 1), up(&s, "cup", 1, 2));
    let (c, d) = (up(&s, "bowl", 1, 3), up(&s, "dish", 1, 4));
    let shut = a.terms_hash[2..].to_string();
    let url = fragile::node(&s.board, 1, std::sync::Arc::new(move |_, body| {
        if body.contains("eth_getLogs") && body.contains(&topic[2..]) {
            Act::Say(logs.clone())
        } else if body.contains("eth_estimateGas") && body.contains(&shut) {
            Act::Refuse
        } else {
            Act::Answer
        }
    }));
    homes(&s, &[(&NETWORK_MAINNET, &url)]);
    let down = || s.board.lock().unwrap().revoked.clone();

    waiting(&s, "g1", &uid("5a"), &["bowl", "dish"]);
    let g = drive(&s, r#"{"do":"refresh"}"#);
    assert_eq!((down().contains(&c.terms_hash), down().contains(&d.terms_hash)), (true, true), "victim: a seller who closed the app while the fee was being got, and whose products stay on sale: {g:?}");

    waiting(&s, "g2", &uid("5b"), &["lamp", "cup"]);
    let v = drive_whole(&s, r#"{"do":"refresh"}"#);
    let g = v.member("goods").cloned().expect("the products");
    assert_eq!((down().contains(&a.terms_hash), down().contains(&b.terms_hash)), (false, true), "one refused holds back no other: {g:?}");
    let refused: Vec<String> = g.member("took").and_then(|x| x.as_arr()).into_iter().flatten().filter(|x| x.member("refused").is_some()).filter_map(|x| x.member("name").and_then(|n| n.as_str()).map(str::to_string)).collect();
    assert_eq!((has(&g, "took", "name").len(), refused), (2, vec!["lamp".to_string()]), "victim: a seller told only of the last one, which went well: {g:?}");
    let told = format!("{:?}", v.member("toasts"));
    assert!(told.contains("lamp"), "the notice names it: {told}");
}
