#![allow(dead_code)]

use eravon_literals::constants as k7;
use eravon_literals::json::In;
use eravon_standard::abi::{self, Val};
use eravon_standard::chain::status_col;
use eravon_standard::{call, order::hex_of, sol};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

pub const CHAIN: u64 = 1;
pub const HEAD: u64 = 26_900_000;
pub const NOW: u64 = 1_790_000_000;

#[derive(Clone)]
pub struct Rec {
    pub address: String,
    pub topics: Vec<String>,
    pub data: String,
    pub block: u64,
    pub tx: String,
}

#[derive(Default)]
pub struct Told {
    pub now: u64,
    pub down: bool,
    pub recs: Vec<Rec>,
    pub codes: HashMap<String, String>,
    pub balances: HashMap<String, u64>,
    pub stages: HashMap<String, String>,
    pub statuses: HashMap<String, String>,
    pub seats: HashMap<String, String>,
    pub txs: HashMap<String, String>,
}

#[derive(Clone)]
pub struct Node {
    pub url: String,
    told: Arc<Mutex<Told>>,
}

pub fn word(n: u64) -> String {
    format!("{n:064x}")
}

pub fn topic(a: &str) -> String {
    format!("0x{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
}

pub fn at(logic: &str, case: &[u8; 32]) -> String {
    eravon_standard::chain::instance_at(logic, case).to_ascii_lowercase()
}

pub fn runtime(logic: &str) -> String {
    hex_of(&eravon_terms::derive::runtime(logic))
}

pub fn status_of(cols: &[(usize, String)]) -> String {
    (0..16).map(|i| cols.iter().find(|(c, _)| *c == i).map_or(word(0), |(_, w)| w.clone())).collect()
}

pub fn phase(n: u64, seats: u64) -> Vec<(usize, String)> {
    vec![(status_col::PHASE, word(n)), (status_col::SEATS, word(seats))]
}

pub fn published(registry: &str, by: &str, doc: &[u8], block: u64) -> Rec {
    let topics = vec![hex_of(&sol::REGISTRY_EVENTS[0].topic0()), topic(by), hex_of(&eravon_terms::derive::keccak(doc))];
    Rec { address: registry.to_ascii_lowercase(), topics, data: hex_of(&abi::encode(&[Val::Bytes(doc.to_vec())])), block, tx: format!("0x{block:064x}") }
}

pub fn status_changed(registry: &str, by: &str, active: bool, block: u64) -> Rec {
    Rec { address: registry.to_ascii_lowercase(), topics: vec![hex_of(&sol::REGISTRY_EVENTS[1].topic0()), topic(by)], data: format!("0x{}", word(u64::from(active))), block, tx: format!("0x{block:064x}") }
}

fn fits(at: Option<&In>, have: Option<&String>) -> bool {
    match at {
        None | Some(In::Null) => true,
        Some(In::Str(s)) => have.is_some_and(|h| h.eq_ignore_ascii_case(s)),
        Some(In::Arr(xs)) if xs.is_empty() => true,
        Some(In::Arr(xs)) => xs.iter().filter_map(In::as_str).any(|s| have.is_some_and(|h| h.eq_ignore_ascii_case(s))),
        _ => false,
    }
}

fn called(told: &Told, to: &str, data: &str) -> String {
    let is = |d: Vec<u8>| data.get(2..10) == hex_of(&d).get(2..10);
    let last = |n: usize| format!("0x{}", &data[data.len() - n..]);
    if is(eravon_terms::derive::keccak(b"balanceOf(address)").to_vec()) {
        return word(told.balances.get(&last(40)).copied().unwrap_or(0));
    }
    if is(call::view(sol::STAGE).expect("stage")) {
        return told.stages.get(to).cloned().unwrap_or_default();
    }
    if is(call::view(sol::STATUS).expect("status")) {
        return told.statuses.get(to).cloned().unwrap_or_else(|| status_of(&[]));
    }
    if is(call::seat_of(&[0; 32], 0).expect("seatOf")) {
        return told.seats.get(to).cloned().unwrap_or_default();
    }
    if to.eq_ignore_ascii_case(k7::SUCCESSION_BOOK) && data.len() == 74 {
        return topic(&last(40))[2..].to_string();
    }
    String::new()
}

fn one(q: &In, told: &Told) -> String {
    let id = q.get("id").map(|i| String::from_utf8_lossy(&eravon_literals::json::write_in(i)).into_owned()).unwrap_or_else(|| "1".into());
    let params = q.get("params").and_then(In::as_arr).unwrap_or_default();
    let first = params.first().and_then(In::as_str).unwrap_or_default().to_ascii_lowercase();
    let member = |k: &str| params.first().and_then(|p| p.get(k)).and_then(In::as_str).unwrap_or_default().to_ascii_lowercase();
    let quantity = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok();
    let result = match q.get("method").and_then(In::as_str).unwrap_or_default() {
        "eth_chainId" => format!("\"0x{CHAIN:x}\""),
        "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
        "eth_getBlockByNumber" => {
            let n = quantity(&first).unwrap_or(HEAD);
            format!(r#"{{"baseFeePerGas":"0x1","hash":"0x{n:064x}","number":"0x{n:x}","parentHash":"0x{:064x}","timestamp":"0x{:x}"}}"#, n.saturating_sub(1), told.now)
        }
        "eth_getBlockByHash" => {
            let n = quantity(&first).unwrap_or(HEAD);
            format!(r#"{{"baseFeePerGas":"0x1","hash":"{first}","number":"0x{n:x}","parentHash":"0x{:064x}","timestamp":"0x{:x}"}}"#, n.saturating_sub(1), told.now)
        }
        "eth_getCode" => format!("\"{}\"", told.codes.get(&first).map_or("0x", String::as_str)),
        "eth_call" => {
            let data = Some(member("data")).filter(|d| !d.is_empty()).unwrap_or_else(|| member("input"));
            format!("\"0x{}\"", called(told, &member("to"), &data))
        }
        "eth_getLogs" => {
            let topics = params.first().and_then(|p| p.get("topics")).and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
            let bound = |k: &str, none: u64| quantity(&member(k)).unwrap_or(none);
            let (lo, hi) = (bound("fromBlock", 0), bound("toBlock", HEAD));
            let rows: Vec<String> = told
                .recs
                .iter()
                .filter(|r| r.block >= lo && r.block <= hi && fits(params.first().and_then(|p| p.get("address")), Some(&r.address)))
                .filter(|r| topics.iter().enumerate().all(|(i, t)| fits(Some(t), r.topics.get(i))))
                .map(|r| {
                    let topics: Vec<String> = r.topics.iter().map(|t| format!("\"{t}\"")).collect();
                    format!(r#"{{"address":"{}","blockHash":"0x{:064x}","blockNumber":"0x{:x}","data":"{}","logIndex":"0x0","removed":false,"topics":[{}],"transactionHash":"{}","transactionIndex":"0x0"}}"#, r.address, r.block, r.block, r.data, topics.join(","), r.tx)
                })
                .collect();
            format!("[{}]", rows.join(","))
        }
        "eth_getTransactionByHash" => told.txs.get(&first).cloned().unwrap_or_else(|| "null".into()),
        "eth_getTransactionReceipt" if told.txs.contains_key(&first) => format!(r#"{{"logs":[],"status":"0x1","transactionHash":"{first}"}}"#),
        _ => "null".to_string(),
    };
    format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#)
}

fn body_of(s: &mut std::net::TcpStream) -> Option<String> {
    let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
    loop {
        let n = s.read(&mut buf).ok().filter(|n| *n > 0)?;
        raw.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&raw).to_string();
        let Some(i) = text.find("\r\n\r\n") else { continue };
        let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
        if raw.len() >= i + 4 + len {
            return Some(text[i + 4..].to_string());
        }
    }
}

impl Node {
    pub fn start() -> Node {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let node = Node { url: format!("http://{}", l.local_addr().expect("addr")), told: Arc::new(Mutex::new(Told { now: NOW, ..Told::default() })) };
        node.on(|t| {
            for logic in [k7::STANDARD_TABLE.logic, k7::FIRST_MAINNET.logic, k7::PANEL, k7::SUCCESSION_BOOK] {
                t.codes.insert(logic.to_ascii_lowercase(), "0x6001".into());
            }
        });
        let told = node.told.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let told = told.clone();
                std::thread::spawn(move || {
                    let mut s = s;
                    let Some(body) = body_of(&mut s) else { return };
                    let q = eravon_literals::json::read(body.as_bytes()).expect("a JSON question");
                    let out = {
                        let t = told.lock().unwrap_or_else(|e| e.into_inner());
                        if t.down {
                            return;
                        }
                        match q.as_arr() {
                            Some(qs) => format!("[{}]", qs.iter().map(|q| one(q, &t)).collect::<Vec<_>>().join(",")),
                            None => one(&q, &t),
                        }
                    };
                    let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
                });
            }
        });
        node
    }

    pub fn on<R>(&self, f: impl FnOnce(&mut Told) -> R) -> R {
        f(&mut self.told.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn case_on(&self, logic: &str, case: &[u8; 32]) -> String {
        let instance = at(logic, case);
        self.on(|t| t.codes.insert(instance.clone(), runtime(logic)));
        instance
    }

    pub fn wire(&self) -> (eravon_chain::transport::Auto, eravon_chain::endpoints::Table) {
        (eravon_chain::transport::Auto::web_roots().expect("a transport"), eravon_chain::endpoints::Table::new(CHAIN, vec![self.url.clone()]).expect("a table"))
    }
}
