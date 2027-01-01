#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;
#[cfg(not(feature = "net"))]
extern crate self as eravon_store;
#[cfg(not(feature = "net"))]
extern crate self as eravon_vault;

#[cfg(feature = "net")]
pub mod cctp;
pub mod chain;
pub mod chained;
#[cfg(feature = "net")]
pub mod company;
pub mod consent;
pub mod cow;
pub mod gate;
pub mod multi;
pub mod feed;
pub mod precheck;
#[cfg(feature = "net")]
pub mod present;
#[cfg(not(feature = "net"))]
#[path = "page/present.rs"]
pub mod present;
#[cfg(feature = "net")]
pub mod proposal;
#[cfg(not(feature = "net"))]
#[path = "page/settings.rs"]
pub mod settings;
#[cfg(not(feature = "net"))]
#[path = "page/kept.rs"]
pub mod kept;
#[cfg(not(feature = "net"))]
#[path = "page/lang.rs"]
pub mod lang;
#[cfg(not(feature = "net"))]
#[path = "page/tokens.rs"]
pub mod tokens;
#[cfg(feature = "net")]
pub mod worth;

pub use eravon_standard_abi::{abi, call, event, fault, order, sol, tx};

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::A1;

    #[inline]
    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
