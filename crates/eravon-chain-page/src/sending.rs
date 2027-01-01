use std::time::Duration;

use eravon::json::Value;
use eravon_literals::json::In;
use zikaron_webread::nonce::{Gap, Own};
use zikaron_webread::send::Confirm;
use zikaron_webread::trouble::{Trouble, Why};
use zikaron_webread::{Question, Told};

use crate::book::{Look, FIRST};
use crate::endpoints::Table;
use crate::fault::{Fault, R};
use crate::read;
use crate::seam::{self, NodeAt};
use crate::transport::Transport;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub tx_hash: String,
    pub block: u64,
    pub status: u64,
    pub gas_used: u64,
    pub contract: String,
    pub index: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Sent {
    pub tx_hash: String,
    pub endpoint: NodeAt,
}

#[derive(Clone, Debug)]
pub enum Unsent {
    Refused(Vec<(NodeAt, Fault)>),
    Failed(Fault),
}

const TICK: Duration = Duration::from_millis(2_000);

fn account(who: &str) -> R<[u8; 20]> {
    seam::need_address(who)?;
    eravon::hexfmt::decode(who).and_then(|b| b.try_into().ok()).ok_or_else(|| Fault::Usage(format!("账户要是 0x 加四十位十六进制:{who}")))
}

fn hash(tx: &str) -> R<[u8; 32]> {
    eravon::hexfmt::decode(tx).and_then(|b| b.try_into().ok()).ok_or_else(|| Fault::Usage(format!("交易哈希要是 32 字节的十六进制:{tx}")))
}

fn own_of(chain: u64, who: &[u8; 20], ours: &[(u64, String)]) -> Vec<Own> {
    let one = |(nonce, tx): &(u64, String)| Some(Own { chain: Some(chain), from: Some(*who), nonce: *nonce, tx: eravon::hexfmt::decode(tx)?.try_into().ok()? });
    let mut own: Vec<Own> = Vec::new();
    for o in ours.iter().filter_map(one) {
        if !own.contains(&o) {
            own.push(o);
        }
    }
    own
}

pub fn next_nonce<T: Transport>(_t: &T, table: &Table, who: &str, ours: &[(u64, String)]) -> R<u64> {
    let from = account(who)?;
    match &read::ask(table, Question::Nonce { from, own: own_of(table.on, &from, ours) }, FIRST)?.told {
        Ok(Told::Nonce { next, .. }) => Ok(*next),
        Ok(_) => Err(Fault::Unread("nonce".into())),
        Err(t) => Err(read::fault_of(table, t)),
    }
}

pub fn nonce_gap<T: Transport>(_t: &T, table: &Table, who: &str, ours: &[(u64, String)], nonce: u64) -> R<Option<Gap>> {
    let from = account(who)?;
    match &read::ask(table, Question::Gap { from, own: own_of(table.on, &from, ours), nonce }, FIRST)?.told {
        Ok(Told::Gap(g)) => Ok(*g),
        Ok(_) => Err(Fault::Unread("nonce gap".into())),
        Err(t) => Err(read::fault_of(table, t)),
    }
}

pub fn over_rate(f: &Fault) -> bool {
    use zikaron_webread::said::Refusal;
    match crate::fault::refusal(f) {
        Some(Refusal::RateLimited) => true,
        Some(Refusal::Coded(said) | Refusal::Other(said)) => said.to_lowercase().contains("too many request"),
        _ => false,
    }
}

pub fn names_what_is_wrong(f: &Fault) -> bool {
    use zikaron_webread::said::Refusal;
    matches!(crate::fault::refusal(f), Some(Refusal::Funds | Refusal::Underpriced | Refusal::GasTooLow | Refusal::Reverted))
}

fn told_by(table: &Table, (i, t): &(usize, Trouble)) -> (NodeAt, Fault) {
    let n = NodeAt::new(table.list.get(*i).map(String::as_str).unwrap_or_default());
    let f = match &t.why {
        Why::Node { trouble, .. } => crate::fault::of_trouble(&n, trouble.clone()),
        _ => read::fault_of(table, t),
    };
    (n, f)
}

