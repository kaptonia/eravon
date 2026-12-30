use eravon::json::Value;
use zikaron_anchor::rpc::{Endpoint, Trouble};
use zikaron_anchor::send as family;

pub use zikaron_anchor::send::*;

pub const GAS_LIMIT: u64 = 16_777_216;

pub fn limit_for(estimate: u64) -> u64 {
    let whole = family::limit_for(estimate);
    if estimate <= GAS_LIMIT { whole.min(GAS_LIMIT) } else { whole }
}

pub fn estimate_gas<E>(head: impl FnOnce() -> Result<u64, E>, ask: impl FnOnce(&Value) -> Result<Value, E>, call: Value, is_network: impl Fn(&E) -> bool) -> Result<u64, NoGas<E>> {
    crate::seam();
    family::estimate_gas(head, ask, call, is_network)
}

pub fn fees_of(base_fee: Option<u64>, tip: Option<u64>) -> Fees {
    Fees { gas_limit: GAS_LIMIT, ..Fees::of(base_fee, tip) }
}

pub fn submit(ep: &mut dyn Endpoint, raw: &[u8], hash: &[u8; 32]) -> Result<(), Trouble> {
    crate::seam();
    family::submit(ep, raw, hash)
}
