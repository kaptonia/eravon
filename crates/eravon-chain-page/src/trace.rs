use crate::endpoints::Table;
use crate::fault::R;
use crate::read::Agreement;
use crate::transport::Transport;

pub(crate) const SUPPORT_WORDS: [&str; 3] = ["callTracer", "parity", "none"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub from: String,
    pub input: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Traced {
    Found { call: Call, agreement: Agreement, endpoints: usize },
    NotFound { agreement: Agreement, endpoints: usize },
    Untraced,
}

pub fn find<T: Transport>(_t: &T, _table: &Table, _tx: &str, _to: &str, _selector: &str) -> R<(Traced, ())> {
    Ok((Traced::Untraced, ()))
}

pub fn ahead<T: Transport>(_t: &T, _table: &Table, _txs: &[String]) {}
