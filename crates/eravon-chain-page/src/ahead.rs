#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Want {
    pub tx: [u8; 32],
    pub block: [u8; 32],
    pub number: u64,
    pub who: [u8; 20],
    pub hash: [u8; 32],
}
