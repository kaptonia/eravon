use eravon::json::Value;
use eravon_literals::json::Out;
use zikaron_webread::send as family;

use crate::endpoints::Table;
use crate::fault::{Fault, R};
use crate::read::{self, Reading};
use crate::seam;
use crate::transport::Transport;

pub fn estimate_pinned<T: Transport>(t: &T, table: &Table, head: u64, from: Option<&str>, to: &str, value: Option<&str>, data: Option<&str>) -> R<(u64, Reading)> {
    seam::need_address(to)?;
    let mut tx: Vec<(&'static str, Out)> = vec![("to", Out::S(to.to_string()))];
    if let Some(f) = from {
        seam::need_address(f)?;
        tx.push(("from", Out::S(f.to_string())));
    }
    if let Some(v) = value {
        seam::need_quantity("value", v)?;
        tx.push(("value", Out::S(v.to_string())));
    }
    if let Some(d) = data {
        seam::need_hex_bytes("calldata", d)?;
        tx.push(("data", Out::S(d.to_string())));
    }
    tx.sort_by(|a, b| a.0.cmp(b.0));
    let r = read::read_agreed(t, table, seam::M_ESTIMATE_GAS, vec![Out::O(tx), Out::S(seam::quantity(head))]).map_err(|f| match crate::fault::refusal(&f) {
        Some(r) if r.about_the_call() => Fault::Execution(f.detail()),
        Some(_) => Fault::Endpoint(f.detail()),
        None => f,
    })?;
    let said = read::as_str(&r)?;
    let n = said.strip_prefix("0x").filter(|h| !h.is_empty() && h.len() <= 32).and_then(|h| u128::from_str_radix(h, 16).ok()).ok_or_else(|| Fault::Endpoint(format!("{} 答的不是数量:{said}", seam::M_ESTIMATE_GAS)))?;
    match u64::try_from(n).ok().filter(|n| *n <= family::GAS_MAX) {
        Some(n) => Ok((n, r)),
        None => Err(Fault::Execution(format!("估出的气 {n} 大过一笔交易写得下的 {}", family::GAS_MAX))),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipFrom {
    Chain,
    Fallback,
}

impl TipFrom {
    pub const fn word(self) -> &'static str {
        match self {
            TipFrom::Chain => "chain",
            TipFrom::Fallback => "fallback",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fees {
    pub cap: String,
    pub tip: String,
    pub tip_from: TipFrom,
}

impl Fees {
    pub fn of(base: Option<u64>, tip: Option<u64>) -> Fees {
        let f = family::Fees::of(base, tip);
        let tip_from = if base.is_some() && tip.is_some() { TipFrom::Chain } else { TipFrom::Fallback };
        Fees { cap: f.max_fee.to_string(), tip: f.priority.min(f.max_fee).to_string(), tip_from }
    }
}

pub fn suggested_fees<T: Transport>(t: &T, table: &Table) -> R<Fees> {
    let (head, _) = read::height(t, table)?;
    suggested_fees_at(t, table, head)
}

pub fn suggested_fees_at<T: Transport>(t: &T, table: &Table, head: u64) -> R<Fees> {
    let block = read::whole(t, table, seam::M_GET_BLOCK, Value::Arr(vec![Value::Str(seam::quantity(head)), Value::Bool(false)]));
    let history = read::whole(t, table, seam::M_FEE_HISTORY, family::tip_params(head));
    for f in [&block, &history].into_iter().filter_map(|r| r.as_ref().err()) {
        if matches!(f, Fault::Unread(d) if d == crate::book::WAITS) {
            return Err(f.clone());
        }
    }
    Ok(Fees::of(block.ok().as_ref().and_then(family::base_fee_of), history.ok().as_ref().and_then(family::tip_of)))
}

pub fn price<T: Transport>(t: &T, table: &Table) -> R<(String, Reading)> {
    let r = read::read_agreed(t, table, seam::M_GAS_PRICE, vec![])?;
    let dec = seam::read_big_decimal(&read::as_str(&r)?)?;
    Ok((dec, r))
}
