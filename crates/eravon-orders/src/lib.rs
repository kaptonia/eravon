#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;
#[cfg(not(feature = "net"))]
extern crate eravon_standard as eravon_vault;
#[cfg(not(feature = "net"))]
extern crate eravon_standard as eravon_store;

pub mod day;
pub mod detail;
pub mod ended;
#[cfg(feature = "net")]
pub mod label;
#[cfg(feature = "net")]
pub mod shipto;
pub mod status;
pub mod table;
pub mod when;

pub use eravon_watch::{Why, Wire, why};

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::S2;

    #[inline]
    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}

fn a3w(e: eravon_scan::fault::Fault) -> Why {
    why(&e.name(), e.detail())
}

#[cfg(feature = "net")]
fn a5w(e: eravon_store::fault::Fault) -> Why {
    why(e.name(), e.detail())
}
