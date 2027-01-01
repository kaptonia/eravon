#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;

pub mod assemble;
pub mod docs;
#[cfg(feature = "net")]
pub mod export;
#[cfg(feature = "net")]
pub mod pick;
pub mod seam;

pub use eravon_watch::{Why, why};

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::S7;

    #[inline]
    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
