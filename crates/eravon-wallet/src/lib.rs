#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_buyer as eravon_cli;
#[cfg(not(feature = "net"))]
extern crate eravon_buyer as eravon_store;
#[cfg(not(feature = "net"))]
extern crate eravon_buyer as eravon_vault;
#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;

pub mod ahead;
#[cfg(feature = "net")]
pub mod balance;
#[cfg(feature = "net")]
pub mod cross;
pub mod fault;
#[cfg(feature = "net")]
pub mod flows;
#[cfg(not(feature = "net"))]
pub mod flows {
    pub use eravon_literals::ethbridge::{step, step_mut, LANDED, SENT, SIGNING};
    pub const KEEP_GET: &str = "get";
}
pub mod fuel;
pub mod gasless;
#[cfg(feature = "net")]
pub mod send;
#[cfg(not(feature = "net"))]
pub mod send {
    pub use crate::fuel::spendable;
}
pub mod swap;
#[cfg(feature = "net")]
pub mod tx;
#[cfg(not(feature = "net"))]
pub mod tx {
    pub use eravon_buyer::tx::{Keep, Kind, Tag};
}
#[cfg(feature = "net")]
pub mod withdraw;
#[cfg(feature = "net")]
pub use eravon_standard::worth;

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::P7;

    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
