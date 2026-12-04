use std::sync::{Arc, Mutex};

use eravon_chain::endpoints::Table;
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};
use eravon_galeed::book::{Accession, Declaration, Logs};
use eravon_literals::constants as k7;
use eravon_literals::json::In;
use eravon_standard::order::hex_of;

const CHAIN: u64 = 31337;
const HEAD: u64 = 5_000;
const REG: &str = "0x00000000000000000000000000000000000000e9";

#[derive(Clone)]
struct Rec {
    address: String,
    topics: Vec<String>,
    data: String,
    block: u64,
}

#[derive(Clone, Default)]
struct Chain {
    recs: Arc<Vec<Rec>>,
    asked: Arc<Mutex<Vec<In>>>,
}

fn word_of(a: &str) -> String {
    format!("0x{}{}", "0".repeat(24), a.trim_start_matches("0x").to_ascii_lowercase())
}

fn key(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(20))
}

fn text(v: &In) -> String {
    match v {
        In::Str(s) => format!("\"{s}\""),
        In::Int(n) => n.to_string(),
        _ => "1".into(),
    }
}

fn row(r: &Rec, i: usize) -> String {
    let topics: Vec<String> = r.topics.iter().map(|t| format!("\"{t}\"")).collect();
    format!(
        r#"{{"address":"{}","topics":[{}],"data":"{}","blockNumber":"0x{:x}","logIndex":"0x0","transactionHash":"0x{:064x}","transactionIndex":"0x0","blockHash":"0x{:064x}","removed":false}}"#,
        r.address,
        topics.join(","),
        r.data,
        r.block,
        i + 1,
        r.block + 1
    )
}

fn fits(at: Option<&In>, have: Option<&String>) -> bool {
    match at {
        None | Some(In::Null) => true,
        Some(In::Str(s)) => have.is_some_and(|h| h.eq_ignore_ascii_case(s)),
        Some(In::Arr(xs)) => xs.iter().filter_map(In::as_str).any(|s| have.is_some_and(|h| h.eq_ignore_ascii_case(s))),
        _ => false,
    }
}

impl Chain {
    fn root(&self, a: &str) -> String {
        let a0 = hex_of(&eravon_standard::sol::BOOK_ACCEDED.topic0());
        self.recs
            .iter()
            .filter(|r| r.address.eq_ignore_ascii_case(k7::SUCCESSION_BOOK) && r.topics[0] == a0 && r.topics[2].eq_ignore_ascii_case(&word_of(a)))
            .map(|r| format!("0x{}", &r.topics[3][26..]))
            .next()
            .unwrap_or_else(|| a.to_ascii_lowercase())
    }

    fn answer(&self, method: &str, params: &In) -> Option<String> {
        let first = params.as_arr().and_then(|a| a.first()).cloned().unwrap_or(In::Null);
        match method {
            "eth_chainId" => Some(format!("\"0x{CHAIN:x}\"")),
            "eth_blockNumber" => Some(format!("\"0x{HEAD:x}\"")),
            "eth_getBlockByNumber" => {
                let n = first.as_str().and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(HEAD);
                Some(format!(r#"{{"hash":"0x{:064x}","number":"0x{n:x}"}}"#, n + 1))
            }
            "eth_call" => {
                let data = first.get("data").and_then(In::as_str).unwrap_or_default().to_string();
                Some(format!("\"{}\"", word_of(&self.root(&format!("0x{}", &data[data.len() - 40..])))))
            }
            "eth_getLogs" => {
                self.asked.lock().unwrap().push(first.clone());
                let n = |k: &str| first.get(k).and_then(In::as_str).and_then(|s| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
                let (lo, hi) = (n("fromBlock"), n("toBlock"));
                let topics = first.get("topics").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
                let rows: Vec<String> = self
                    .recs
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.block >= lo && r.block <= hi && fits(first.get("address"), Some(&r.address)))
                    .filter(|(_, r)| topics.iter().enumerate().all(|(i, t)| fits(Some(t), r.topics.get(i))))
                    .map(|(i, r)| row(r, i))
                    .collect();
                Some(format!("[{}]", rows.join(",")))
            }
            _ => Some("null".into()),
        }
    }
}

impl Transport for Chain {
    fn post(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let req = eravon_literals::json::read(body).expect("the question is JSON");
        let one = |q: &In| {
            let method = q.get("method").and_then(In::as_str).unwrap_or_default().to_string();
            let params = q.get("params").cloned().unwrap_or(In::Arr(Vec::new()));
            let id = q.get("id").map(text).unwrap_or_else(|| "1".into());
            format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{}}}"#, self.answer(&method, &params).unwrap_or_else(|| "null".into()))
        };
        let body = match &req {
            In::Arr(qs) => format!("[{}]", qs.iter().map(one).collect::<Vec<_>>().join(",")),
            q => one(q),
        };
        Ok(Answer { status: 200, location: None, body: body.into_bytes() })
    }
}

