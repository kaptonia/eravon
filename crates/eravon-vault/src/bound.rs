use crate::vfault::{Fault, R};
pub use eravon_store::bound::*;

fn no((token, detail): No) -> Fault {
    Fault::Down { token, detail }
}

pub fn of(data: &str, who: &str) -> R<Option<Bound>> {
    match crate::store::read_identity(data, who) {
        Ok(t) => Ok(Bound::of(&t)),
        Err(eravon_store::fault::Fault::Missing(_)) => Ok(None),
        Err(e) => Err(Fault::from(e)),
    }
}

pub fn order(data: &str, who: &str, payout: &str, chain: u64) -> R<()> {
    let Some(b) = of(data, who)? else { return Ok(()) };
    b.on(chain).and_then(|()| b.pays(payout)).map_err(no)
}

pub fn free(data: &str, who: &str) -> R<()> {
    of(data, who)?.map_or(Ok(()), |b| Err(no((E_BOUND_ADDRESS, b.payout))))
}
