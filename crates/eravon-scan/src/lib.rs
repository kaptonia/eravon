#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;

#[cfg(feature = "net")]
pub mod bare;
pub mod board;
pub mod codes;
pub mod evidence;
pub mod fast;
pub mod fault;
#[cfg(feature = "net")]
pub mod floor;
pub mod judged;
#[cfg(feature = "net")]
pub mod kit;
#[cfg(not(feature = "net"))]
pub mod kit {
    pub fn input_of(_raw: &[u8]) -> Option<Vec<u8>> {
        None
    }
}
pub mod ledger;
pub mod log;
pub mod records;
pub mod scan;
pub mod succession;
pub mod terms;
pub mod times;

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::A3;

    #[inline]
    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
