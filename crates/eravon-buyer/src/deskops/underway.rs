#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    pub owner: String,
    pub kind: String,
    pub order: String,
    pub token: String,
    pub amount: String,
    pub payee: String,
    pub once: bool,
}