fn table() -> Table {
    Table::new(CHAIN, vec!["http://127.0.9.1:1".to_string(), "http://127.0.9.2:1".to_string()]).expect("a table")
}

fn declared(from: &str, to: &str, block: u64) -> Rec {
    Rec { address: k7::SUCCESSION_BOOK.to_ascii_lowercase(), topics: vec![hex_of(&eravon_standard::sol::BOOK_DECLARED.topic0()), word_of(from), word_of(to)], data: "0x".into(), block }
}

fn acceded(holder: &str, to: &str, root: &str, block: u64) -> Rec {
    Rec { address: k7::SUCCESSION_BOOK.to_ascii_lowercase(), topics: vec![hex_of(&eravon_standard::sol::BOOK_ACCEDED.topic0()), word_of(holder), word_of(to), word_of(root)], data: "0x".into(), block }
}

fn published(publisher: &str, doc: &str, block: u64) -> Rec {
    let bytes = doc.as_bytes();
    let mut data = format!("{:064x}{:064x}", 0x20, bytes.len());
    let mut padded = bytes.to_vec();
    padded.resize(bytes.len().div_ceil(32) * 32, 0);
    data.push_str(&hex_of(&padded)[2..]);
    let w = hex_of(&eravon_galeed::hash::keccak256(bytes));
    Rec { address: REG.into(), topics: vec![hex_of(&eravon_standard::sol::REGISTRY_EVENTS[0].topic0()), word_of(publisher), w], data: format!("0x{data}"), block }
}

fn whole(c: &Chain) -> Logs {
    let (d0, a0) = (hex_of(&eravon_standard::sol::BOOK_DECLARED.topic0()), hex_of(&eravon_standard::sol::BOOK_ACCEDED.topic0()));
    let addr = |t: &String| format!("0x{}", &t[26..]);
    let mut out = Logs::default();
    for r in c.recs.iter().filter(|r| r.address.eq_ignore_ascii_case(k7::SUCCESSION_BOOK)) {
        if r.topics[0] == d0 {
            out.declarations.push(Declaration { emitter: addr(&r.topics[1]), block_number: r.block, log_index: 0, to: addr(&r.topics[2]) });
        } else if r.topics[0] == a0 {
            out.accessions.push(Accession { emitter: addr(&r.topics[2]), block_number: r.block, log_index: 0, holder: addr(&r.topics[1]), root: addr(&r.topics[3]) });
        }
    }
    out
}

fn said(book: &Logs, k: &str) -> (String, Vec<String>, Option<String>, Vec<String>) {
    let b = eravon_galeed::book::of(book);
    let at: Vec<String> = [10, 11, 12, 20, 21, 40, HEAD].iter().map(|n| eravon_scan::succession::current_at(book, k, (*n, 0))).collect();
    (eravon_galeed::book::current(book, k).to_ascii_lowercase(), eravon_galeed::book::record_keys(book, k), b.pending(k).map(|d| d.to.to_ascii_lowercase()), at)
}

fn address_of(q: &In) -> String {
    match q.get("address") {
        Some(In::Str(s)) => s.to_ascii_lowercase(),
        Some(In::Arr(a)) => a.first().and_then(In::as_str).unwrap_or_default().to_ascii_lowercase(),
        _ => String::new(),
    }
}

fn each_book_ask_names_its_subject(c: &Chain) {
    assert!(!c.asked.lock().unwrap().is_empty(), "the reads were asked");
    for q in c.asked.lock().unwrap().iter() {
        let at = address_of(q);
        if at != k7::SUCCESSION_BOOK.to_ascii_lowercase() && at != REG {
            continue;
        }
        let topics = q.get("topics").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
        let named = topics.iter().skip(1).any(|t| match t {
            In::Str(s) => !s.is_empty(),
            In::Arr(xs) => !xs.is_empty(),
            _ => false,
        });
        assert!(named, "victim: anyone on a slow link; a read of the registry or the book names its subject in a topic: {q:?}");
    }
}

