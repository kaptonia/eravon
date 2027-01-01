#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use eravon_literals::json::In;
use eravon_standard::call::{Action, Call};

use super::world::Say;

pub const HEAD: u64 = 26_500_000;
pub const ORACLE: &str = "0x420000000000000000000000000000000000000f";
const SPENT: &str = "{\"code\":-32000,\"message\":\"nonce too low\"}";
const KNOWN: &str = "{\"code\":-32000,\"message\":\"already known\"}";
const LIMITED: &str = "{\"code\":-32005,\"message\":\"too many requests\"}";
const POOR: &str = "{\"code\":-32000,\"message\":\"insufficient funds for gas * price + value: have 1 want 2\"}";
const CHEAP: &str = "{\"code\":-32000,\"message\":\"replacement transaction underpriced\"}";

#[derive(Clone, Debug)]
pub struct State {
    pub chain: u64,
    pub claims: BTreeMap<usize, u64>,
    pub nodes: usize,
    pub head: u64,
    pub base_fee: u64,
    pub tip: u64,
    pub gas: u64,
    pub balance: u128,
    pub latest: u64,
    pub pending: u64,
    pub oracle: Option<u128>,
    pub refuses: BTreeMap<usize, String>,
    pub echoes: BTreeMap<usize, String>,
    pub sent: Vec<(usize, String)>,
    pub holds: BTreeMap<usize, BTreeSet<String>>,
    pub receipts: BTreeMap<String, BTreeMap<usize, u64>>,
    pub mines: BTreeMap<usize, u64>,
    pub down: BTreeSet<usize>,
}

impl State {
    pub fn on(chain: u64) -> State {
        State { chain, claims: BTreeMap::new(), nodes: 3, head: HEAD, base_fee: 7_000_000, tip: 1_000_000, gas: 90_000, balance: 10_000_000_000_000_000_000, latest: 4, pending: 4, oracle: None, refuses: BTreeMap::new(), echoes: BTreeMap::new(), sent: Vec::new(), holds: BTreeMap::new(), receipts: BTreeMap::new(), mines: (0..3).map(|n| (n, 1)).collect(), down: BTreeSet::new() }
    }
}

pub struct Net(pub Mutex<State>);

fn hex(b: &[u8]) -> String {
    format!("0x{}", b.iter().map(|b| format!("{b:02x}")).collect::<String>())
}