pub fn send_everywhere_said<T: Transport>(_t: &T, table: &Table, raw: &[u8], tx_hash: &str) -> Result<Sent, Unsent> {
    let mut left = table.clone();
    let mut echoed = false;
    loop {
        let o = read::ask(&left, Question::Send { raw: raw.to_vec(), every: true }, FIRST).map_err(Unsent::Failed)?;
        let sent = match &o.told {
            Ok(Told::Sent(s)) => s,
            Ok(_) => return Err(Unsent::Failed(Fault::Unread("send".into()))),
            Err(t) => return Err(Unsent::Failed(read::fault_of(&left, t))),
        };
        let u = match sent {
            Ok(s) => return Ok(Sent { tx_hash: tx_hash.to_string(), endpoint: NodeAt::new(s.took.first().and_then(|i| left.list.get(*i)).map(String::as_str).unwrap_or_default()) }),
            Err(u) => u,
        };
        let another = u.refused.iter().filter(|(_, t)| matches!(&t.why, Why::Node { trouble: zikaron_webread::rpc::Trouble::Transport(zikaron_webread::rpc::Broke::EchoNotOurs), .. })).map(|(i, _)| *i).max();
        if let Some(i) = another {
            echoed = true;
            left.list.drain(..=i.min(left.list.len().saturating_sub(1)));
            if !left.list.is_empty() {
                continue;
            }
        }
        if echoed {
            return Err(Unsent::Failed(Fault::Echo(format!("echo 节点答回的交易号不是这一笔的 {tx_hash}"))));
        }
        let each: Vec<(NodeAt, Fault)> = u.refused.iter().map(|x| told_by(table, x)).collect();
        return Err(if u.outright { Unsent::Refused(each) } else { Unsent::Failed(read::none_answered(each, read::places_here(table))) });
    }
}

fn read_receipt(v: &In, tx_hash: &str) -> R<Option<Receipt>> {
    if matches!(v, In::Null) {
        return Ok(None);
    }
    let q = |k: &str| v.get(k).and_then(In::as_str).and_then(|x| seam::read_quantity(x).ok());
    let need = |k: &str| q(k).ok_or_else(|| Fault::Endpoint(format!("收据上没有 {k}")));
    Ok(Some(Receipt { tx_hash: tx_hash.to_string(), block: need("blockNumber")?, status: need("status")?, gas_used: need("gasUsed")?, contract: v.get("contractAddress").and_then(In::as_str).unwrap_or_default().to_string(), index: q("transactionIndex") }))
}

fn settled_by(table: &Table, status: u64, tx_hash: &str, places: usize) -> R<()> {
    if status != 0 || read::enough_to_act(table, places) {
        return Ok(());
    }
    Err(Fault::Unconfirmed(format!("只有一处说 {tx_hash} 回滚了,没有两处同答")))
}

pub fn receipt_whole<T: Transport>(t: &T, table: &Table, tx_hash: &str) -> R<Option<In>> {
    let r = read::read_agreed(t, table, seam::M_GET_RECEIPT, vec![eravon_literals::json::Out::S(tx_hash.to_string())])?;
    let Some(got) = read_receipt(&r.value, tx_hash)? else { return Ok(None) };
    settled_by(table, got.status, tx_hash, r.endpoints)?;
    Ok(Some(r.value))
}

pub fn receipt<T: Transport>(t: &T, table: &Table, tx_hash: &str) -> R<Option<Receipt>> {
    receipt_whole(t, table, tx_hash)?.map_or(Ok(None), |v| read_receipt(&v, tx_hash))
}

