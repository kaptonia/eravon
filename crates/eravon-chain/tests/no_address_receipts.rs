use std::sync::Arc;

use eravon::json::Value;
use eravon_chain::action;
use eravon_chain::rpc::{Endpoint, Trouble};
use eravon_chain::scan::{logs_agreed, AgreedLogs, Asked, LogFilter, Refusal, Topic};
use eravon_chain::wire::{self, W};

const CHAIN: u64 = 1;
const INDEX_URL: &str = "https://logs.vouch.test/index";
const BLOCKS: [u64; 2] = [7, 300];

fn log(b: u64) -> String {
    format!(r#"{{"address":"0x{}","blockHash":"0x{b:064x}","blockNumber":"0x{b:x}","data":"0x","logIndex":"0x0","topics":[],"transactionHash":"0x{b:064x}","transactionIndex":"0x0"}}"#, "11".repeat(20))
}

#[derive(Clone)]
struct Node {
    place: String,
    prunes: bool,
}

impl Endpoint for Node {
    fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
        let first = params.as_arr().and_then(|p| p.first()).cloned().unwrap_or(Value::Null);
        let n = |v: Option<&Value>| v.and_then(Value::as_str).and_then(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        let text = match method {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => "\"0x3e8\"".to_string(),
            "eth_getLogs" => {
                let span = n(first.member("fromBlock"))..=n(first.member("toBlock"));
                format!("[{}]", BLOCKS.iter().filter(|b| span.contains(b)).map(|b| log(*b)).collect::<Vec<_>>().join(","))
            }
            "eth_getTransactionReceipt" => match n(Some(&first)) {
                b if BLOCKS.contains(&b) && !self.prunes => format!(r#"{{"blockHash":"0x{b:064x}","blockNumber":"0x{b:x}","logs":[{}],"status":"0x1","transactionHash":"0x{b:064x}"}}"#, log(b)),
                _ => "null".to_string(),
            },
            "eth_getBlockByNumber" => {
                let b = n(Some(&first));
                let txs = if BLOCKS.contains(&b) { format!("\"0x{b:064x}\"") } else { String::new() };
                format!(r#"{{"hash":"0x{b:064x}","number":"0x{b:x}","transactions":[{txs}]}}"#)
            }
            _ => "null".to_string(),
        };
        Ok(wire::parse(text.as_bytes()).expect("json"))
    }
    fn name(&self) -> String {
        self.place.clone()
    }
    fn place(&self) -> String {
        self.place.clone()
    }
}

fn read(nodes: [(&str, bool); 2]) -> AgreedLogs {
    let index = Node { place: INDEX_URL.into(), prunes: false };
    action::read_logs_at(action::LogIndexes { nodes: vec![(CHAIN, INDEX_URL.to_string())], seeded: Vec::new(), open: Arc::new(move |_| Some(Box::new(index.clone()) as Box<dyn Endpoint + Send>)) });
    let eps = nodes.into_iter().map(|(place, prunes)| Box::new(Node { place: place.into(), prunes }) as Box<dyn Endpoint + Send>).collect();
    logs_agreed(eps, CHAIN, &LogFilter { addresses: Vec::new(), topics: vec![Topic::One([0x33; 32])] }, 0, 1_000)
}

#[test]
fn a_question_with_no_address_is_read_by_the_node_that_keeps_the_receipt_and_none_keeping_it_names_the_nodes() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    {
        let _action = action::open(None);
        let got = read([("no-address-prunes", true), ("no-address-keeps", false)]);
        assert_eq!((got.answered, got.logs.len()), (1, 2), "victim: a buyer who cannot choose a judge whose agreement is over six hours old: {got:?}");
    }
    let _action = action::open(None);
    let got = read([("no-address-prunes-a", true), ("no-address-prunes-b", true)]);
    assert!(got.answered == 0 && got.refused.len() == 2 && got.refused.iter().all(|(_, r)| matches!(r, Refusal::Unanswered { asked: Asked::NoReceipt(_), .. })), "it is the nodes that are named, not the index: {got:?}");
    assert!(action::index_misses(CHAIN).is_empty());
}
