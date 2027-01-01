use eravon_chain::endpoints::Table;
use eravon_chain::transport::Auto;
use eravon_literals::json::Out;
use eravon_order_form::order as form;
use eravon_standard::order::Order;

use crate::answer;
use crate::fault::R;
use crate::home::Source;

#[derive(Clone)]
pub struct Wire {
    pub t: Auto,
    pub table: Table,
    pub source: Source,
    pub chain_id: u64,
    pub logic: String,
    pub registries: Vec<String>,
}

impl Wire {
    pub fn listed(&self, listing_logic: &str) -> Wire {
        Wire { logic: eravon_watch::poll::made_under(self.chain_id, listing_logic, &self.logic).0, ..self.clone() }
    }

    pub fn rows(&self) -> Vec<(&'static str, Out)> {
        vec![
            ("endpointCount", Out::N(self.table.list.len() as u64)),
            ("endpointSource", Out::S(self.source.word().to_string())),
        ]
    }
}

pub fn order_of(terms_bytes: &[u8], candidate: u64, buyer_key: &str, buyer_payout: &str, open_by: u64, prev: &str) -> R<Order> {
    Ok(form::order_of(terms_bytes, candidate, buyer_key, buyer_payout, open_by, prev)?)
}

pub fn open_by_at(expiry: u64, open_window: u64, now: u64) -> R<u64> {
    Ok(form::open_by_at(expiry, open_window, now)?)
}

pub fn derive_rows(o: &Order, chain_id: u64, logic: &str) -> R<(String, String, [u8; 32])> {
    let d = o.derive(chain_id, logic)?;
    Ok((answer::hex(&d.salt), d.instance.clone(), d.order_digest))
}

pub fn sign(key: &[u8; 32], digest: &[u8; 32]) -> R<String> {
    Ok(form::sign(key, digest)?)
}
