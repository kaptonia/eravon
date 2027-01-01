#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;

#[cfg(feature = "net")]
pub mod bundle;
#[cfg(feature = "net")]
pub mod company;
#[cfg(feature = "net")]
pub mod draft;
#[cfg(feature = "net")]
pub mod fund;
#[cfg(feature = "net")]
pub mod goods;
pub mod link;
pub mod next;
#[cfg(feature = "net")]
pub mod opening;
pub mod pool;
#[cfg(feature = "net")]
pub mod refs;
#[cfg(feature = "net")]
pub mod resign;
#[cfg(feature = "net")]
pub mod resolve;
#[cfg(feature = "net")]
pub mod series;
#[cfg(feature = "net")]
pub mod round;
#[cfg(feature = "net")]
pub mod sign;
pub mod terms;
#[cfg(feature = "net")]
pub mod verdict;

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::S1;

    #[inline]
    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