fn bytes(h: &str) -> Vec<u8> {
    let h = h.trim_start_matches("0x");
    (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex")).collect()
}

fn low(v: Option<&In>) -> String {
    v.and_then(In::as_str).unwrap_or_default().to_ascii_lowercase()
}

impl Net {
    pub fn now(&self) -> State {
        self.0.lock().unwrap().clone()
    }

    pub fn is(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.0.lock().unwrap());
    }

    pub fn says(&self, node: usize, method: &str, params: &[In]) -> Say {
        let mut s = self.0.lock().unwrap();
        if s.down.contains(&node) {
            return Say::Http(503);
        }
        let q = |x: String| Say::Ok(format!("\"{x}\""));
        let n = |x: u64| q(format!("0x{x:x}"));
        match method {
            "eth_chainId" => n(s.claims.get(&node).copied().unwrap_or(s.chain)),
            "eth_blockNumber" => n(s.head),
            "eth_getBlockByNumber" => {
                let at = u64::from_str_radix(low(params.first()).trim_start_matches("0x"), 16).unwrap_or(s.head);
                Say::Ok(format!("{{\"baseFeePerGas\":\"0x{:x}\",\"hash\":\"0x{at:064x}\",\"number\":\"0x{at:x}\",\"timestamp\":\"0x{:x}\"}}", s.base_fee, 1_800_000_000 + at))
            }
            "eth_feeHistory" => Say::Ok(format!("{{\"oldestBlock\":\"0x1\",\"gasUsedRatio\":[0.1,0.2,0.3],\"reward\":[[\"0x{:x}\"],[\"0x0\"],[\"0x{:x}\"]]}}", s.tip, s.tip)),
            "eth_estimateGas" => n(s.gas),
            "eth_getBalance" => q(format!("0x{:x}", s.balance)),
            "eth_getTransactionCount" => n(if low(params.get(1)) == "pending" { s.pending } else { s.latest }),
            "eth_getCode" => q(if low(params.first()) == ORACLE && s.oracle.is_some() { "0x6001".into() } else { "0x".into() }),
            "eth_call" => match (low(params.first().and_then(|c| c.get("to"))) == ORACLE, s.oracle) {
                (true, Some(fee)) => q(format!("0x{fee:064x}")),
                _ => {
                    let data = low(params.first().and_then(|c| c.get("data")));
                    q(format!("0x{}", data.get(10..74).map_or("0".repeat(64), str::to_string)))
                }
            },
            "eth_sendRawTransaction" => {
                let raw = low(params.first());
                let tx = hex(&eravon_terms::derive::keccak(&bytes(&raw)));
                s.sent.push((node, raw));
                let no = s.refuses.get(&node).cloned();
                if let Some(e) = no.clone().filter(|e| e != KNOWN) {
                    return Say::Err(e);
                }
                s.holds.entry(node).or_default().insert(tx.clone());
                if let Some(status) = s.mines.get(&node).copied() {
                    s.receipts.entry(tx.clone()).or_default().insert(node, status);
                }
                no.map_or_else(|| q(s.echoes.get(&node).cloned().unwrap_or(tx)), Say::Err)
            }
            "eth_getTransactionReceipt" => {
                let tx = low(params.first());
                let at = s.head - 40;
                match s.receipts.get(&tx).and_then(|m| m.get(&node)) {
                    Some(status) => Say::Ok(format!("{{\"blockHash\":\"0x{at:064x}\",\"blockNumber\":\"0x{at:x}\",\"contractAddress\":null,\"effectiveGasPrice\":\"0x1\",\"gasUsed\":\"0x5208\",\"logs\":[],\"status\":\"0x{status:x}\",\"transactionHash\":\"{tx}\",\"transactionIndex\":\"0x0\"}}")),
                    None => Say::Ok("null".into()),
                }
            }
            "eth_getTransactionByHash" => {
                let tx = low(params.first());
                match s.holds.get(&node).is_some_and(|h| h.contains(&tx)) {
                    true => Say::Ok(format!("{{\"blockNumber\":null,\"from\":null,\"hash\":\"{tx}\",\"input\":\"0x\",\"to\":null,\"value\":\"0x0\"}}")),
                    false => Say::Ok("null".into()),
                }
            }
            _ => Say::Err("{\"code\":-32601,\"message\":\"the method does not exist/is not available\"}".into()),
        }
    }

    fn mined(&self, tx: &str, status: u64) {
        self.is(|s| {
            for n in 0..s.nodes {
                s.receipts.entry(tx.to_string()).or_default().insert(n, status);
            }
            s.latest += 1;
            s.pending = s.pending.max(s.latest);
        });
    }

    fn last(&self) -> String {
        self.0.lock().unwrap().sent.last().map(|(_, raw)| hex(&eravon_terms::derive::keccak(&bytes(raw)))).expect("one was sent")
    }

    fn forgets(&self) {
        self.is(|s| s.holds.clear());
    }
}

pub struct Who {
    pub key: [u8; 32],
    pub at: String,
}

fn who(n: u8) -> Who {
    let key = [n; 32];
    Who { key, at: eravon_order_form::order::address_of(&key).expect("a key") }
}

pub enum Step {
    Sure(Call),
    Later(Call, u64),
}

pub trait Hands {
    fn on(&mut self, net: &Arc<Net>);
    fn send(&mut self, who: &Who, call: &Call, wait: Option<u64>) -> String;
    fn plan(&mut self, who: &Who, legs: &[Step]) -> String;
}

fn seat(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(20))
}

fn step(n: u8) -> Call {
    Action::Advance { case_id: [n; 32], seat: 0 }.call(&seat(n)).expect("a call")
}

fn sweep(n: u8) -> Call {
    Action::Sweep { who: seat(0xa0), token: seat(0xc0) }.call(&seat(n)).expect("a call")
}

fn transfer(n: u8, amount: u64) -> Call {
    let mut w = [0u8; 32];
    w[24..].copy_from_slice(&amount.to_be_bytes());
    eravon_standard::call::erc20_transfer(&seat(0xc0), &seat(n), &w).expect("a call")
}

