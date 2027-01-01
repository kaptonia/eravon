#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;
#[cfg(not(feature = "net"))]
extern crate eravon_standard as eravon_vault;

pub mod act;
pub mod book;
pub mod fault;
pub mod gas;
pub mod guild;
pub mod judge;
pub mod lapse;
pub mod quote;
pub mod registry;
#[cfg(feature = "net")]
pub mod table;
#[cfg(not(feature = "net"))]
#[path = "page/table.rs"]
pub mod table;
#[cfg(feature = "net")]
pub mod view;
pub mod wire;

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::S3;

    #[inline]
    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
