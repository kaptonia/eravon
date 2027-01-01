#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenRow {
    pub chain: u64,
    pub address: String,
    pub label: String,
    pub decimals: Option<u8>,
    pub source: String,
}
