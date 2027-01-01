use eravon_literals::constants as k7;

use crate::fault::{Fault, R};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trade {
    New,
    Begun,
}

pub fn payable_under(g: Option<k7::Generation>, trade: Trade) -> R<()> {
    match g {
        Some(k7::Generation::Past(p)) if trade == Trade::New || !p.shape.reads_as_current() => Err(Fault::PastListing { logic: p.logic.to_string() }),
        _ => Ok(()),
    }
}
