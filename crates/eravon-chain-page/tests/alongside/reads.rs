use eravon_chain as theirs;
use eravon_chain_page as ours;
use eravon_literals::json::Out;

use crate::world::{alike, err, ok, quoted, run, Ask, Say, World};

const CHAIN: u64 = 8_453;
const HEAD: u64 = 90_000_000;

fn a(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(20))
}

fn h(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(32))
}

fn log(at: &str, block: u64, topic: &str) -> String {
    format!(r#"{{"address":"{at}","blockHash":"{}","blockNumber":"0x{block:x}","data":"0x","logIndex":"0x1","removed":false,"topics":["{topic}"],"transactionHash":"{}","transactionIndex":"0x0"}}"#, h(0xbb), h(0xcc))
}

fn receipt(block: u64, status: u64) -> String {
    format!(r#"{{"blockNumber":"0x{block:x}","contractAddress":null,"effectiveGasPrice":"0x1","gasUsed":"0x5208","logs":[{}],"status":"0x{status:x}","transactionHash":"{}"}}"#, log(&a(0xb0), block, &h(1)), h(9))
}

fn plain(q: &Ask) -> (u64, Say) {
    match q.method {
        "eth_chainId" => quoted(&format!("0x{CHAIN:x}")),
        "eth_blockNumber" => quoted(&format!("0x{HEAD:x}")),
        "eth_getBlockByNumber" => ok(format!(r#"{{"baseFeePerGas":"0x7","hash":"{}","number":"0x{:x}","timestamp":"0x{:x}"}}"#, h(0xbb), q.number(0), 1_800_000_000 + q.number(0) * 2 % 1_000)),
        "eth_getCode" => quoted("0x6001"),
        "eth_getBalance" => quoted("0x21e19e0c9bab2400000"),
        "eth_call" => quoted(&format!("0x{:064x}", 1)),
        "eth_getTransactionReceipt" => ok(receipt(HEAD - 5_000, 1)),
        "eth_getTransactionByHash" => ok(format!(r#"{{"blockNumber":"0x{:x}","from":"{}","input":"0x","to":"{}","value":"0x0"}}"#, HEAD - 5_000, a(1), a(2))),
        "eth_getLogs" => {
            let (from, to) = q.range();
            ok(format!("[{}]", if (from..=to).contains(&(HEAD - 9)) { log(&a(0xb0), HEAD - 9, &h(1)) } else { String::new() }))
        }
        _ => err(-32_601, "method not found"),
    }
}

fn shown<X: std::fmt::Debug>(r: Result<(X, &'static str, usize), &'static str>) -> String {
    match r {
        Ok((v, agreement, n)) => format!("{v:?} {agreement} {n}"),
        Err(name) => name.to_string(),
    }
}

macro_rules! both_say {
    ($w:expr, $f:ident) => {
        alike(
            $w,
            |t, tb| {
                use theirs as chain;
                $f!(chain, t, tb)
            },
            |t, tb| {
                use ours as chain;
                $f!(chain, t, tb)
            },
        )
    };
}

macro_rules! said_of {
    ($r:expr) => {
        shown($r.map(|(v, r)| (v, r.agreement.word(), r.endpoints)).map_err(|f| f.name()))
    };
}

macro_rules! code {
    ($c:ident, $t:ident, $tb:ident) => {
        said_of!($c::read::code($t, $tb, &a(3), $c::seam::TAG_LATEST))
    };
}

macro_rules! balance {
    ($c:ident, $t:ident, $tb:ident) => {
        said_of!($c::read::balance($t, $tb, &a(3), $c::seam::TAG_LATEST))
    };
}

macro_rules! call {
    ($c:ident, $t:ident, $tb:ident) => {
        said_of!($c::read::call($t, $tb, &a(3), "0x01020304", $c::seam::TAG_LATEST))
    };
}

macro_rules! height {
    ($c:ident, $t:ident, $tb:ident) => {
        shown($c::read::height($t, $tb).map(|(h, _)| (h, "", 0)).map_err(|f| f.name()))
    };
}

macro_rules! now {
    ($c:ident, $t:ident, $tb:ident) => {
        shown($c::clock::now($t, $tb).map(|(n, r)| ((n.block, n.timestamp), r.agreement.word(), r.endpoints)).map_err(|f| f.name()))
    };
}

macro_rules! receipt {
    ($c:ident, $t:ident, $tb:ident) => {
        shown($c::read::read_agreed($t, $tb, $c::seam::M_GET_RECEIPT, vec![Out::S(h(9))]).map(|r| (r.value.clone(), r.agreement.word(), r.endpoints)).map_err(|f| f.name()))
    };
}

macro_rules! transaction {
    ($c:ident, $t:ident, $tb:ident) => {
        said_of!($c::read::transaction($t, $tb, &h(9)))
    };
}

macro_rules! board {
    ($c:ident, $t:ident, $tb:ident) => {
        said_of!($c::read::logs_asked($t, $tb, &$c::read::LogAsk::named(Some(&a(0xb0)), vec![vec![h(1)], vec![h(2)]], 1, 0, $c::seam::Upto::Latest)))
    };
}

macro_rules! anywhere {
    ($c:ident, $t:ident, $tb:ident) => {
        said_of!($c::read::logs_asked($t, $tb, &$c::read::LogAsk::named(None, vec![vec![h(1)], vec![h(2)]], 1, 0, $c::seam::Upto::Latest)))
    };
}

macro_rules! instance {
    ($c:ident, $t:ident, $tb:ident) => {
        said_of!($c::read::logs_asked($t, $tb, &$c::read::LogAsk::instance(&a(0xb0), $c::read::Deployed::Look, 0, $c::seam::Upto::Latest)))
    };
}

macro_rules! instances {
    ($c:ident, $t:ident, $tb:ident) => {
        shown($c::read::logs_of_instances($t, $tb, &[$c::read::Sought::of(&a(0xb0), Some(HEAD - 50)), $c::read::Sought::of(&a(0xb1), None)]).map(|v| (v, "", 0)).map_err(|f| f.name()))
    };
}

fn every(w: &World) -> Vec<String> {
    vec![
        both_say!(w, code), both_say!(w, balance), both_say!(w, call), both_say!(w, height), both_say!(w, now), both_say!(w, receipt), both_say!(w, transaction), both_say!(w, board), both_say!(w, instance), both_say!(w, instances),
    ]
}

#[test]
fn what_every_node_says_alike() {
    let said = every(&World::new(CHAIN, 3, 0, plain));
    assert!(said.iter().all(|s| !s.starts_with("E_")), "{said:?}");
    assert!(said[0].contains("agreed 2"), "{}", said[0]);
}

#[test]
fn one_lying_node_is_outvoted() {
    let said = every(&World::new(CHAIN, 3, 0, |q| match (q.node, q.method) {
        (1, "eth_getCode") => quoted("0x"),
        (1, "eth_getBalance") => quoted("0x1"),
        (1, "eth_call") => quoted(&format!("0x{:064x}", 0)),
        (1, "eth_getTransactionReceipt") => ok(receipt(HEAD - 5_000, 0)),
        (1, "eth_getLogs") => ok("[]"),
        (1, "eth_getBlockByNumber") => ok(format!(r#"{{"baseFeePerGas":"0x7","number":"0x{:x}","timestamp":"0x1"}}"#, q.number(0))),
        _ => plain(q),
    }));
    assert!(said.iter().all(|s| !s.starts_with("E_")), "{said:?}");
    assert!(said[0].starts_with("[96, 1]"), "victim: a buyer told a contract is not there by one node of three: {}", said[0]);
}

#[test]
fn one_against_one_is_no_answer() {
    for lying in ["eth_getCode", "eth_getBalance", "eth_call", "eth_getLogs", "eth_getTransactionReceipt"] {
        let w = World::new(CHAIN, 2, 0, move |q| match (q.node, q.method) {
            (1, m) if m == lying => match m {
                "eth_getCode" => quoted("0x60"),
                "eth_getBalance" => quoted("0x1"),
                "eth_call" => quoted(&format!("0x{:064x}", 0)),
                "eth_getLogs" => ok("[]"),
                _ => ok(receipt(HEAD - 5_000, 0)),
            },
            _ => plain(q),
        });
        let said = match lying {
            "eth_getCode" => both_say!(&w, code),
            "eth_getBalance" => both_say!(&w, balance),
            "eth_call" => both_say!(&w, call),
            "eth_getLogs" => both_say!(&w, board),
            _ => both_say!(&w, receipt),
        };
        assert_eq!(said, "E_CHAIN_DISAGREE", "{lying}: victim: a buyer who pays on whichever of the two answered first");
    }
}

#[test]
fn a_node_that_answers_alone_is_said_to_be_alone() {
    let w = World::new(CHAIN, 3, 0, |q| if q.node > 0 { (0, Say::Http(503)) } else { plain(q) });
    let said = every(&w);
    assert!(said[0].contains("single 1") && said[2].contains("single 1"), "{said:?}");
    let one = World::new(CHAIN, 1, 0, plain);
    assert!(every(&one)[0].contains("single 1"));
}

#[test]
fn no_node_answers_and_a_limited_node_is_no_vote() {
    for (status, name) in [(503, "E_CHAIN_ENDPOINT"), (429, "E_CHAIN_ENDPOINT")] {
        let w = World::new(CHAIN, 3, 0, move |_| (0, Say::Http(status)));
        assert_eq!(both_say!(&w, code), name);
        assert_eq!(both_say!(&w, height), name);
        assert_eq!(both_say!(&w, board), name);
    }
    let w = World::new(CHAIN, 3, 0, |_| (0, Say::Late));
    assert_eq!(both_say!(&w, code), "E_CHAIN_TRANSPORT");
    let w = World::new(CHAIN, 3, 0, |q| if q.node == 2 { (0, Say::Http(429)) } else { plain(q) });
    assert!(both_say!(&w, code).contains("agreed 2"));
}

#[test]
fn a_node_behind_is_read_around_and_one_too_far_behind_is_refused() {
    for (late, reached) in [(0, HEAD), (2, HEAD - 3)] {
        let w = World::new(CHAIN, 3, 0, move |q| {
            let said = if q.node == 0 && q.method == "eth_blockNumber" { Say::Ok(format!("\"0x{:x}\"", HEAD - 3)) } else { plain(q).1 };
            (u64::from(q.node == late), said)
        });
        assert_eq!(both_say!(&w, height), format!("{reached}  0"), "the first two to answer decide");
    }
    let two = World::new(CHAIN, 2, 0, |q| if q.node == 0 && q.method == "eth_blockNumber" { quoted(&format!("0x{:x}", HEAD - 3)) } else { plain(q) });
    assert_eq!(both_say!(&two, height), format!("{}  0", HEAD - 3), "two nodes: as far as both have come");
    let far = World::new(CHAIN, 2, 0, |q| if q.node == 0 && q.method == "eth_blockNumber" { quoted(&format!("0x{:x}", HEAD - 5_000)) } else { plain(q) });
    assert_eq!(both_say!(&far, height), "E_CHAIN_DISAGREE");
    assert_eq!(both_say!(&far, code), "E_CHAIN_DISAGREE");
}

#[test]
fn now_is_the_block_two_places_have_reached() {
    let w = World::new(CHAIN, 3, 0, |q| match (q.node, q.method) {
        (2, "eth_blockNumber") => (3, Say::Ok(format!("\"0x{:x}\"", HEAD + 1))),
        _ => plain(q),
    });
    assert!(both_say!(&w, now).starts_with(&format!("({HEAD}, ")));
}

#[test]
fn a_node_on_another_chain_is_no_place() {
    let w = World::new(CHAIN, 3, 0, |q| match (q.node, q.method) {
        (2, "eth_chainId") => quoted("0xa"),
        (2, "eth_getCode") => (5, quoted("0x").1),
        (1, "eth_getCode") => (0, Say::Http(503)),
        _ => plain(q),
    });
    assert!(both_say!(&w, code).contains("single 1"));
    macro_rules! acted {
        ($c:ident, $t:ident, $tb:ident) => {
            shown(match $c::read::height($t, $tb) {
                _ => $c::read::code($t, $tb, &a(3), $c::seam::TAG_LATEST),
            }.and_then(|(_, r)| r.to_act_on($tb, "x")).map(|()| ((), "", 0)).map_err(|f| f.name()))
        };
    }
    assert_eq!(both_say!(&w, acted), "E_CHAIN_UNREAD", "victim: a buyer who pays again because one node says nothing came");
    let two = World::new(CHAIN, 2, 0, |q| if q.node == 1 && q.method == "eth_chainId" { quoted("0xa") } else { plain(q) });
    assert!(!both_say!(&two, acted).starts_with("E_"), "the other node serves another chain: one place is all there is");
}

#[test]
fn a_place_without_a_name_is_asked_once_more() {
    let nameless = World::new(CHAIN, 2, 0, |q| match (q.node, q.method) {
        (0, "eth_chainId") => err(-32_601, "method not found"),
        (1, m) if m != "eth_chainId" => (0, Say::Http(503)),
        _ => plain(q),
    });
    assert_eq!(both_say!(&nameless, balance), "E_CHAIN_UNREAD", "victim: a buyer shown the state of another chain by the one node that answered");
    let silent = World::new(CHAIN, 2, 0, |q| match (q.node, q.method) {
        (0, "eth_chainId") => (0, Say::Http(503)),
        (1, m) if m != "eth_chainId" => (0, Say::Http(503)),
        _ => plain(q),
    });
    let t = silent.ours();
    let (said, _) = run(&silent, move || ours::read::balance(&ours::transport::Auto, &t, &a(3), "latest").map(|_| ()).map_err(|f| f.name()));
    assert_eq!(said, Err("E_CHAIN_ENDPOINT"), "a node that cannot say its chain is asked nothing else");
}

#[test]
fn a_revert_said_by_one_node_does_not_lead_the_refusal() {
    let two = World::new(CHAIN, 3, 0, |q| match (q.node, q.method) {
        (0, "eth_call") => err(3, "execution reverted"),
        (_, "eth_call") => (0, Say::Http(503)),
        _ => plain(q),
    });
    assert_eq!(both_say!(&two, call), "E_CHAIN_ENDPOINT", "victim: a buyer told the contract refused while one node of three said so");
    let all = World::new(CHAIN, 3, 0, |q| if q.method == "eth_call" { err(3, "execution reverted") } else { plain(q) });
    assert_eq!(both_say!(&all, call), "E_CHAIN_EXECUTION");
}

#[test]
fn a_receipt_not_there_yet_and_one_still_shallow_are_asked_again() {
    let none = World::new(CHAIN, 2, 0, |q| if q.method == "eth_getTransactionReceipt" { ok("null") } else { plain(q) });
    assert!(both_say!(&none, receipt).starts_with("Null"));
    let yet = World::new(CHAIN, 2, 0, |q| match (q.node, q.method) {
        (1, "eth_getTransactionReceipt") if q.nth < 2 => ok("null"),
        (_, "eth_getTransactionReceipt") => ok(receipt(HEAD - 1, 1)),
        _ => plain(q),
    });
    assert!(both_say!(&yet, receipt).contains("agreed 2"));
    let shallow = |settles: usize| {
        World::new(CHAIN, 2, 0, move |q| match (q.node, q.method) {
            (1, "eth_getTransactionReceipt") if q.nth < settles => ok(receipt(HEAD - 2, 1)),
            (_, "eth_getTransactionReceipt") => ok(receipt(HEAD - 1, 1)),
            _ => plain(q),
        })
    };
    let w = shallow(2);
    let t = w.ours();
    let (said, took) = run(&w, move || ours::read::read_agreed(&ours::transport::Auto, &t, ours::seam::M_GET_RECEIPT, vec![Out::S(h(9))]).map(|r| r.endpoints).map_err(|f| f.name()));
    assert_eq!((said, took), (Ok(2), 2_000), "two blocks deep and told apart: waited for, twice");
    assert_eq!(both_say!(&shallow(usize::MAX), receipt), "E_CHAIN_DISAGREE");
    let deep = World::new(CHAIN, 2, 0, |q| if q.node == 1 && q.method == "eth_getTransactionReceipt" { ok(receipt(HEAD - 90_000, 0)) } else if q.method == "eth_getTransactionReceipt" { ok(receipt(HEAD - 90_000, 1)) } else { plain(q) });
    let t = deep.ours();
    let (said, took) = run(&deep, move || ours::read::read_agreed(&ours::transport::Auto, &t, ours::seam::M_GET_RECEIPT, vec![Out::S(h(9))]).map(|r| r.endpoints).map_err(|f| f.name()));
    assert_eq!((said, took), (Err("E_CHAIN_DISAGREE"), 0), "deep in the chain nothing is waited for");
}

#[test]
fn logs_told_apart_are_asked_of_the_nodes_not_waited_for() {
    let lists = |q: &Ask, i: usize| if i == q.node { ok("[]") } else { plain(q) };
    let w = World::new(CHAIN, 3, 0, move |q| match (q.node, q.method) {
        (2, "eth_getLogs") if q.nth == 0 => (500, plain(q).1),
        (_, "eth_getLogs") => lists(q, 1),
        _ => plain(q),
    });
    let t = w.ours();
    let ask = || ours::read::LogAsk::named(Some(&a(0xb0)), vec![vec![h(1)], vec![h(2)]], 1, 0, ours::seam::Upto::Latest);
    let (said, _) = run(&w, move || ours::read::logs_asked(&ours::transport::Auto, &t, &ask()).map(|(l, r)| (l.len(), r.endpoints)).map_err(|f| f.name()));
    assert_eq!(said, Ok((1, 2)), "the third node settles it");
    let split = World::new(CHAIN, 2, 0, move |q| if q.method == "eth_getLogs" { lists(q, 1) } else { plain(q) });
    assert_eq!(both_say!(&split, board), "E_CHAIN_DISAGREE", "victim: a buyer told the seller never posted the listing");
}

#[test]
fn an_index_behind_is_finished_by_the_nodes() {
    let w = World::new(CHAIN, 2, 1, |q| match (q.index, q.method) {
        (true, "eth_blockNumber") => quoted(&format!("0x{:x}", HEAD - 20)),
        (true, "eth_getLogs") => {
            let (from, to) = q.range();
            ok(format!("[{}]", if (from..=to).contains(&(HEAD - 700)) { log(&a(0xb0), HEAD - 700, &h(1)) } else { String::new() }))
        }
        (false, "eth_getLogs") if q.range().0 < HEAD - 20 => err(-32_000, "query exceeds max block range 100"),
        _ => plain(q),
    });
    let said = both_say!(&w, board);
    assert!(said.contains(&format!("0x{:x}", HEAD - 700)) && said.contains(&format!("0x{:x}", HEAD - 9)), "{said}");
}

#[test]
fn an_index_down_falls_to_the_nodes_only_where_an_address_is_named() {
    let w = World::new(CHAIN, 2, 1, |q| if q.index { (0, Say::Http(503)) } else { plain(q) });
    assert!(!both_say!(&w, board).starts_with("E_"));
    assert_eq!(both_say!(&w, anywhere), "E_CHAIN_LOG_INDEX");
}

macro_rules! side_by_side {
    ($c:ident, $t:ident, $tb:ident) => {{
        let of = |to| $c::read::LogAsk::named(Some(&a(0xb0)), vec![vec![h(1)], vec![h(2)]], 1, 0, to);
        let whole = $c::read::logs_asked($t, $tb, &of($c::seam::Upto::Latest));
        let short = $c::read::logs_asked($t, $tb, &of($c::seam::Upto::Block(HEAD - 5)));
        format!("{} | {}", said_of!(whole), said_of!(short))
    }};
}

#[test]
fn the_same_logs_asked_twice_at_once_both_come_back() {
    for down in [false, true] {
        let w = World::new(CHAIN, 2, 1, move |q| if q.index && down { (3, err(-32_000, "broken").1) } else { (if q.index { 3 } else { 0 }, plain(q).1) });
        let said = both_say!(&w, side_by_side);
        assert_eq!(said.matches(&format!("0x{:x}", HEAD - 9)).count(), 2, "victim: a buyer whose order page never ends: {said}");
    }
}

#[test]
fn a_table_with_no_public_node_asks_no_index() {
    let w = World::new(CHAIN, 2, 1, plain);
    let near = ours::endpoints::Table::new(CHAIN, vec!["http://127.0.0.1:1/".into(), "http://10.0.0.1/".into()]).unwrap().with_indexes(ours::table::Indexes::written(CHAIN, &[w.indexes[0].as_str()]));
    let reader = ours::drive::Reader::default();
    let ask = ours::read::LogAsk::named(None, vec![vec![h(1)], vec![h(2)]], 1, 0, ours::seam::Upto::Latest);
    let mut r = ours::drive::Reading::new(&reader, move || ours::read::logs_asked(&ours::transport::Auto, &near, &ask).map(|_| ()).map_err(|f| f.name()));
    let mut now = 0;
    let mut waiting = r.beat(now, None);
    loop {
        for q in &waiting.ask {
            assert!(!w.indexes.contains(&q.url), "victim: a household node's owner whose questions are read by a public log service");
        }
        if let Some(done) = waiting.done {
            assert!(done.is_ok());
            break;
        }
        let Some(q) = waiting.ask.first().map(|q| (q.ticket, q.method.clone())) else {
            now = waiting.wake_ms.expect("a wait");
            waiting = r.beat(now, None);
            continue;
        };
        let body = |v: &str| format!("{{\"id\":{},\"jsonrpc\":\"2.0\",\"result\":{v}}}", q.0).into_bytes();
        let said = match q.1.as_str() {
            "eth_chainId" => body(&format!("\"0x{CHAIN:x}\"")),
            "eth_blockNumber" => body(&format!("\"0x{HEAD:x}\"")),
            _ => body("[]"),
        };
        waiting = r.beat(now, Some((q.0, zikaron_webread::Came::Answer { status: 200, body: said })));
    }
}

#[test]
fn a_reading_that_never_ends_is_named_and_an_answer_in_any_order_says_the_same() {
    let w = World::new(CHAIN, 3, 0, plain);
    let t = w.ours();
    let mut n = 0u64;
    let reader = ours::drive::Reader::default();
    let mut r = ours::drive::Reading::new(&reader, move || {
        n += 1;
        ours::read::balance(&ours::transport::Auto, &t, &a(3), &ours::seam::quantity(n)).map(|_| ()).map_err(|f| f.name())
    });
    let mut asks: Vec<(u64, String)> = Vec::new();
    let mut beat = r.beat(0, None);
    let ended = loop {
        asks.extend(beat.ask.iter().map(|q| (q.ticket, q.method.clone())));
        if let Some(done) = beat.done {
            break done;
        }
        let (ticket, method) = asks.pop().expect("something out");
        let v = if method == "eth_chainId" { format!("\"0x{CHAIN:x}\"") } else { "\"0x1\"".into() };
        beat = r.beat(0, Some((ticket, zikaron_webread::Came::Answer { status: 200, body: format!("{{\"id\":{ticket},\"jsonrpc\":\"2.0\",\"result\":{v}}}").into_bytes() })));
    };
    assert_eq!(ended, Err(ours::drive::Endless));
    for order in 0..6u64 {
        let w = World::new(CHAIN, 3, 0, move |q| ([0, 1, 2, 2, 1, 0][(q.node as u64 + order) as usize % 6], plain(q).1));
        assert!(both_say!(&w, instances).contains("blockHash"), "order {order}");
    }
}

#[test]
fn an_error_swallowed_on_the_way_does_not_let_a_half_read_answer_out() {
    let w = World::new(CHAIN, 3, 0, plain);
    let t = w.ours();
    let (said, _) = run(&w, move || {
        let code = ours::read::code(&ours::transport::Auto, &t, &a(3), "latest").ok().map(|(c, _)| c.len());
        let balance = ours::read::balance(&ours::transport::Auto, &t, &a(3), "latest").map_or("0".to_string(), |(b, _)| b);
        (code, balance)
    });
    assert_eq!(said, (Some(2), "10000000000000000000000".to_string()), "victim: a buyer told an address is empty because the question was still out");
}