pub fn await_receipt_within<T: Transport>(t: &T, table: &Table, tx_hash: &str, budget: Duration) -> R<Option<Receipt>> {
    use zikaron_webread::send::Said;
    let o = read::ask(table, Question::Receipt { tx: hash(tx_hash)?, wait: budget, beats: vec![TICK] }, FIRST)?;
    let (read, each) = match &o.told {
        Ok(Told::Receipt { read, each }) => (read, each),
        Ok(_) => return Err(Fault::Unread("receipt".into())),
        Err(t) => return Err(read::fault_of(table, t)),
    };
    match read {
        Confirm::Included { status, block_number } => {
            let alike = |s: &Said| matches!(s, Said::Has((a, b)) if a == status && b == block_number);
            let rows: Vec<&str> = each.iter().filter(|(_, s)| alike(s)).filter_map(|(i, _)| table.list.get(*i)).map(String::as_str).collect();
            settled_by(table, *status, tx_hash, crate::endpoints::distinct_places(rows.iter().copied()))?;
            let whole = read::read_agreed(t, table, seam::M_GET_RECEIPT, vec![eravon_literals::json::Out::S(tx_hash.to_string())]);
            let (gas_used, contract, index) = match whole.and_then(|r| read_receipt(&r.value, tx_hash)) {
                Ok(Some(r)) => (r.gas_used, r.contract, r.index),
                Err(f @ Fault::Unread(_)) if matches!(&f, Fault::Unread(d) if d == crate::book::WAITS) => return Err(f),
                _ => (0, String::new(), None),
            };
            Ok(Some(Receipt { tx_hash: tx_hash.to_string(), block: *block_number, status: *status, gas_used, contract, index }))
        }
        Confirm::NotYet => Ok(None),
        Confirm::Unreachable(why) => Err(Fault::Transport(format!("等 {tx_hash} 的收据时没有一处回答:{why}"))),
        Confirm::Split { has, not_yet } => Err(Fault::Disagree(format!("{tx_hash} 的收据:{} 给了,{} 说还没有", has.join("、"), not_yet.join("、")))),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoidSaid {
    Nonce(u64),
    Past(u64, Option<bool>),
    Unread(Fault),
}

pub fn row_on_host(table: &Table, host: &str) -> Option<String> {
    table.list.iter().find(|row| seam::parse_url(row).is_ok_and(|u| u.host.eq_ignore_ascii_case(host.trim()))).cloned()
}

pub fn void_read<T: Transport>(_t: &T, table: &Table, from: &str, tx_hash: &str, mine: u64) -> R<Vec<(NodeAt, Option<VoidSaid>)>> {
    use zikaron_webread::Said;
    account(from)?;
    let asks = |method: &str, params: Vec<Value>| read::ask(table, Question::Ask { method: method.to_string(), params: Value::Arr(params), how: read::HOW }, Look { nth: 0, after_ms: 0, anew: false });
    let counts = asks(seam::M_GET_TX_COUNT, vec![Value::Str(from.to_ascii_lowercase()), Value::Str(seam::TAG_LATEST.into())]);
    let held = asks(seam::M_GET_TX, vec![Value::Str(tx_hash.to_string())]);
    let (counts, held) = (counts?, held?);
    let node = |i: usize| NodeAt::new(table.list.get(i).map(String::as_str).unwrap_or_default());
    let holds = |i: usize| held.asked.iter().filter(|a| a.method == seam::M_GET_TX).flat_map(|a| &a.nodes).find(|(n, _)| *n == i).and_then(|(_, s)| match s {
        Said::Answer(w) => Some(w.is_null()),
        _ => None,
    });
    let mut out: Vec<(NodeAt, Option<VoidSaid>)> = Vec::new();
    for i in 0..table.list.len() {
        let one = counts.asked.iter().filter(|a| a.method == seam::M_GET_TX_COUNT).flat_map(|a| &a.nodes).find(|(n, _)| *n == i).map(|(_, s)| s);
        let said = match one {
            Some(Said::Answer(w)) => Some(match zikaron_webread::tx::hex_qty(w) {
                Some(at) if at > mine => VoidSaid::Past(at, holds(i)),
                Some(at) => VoidSaid::Nonce(at),
                None => VoidSaid::Unread(Fault::Endpoint(format!("{} 答的 nonce 不是一串文本", node(i)))),
            }),
            Some(Said::None(_)) => Some(VoidSaid::Unread(Fault::Transport(format!("{} 没答", node(i))))),
            _ => None,
        };
        out.push((node(i), said));
    }
    Ok(out)
}

pub fn unheld<T: Transport>(t: &T, table: &Table, txs: &[String]) -> R<bool> {
    for tx in txs {
        let (v, r) = read::transaction(t, table, tx)?;
        if !matches!(v, In::Null) {
            return Ok(false);
        }
        r.to_act_on(table, &format!("交易 {tx} 查不到"))?;
    }
    Ok(true)
}
