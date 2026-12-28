use eravon::json::Value;
use zikaron_anchor::judge as family;
use zikaron_anchor::rpc::Trouble;
use zikaron_anchor::wire::{self, W};

pub use zikaron_anchor::judge::*;

pub const BLOCK_FACTS: [&str; 3] = ["baseFeePerGas", "number", "timestamp"];
pub const TX_FACTS: [&str; 5] = ["blockNumber", "from", "input", "to", "value"];
pub const RECEIPT_FACTS: [&str; 6] = ["blockNumber", "contractAddress", "effectiveGasPrice", "gasUsed", "logs", "status"];
pub const RECEIPT_LOG_FACTS: [&str; 7] = ["address", "blockNumber", "data", "logIndex", "topics", "transactionHash", "transactionIndex"];

pub(crate) const FACTS: FactTables = FactTables { block: &BLOCK_FACTS, fee_history: &[], tx: &TX_FACTS, receipt: &RECEIPT_FACTS, receipt_maybe: &[] };

fn log_facts(receipt: Value) -> Value {
    let Value::Obj(members) = receipt else { return receipt };
    let of = |k: String, v: Value| match v {
        Value::Arr(logs) if k == "logs" => (k, Value::Arr(logs.iter().map(|l| crate::endpoints::project(l, &RECEIPT_LOG_FACTS)).collect())),
        v => (k, v),
    };
    Value::Obj(members.into_iter().map(|(k, v)| of(k, v)).collect())
}

fn compared(method: &str, params: &Value, w: W) -> W {
    if method != "eth_getTransactionReceipt" {
        return w;
    }
    read_as_decided(method, params, &w).map(|v| wire::from_core(&v)).unwrap_or(w)
}

fn all_compared<E>(method: &str, params: &Value, answers: Vec<(String, Result<W, E>)>) -> Vec<(String, Result<W, E>)> {
    crate::seam();
    answers.into_iter().map(|(n, got)| (n, got.map(|w| compared(method, params, w)))).collect()
}

pub fn read_as_decided(method: &str, params: &Value, w: &W) -> Option<Value> {
    crate::here();
    let read = family::read_as_decided(method, params, w)?;
    Some(if method == "eth_getTransactionReceipt" { log_facts(read) } else { read })
}

pub fn judge(method: &str, params: &Value, answers: Vec<(String, Result<W, Trouble>)>) -> Result<Judged, NoReading> {
    crate::here();
    family::judge(method, params, all_compared(method, params, answers))
}

pub fn judge_read(method: &str, params: &Value, answers: Vec<(String, Result<W, Missing>)>) -> Result<Judged, NoReading> {
    crate::here();
    family::judge_read(method, params, all_compared(method, params, answers))
}

pub fn judge_settled(method: &str, params: &Value, answers: Vec<(String, Result<W, Missing>)>) -> Result<Judged, NoReading> {
    crate::here();
    family::judge_settled(method, params, all_compared(method, params, answers))
}

pub fn judge_named(facts: &[&str], answers: Vec<(String, Result<W, Missing>)>) -> Result<Judged, NoReading> {
    crate::seam();
    family::judge_named(facts, answers)
}

pub fn enough(method: &str, params: &Value, arrived: &[(String, Result<W, Missing>)], floor: Option<u64>) -> bool {
    crate::here();
    if method != "eth_getTransactionReceipt" {
        return family::enough(method, params, arrived, floor);
    }
    let arrived: Vec<(String, Result<W, Missing>)> = arrived.iter().map(|(n, got)| (n.clone(), got.clone().map(|w| compared(method, params, w)))).collect();
    family::enough(method, params, &arrived, floor)
}

pub fn unreadable(method: &str, params: &Value, w: &W) -> Option<Missing> {
    crate::here();
    family::unreadable(method, params, w)
}

pub fn facts_of(method: &str, params: &Value) -> Option<&'static [&'static str]> {
    crate::here();
    family::facts_of(method, params)
}

pub fn maybe_of(method: &str) -> &'static [&'static str] {
    crate::here();
    family::maybe_of(method)
}

pub fn rule_of(method: &str, params: &Value) -> Rule {
    crate::here();
    family::rule_of(method, params)
}

pub fn enough_of(method: &str, params: &Value) -> Enough {
    crate::here();
    family::enough_of(method, params)
}
