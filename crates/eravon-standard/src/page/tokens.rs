use eravon_literals::constants::PRESETS;
use eravon_literals::units;

pub use eravon_literals::units::{amount, figure, pair, short, Form, Words};

use crate::settings::TokenRow;

pub const ZH: Words<'static> = eravon_literals::constants::UNITS_ZH;
pub const EN: Words<'static> = eravon_literals::constants::UNITS_EN;

pub const FROM_FACTORY: &str = "factory";
pub const FROM_CHAIN: &str = "chain";
pub const FROM_CHAIN_SINGLE: &str = "chain-single";
pub const FROM_MANUAL: &str = "manual";

pub fn current() -> Vec<TokenRow> {
    PRESETS
        .iter()
        .flat_map(|n| {
            n.tokens.iter().map(move |t| TokenRow {
                chain: n.chain_id,
                address: t.address.to_ascii_lowercase(),
                label: t.symbol.to_string(),
                decimals: Some(t.decimals),
                source: FROM_FACTORY.to_string(),
            })
        })
        .collect()
}

pub fn find<'a>(rows: &'a [TokenRow], chain: u64, address: &str) -> Option<&'a TokenRow> {
    rows.iter().find(|t| t.chain == chain && t.address.eq_ignore_ascii_case(address.trim()))
}

pub fn decimals_of(rows: &[TokenRow], chain: u64, address: &str, recorded: Option<u64>) -> Option<u8> {
    find(rows, chain, address).and_then(|t| t.decimals).or_else(|| recorded.filter(|d| *d <= u64::from(units::DECIMALS_MAX)).map(|d| d as u8))
}

pub fn name(rows: &[TokenRow], chain: u64, address: &str, w: &Words) -> String {
    find(rows, chain, address).map(|t| t.label.clone()).unwrap_or_else(|| format!("{} {}", w.unlisted, short(address)))
}