#[test]
fn the_book_read_by_the_keys_asked_answers_as_the_whole_book_filtered_and_names_each_subject() {
    let (r1, k2, k3, r4, k5, r6, k7_, stranger) = (key(0xa1), key(0xa2), key(0xa3), key(0xb4), key(0xb5), key(0xc6), key(0xc7), key(0xd8));
    let c = Chain {
        recs: Arc::new(vec![
            declared(&r1, &k2, 10),
            acceded(&r1, &k2, &r1, 11),
            declared(&r4, &k5, 12),
            acceded(&r4, &k5, &r4, 13),
            declared(&r6, &k7_, 14),
            declared(&k2, &k3, 20),
            published(&stranger, "{}", 21),
        ]),
        asked: Default::default(),
    };
    let all = whole(&c);
    for keys in [vec![k2.clone()], vec![r1.clone()], vec![k3.clone()], vec![r6.clone()], vec![k5.clone(), r1.clone()], vec![stranger.clone()]] {
        c.asked.lock().unwrap().clear();
        let book = eravon_scan::succession::lines(&c, &table(), &keys).expect("the lines read");
        for k in &keys {
            assert_eq!(said(&book, k), said(&all, k), "victim: a seller or buyer whose key moved; {k}'s current key, record keys, pending declaration and current-at read as the whole book says");
        }
        let lines: Vec<String> = keys.iter().flat_map(|k| eravon_galeed::book::record_keys(&all, k)).collect();
        let foreign = book.declarations.iter().map(|d| d.emitter.clone()).chain(book.accessions.iter().map(|a| a.root.clone())).find(|e| !lines.iter().any(|l| l.eq_ignore_ascii_case(e)));
        assert_eq!(foreign, None, "{keys:?}: no record of another line is answered");
        each_book_ask_names_its_subject(&c);
    }
    c.asked.lock().unwrap().clear();
    let none = eravon_scan::succession::lines(&c, &table(), &[]).expect("nothing asked");
    assert!(none.declarations.is_empty() && none.accessions.is_empty() && c.asked.lock().unwrap().is_empty(), "an empty key list sends no question");
}

#[test]
fn the_registry_read_by_layers_asks_each_layer_by_its_publishers_and_answers_as_the_whole_book_filtered() {
    let (g1, j1, j2, g2, x) = (key(0x91), key(0x31), key(0x32), key(0x92), key(0x77));
    let roster = |g: &str, js: &[&str]| format!(r#"{{"chainId":{CHAIN},"guild":"{g}","issued":1790000000,"judges":[{}],"kind":"galeed.roster/1"}}"#, js.iter().map(|j| format!("\"{j}\"")).collect::<Vec<_>>().join(","));
    let c = Chain {
        recs: Arc::new(vec![
            published(&g1, &roster(&g1, &[&j1]), 100),
            published(&j1, "{\"judge\":1}", 101),
            published(&g2, &roster(&g2, &[&j2]), 102),
            published(&j2, "{\"judge\":2}", 103),
            published(&x, "{\"other\":1}", 104),
            declared(&j1, &key(0x41), 105),
        ]),
        asked: Default::default(),
    };
    let logs = eravon_cands::registry::logs_over(&c, &table(), &[REG.to_string()], std::slice::from_ref(&g1)).expect("the layers read");
    let mut got: Vec<String> = logs.publications.iter().map(|p| p.emitter.clone()).collect();
    got.sort();
    let mut want = vec![g1.clone(), j1.clone()];
    want.sort();
    assert_eq!(got, want, "victim: a buyer adding a guild; its roster and the judges it names are read, no other publisher's");
    assert_eq!(logs.declarations.iter().map(|d| d.emitter.clone()).collect::<Vec<_>>(), vec![j1.clone()], "the lines of the publishers read come with them");
    each_book_ask_names_its_subject(&c);
    let mut to_registry: Vec<String> = c.asked.lock().unwrap().iter().filter(|q| address_of(q) == REG).map(|q| format!("{:?}", q.get("topics"))).collect();
    to_registry.sort();
    to_registry.dedup();
    assert_eq!(to_registry.len(), 3, "one question a layer: the guild, the judge it names, and the key the judge declared: {:?}", c.asked.lock().unwrap());
}