pub struct Play<'a> {
    net: Arc<Net>,
    hands: &'a mut dyn Hands,
    who: Who,
    told: Vec<String>,
}

impl Play<'_> {
    fn said(&mut self, what: &str, said: String) {
        let sent: Vec<String> = self.net.0.lock().unwrap().sent.drain(..).map(|(n, raw)| format!("n{n} {raw}")).collect();
        self.told.push(format!("{what}: {said} [{}]", sent.join(" ")));
    }

    fn send(&mut self, what: &str, call: &Call, wait: Option<u64>) -> String {
        let said = self.hands.send(&self.who, call, wait);
        let last = self.net.0.lock().unwrap().sent.last().cloned();
        self.said(what, said);
        last.map(|(_, raw)| hex(&eravon_terms::derive::keccak(&bytes(&raw)))).unwrap_or_default()
    }

    fn plan(&mut self, what: &str, legs: &[Step]) {
        let said = self.hands.plan(&self.who, legs);
        self.said(what, said);
    }
}

type Case = (&'static str, u64, fn(&mut Play<'_>));

pub const ALL: [Case; 22] = [
    ("one_goes_out_and_is_mined", 1, |p| {
        p.send("step", &step(1), None);
    }),
    ("the_fee_for_data_is_counted_where_there_is_one", 10, |p| {
        p.net.is(|s| s.oracle = Some(3_000_000_000_000));
        p.plan("two", &[Step::Sure(transfer(2, 5)), Step::Later(sweep(2), 300_000)]);
        p.send("step", &step(2), None);
    }),
    ("base_has_its_own", 8_453, |p| {
        p.net.is(|s| (s.oracle, s.base_fee, s.tip) = (Some(41_234_567_890), 5_000_000, 0));
        p.plan("one", &[Step::Sure(step(3))]);
        p.send("step", &step(3), None);
    }),
    ("two_steps_are_worked_out_before_the_first", 1, |p| {
        p.plan("two", &[Step::Sure(transfer(4, 7_000_000)), Step::Later(sweep(4), 250_000)]);
        p.plan("sure", &[Step::Sure(transfer(4, 7_000_000)), Step::Sure(sweep(4))]);
    }),
    ("too_little_for_the_fee_sends_nothing", 1, |p| {
        p.net.is(|s| s.balance = 1_000_000_000);
        p.plan("one", &[Step::Sure(step(5))]);
        p.send("step", &step(5), None);
    }),
    ("the_fee_is_read_at_a_high_price", 1, |p| {
        p.net.is(|s| (s.base_fee, s.tip, s.gas) = (90_000_000_000, 30_000_000_000, 12_000_000));
        p.send("step", &step(6), None);
    }),
    ("one_takes_it_and_the_others_refuse", 1, |p| {
        p.net.is(|s| {
            s.refuses = [(0, POOR.to_string()), (2, LIMITED.to_string())].into();
            s.mines = [(1, 1)].into();
        });
        p.send("step", &step(7), None);
    }),
    ("every_node_refuses_outright", 1, |p| {
        p.net.is(|s| s.refuses = (0..3).map(|n| (n, POOR.to_string())).collect());
        p.send("step", &step(8), None);
    }),
    ("every_node_is_at_its_limit", 1, |p| {
        p.net.is(|s| s.refuses = (0..3).map(|n| (n, LIMITED.to_string())).collect());
        p.send("step", &step(9), None);
    }),
    ("a_number_of_another_transaction_is_no_receipt", 1, |p| {
        p.net.is(|s| s.echoes = (0..3).map(|n| (n, format!("0x{}", "5e".repeat(32)))).collect());
        p.send("step", &step(10), None);
    }),
    ("a_node_that_had_it_already_took_it", 1, |p| {
        p.net.is(|s| s.mines.clear());
        p.send("first", &step(11), Some(0));
        p.net.forgets();
        p.net.is(|s| {
            s.refuses = (0..3).map(|n| (n, KNOWN.to_string())).collect();
            s.mines = (0..3).map(|n| (n, 1)).collect();
        });
        p.send("again", &step(11), None);
    }),
    ("turned_back_by_two_is_turned_back", 1, |p| {
        p.net.is(|s| s.mines = (0..3).map(|n| (n, 0)).collect());
        p.send("step", &step(12), None);
    }),
    ("turned_back_by_one_alone_is_not_known", 1, |p| {
        p.net.is(|s| {
            s.down = [1, 2].into();
            s.mines = [(0, 0)].into();
        });
        p.send("step", &step(13), Some(1));
    }),
    ("not_mined_in_time_is_not_known", 1, |p| {
        p.net.is(|s| s.mines.clear());
        p.send("step", &step(14), Some(1));
    }),
    ("pressed_again_after_it_was_mined_sends_no_second_one", 1, |p| {
        p.net.is(|s| s.mines.clear());
        let tx = p.send("first", &step(15), Some(0));
        p.net.mined(&tx, 1);
        p.send("again", &step(15), None);
    }),
    ("pressed_again_while_a_node_holds_it_sends_no_second_one", 1, |p| {
        p.net.is(|s| s.mines.clear());
        p.send("first", &step(16), Some(0));
        p.send("again", &step(16), Some(1));
    }),
    ("pressed_again_when_none_holds_it_sends_the_same_bytes", 1, |p| {
        p.net.is(|s| s.mines.clear());
        p.send("first", &step(17), Some(0));
        p.net.forgets();
        p.net.is(|s| s.mines = (0..3).map(|n| (n, 1)).collect());
        p.send("again", &step(17), None);
    }),
    ("pressed_again_at_a_higher_price_takes_the_same_place", 1, |p| {
        p.net.is(|s| s.mines.clear());
        p.send("first", &step(18), Some(0));
        p.net.forgets();
        p.net.is(|s| (s.base_fee, s.mines) = (7_100_000, (0..3).map(|n| (n, 1)).collect()));
        p.send("again", &step(18), None);
    }),
    ("a_place_taken_by_another_ends_the_one_signed_for_it", 1, |p| {
        p.net.is(|s| s.mines.clear());
        p.send("first", &step(19), Some(0));
        p.net.forgets();
        p.net.is(|s| (s.latest, s.pending) = (5, 5));
        p.send("again", &step(19), None);
        p.net.is(|s| s.mines = (0..3).map(|n| (n, 1)).collect());
        p.send("anew", &step(19), None);
    }),
    ("two_in_a_row_take_two_places", 1, |p| {
        p.net.is(|s| s.mines.clear());
        p.send("first", &step(20), Some(0));
        p.send("second", &step(21), Some(0));
    }),
    ("the_place_is_spent_as_it_goes_out", 1, |p| {
        p.net.is(|s| s.refuses = (0..3).map(|n| (n, SPENT.to_string())).collect());
        p.send("step", &step(22), None);
        p.net.is(|s| s.refuses.clear());
        p.send("again", &step(22), None);
    }),
    ("a_replacement_too_cheap_is_waited_for", 1, |p| {
        p.net.is(|s| s.mines.clear());
        p.send("first", &step(23), Some(0));
        p.net.forgets();
        p.net.is(|s| (s.base_fee, s.refuses) = (9_000_000, (0..3).map(|n| (n, CHEAP.to_string())).collect()));
        p.send("again", &step(23), None);
    }),
];

pub fn played(case: &Case, n: usize, hands: &mut dyn Hands) -> String {
    let net = Arc::new(Net(Mutex::new(State::on(case.1))));
    hands.on(&net);
    let mut p = Play { net, hands, who: who(0x40 + u8::try_from(n).expect("few")), told: Vec::new() };
    (case.2)(&mut p);
    p.told.join(" ;; ")
}

pub fn off(frozen: &str, hands: &mut dyn Hands) -> Vec<String> {
    let want = super::scenes::expected(frozen);
    assert_eq!(want.len(), ALL.len());
    ALL.iter().enumerate().filter_map(|(n, c)| {
        let got = played(c, n, hands);
        (got != want[c.0]).then(|| format!("{}\n  said   {got}\n  frozen {}", c.0, want[c.0]))
    }).collect()
}

pub fn frozen(hands: &mut dyn Hands) -> String {
    super::scenes::frozen(&ALL.iter().enumerate().map(|(n, c)| (c.0.to_string(), played(c, n, hands))).collect())
}
