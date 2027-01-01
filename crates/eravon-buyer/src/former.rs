use crate::fault::Fault;

pub const AMOUNT: &str = "E_P7_AMOUNT";

pub fn p7(token: &str, why: impl Into<String>) -> Fault {
    Fault::Down { layer: "P7", token: token.to_string(), why: why.into() }
}
