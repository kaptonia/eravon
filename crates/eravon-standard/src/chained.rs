use crate::fault::{Fault, R};

pub fn fault(f: eravon_chain::fault::Fault) -> Fault {
    Fault::Chain { token: f.name().to_string(), detail: f.detail() }
}

pub trait Chained<T> {
    fn chained(self) -> R<T>;
}

impl<T> Chained<T> for Result<T, eravon_chain::fault::Fault> {
    fn chained(self) -> R<T> {
        self.map_err(fault)
    }
}
