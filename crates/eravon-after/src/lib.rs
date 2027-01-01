#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_buyer as eravon_cli;
#[cfg(not(feature = "net"))]
extern crate eravon_buyer as eravon_vault;
#[cfg(not(feature = "net"))]
extern crate eravon_buyer as eravon_wallet;
#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;

pub mod act;
#[cfg(feature = "net")]
pub mod company;
pub mod fault;

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::P6;

    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
