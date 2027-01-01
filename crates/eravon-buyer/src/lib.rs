#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "net"), allow(dead_code, unused_imports))]

#[cfg(not(feature = "net"))]
extern crate eravon_chain_page as eravon_chain;
extern crate self as eravon_cli;
#[cfg(not(feature = "net"))]
extern crate self as eravon_store;

pub mod after_company;
pub mod agent;
pub mod answer;
pub mod buyer;
pub mod deskops;
pub mod fault;
pub mod former;
pub mod home;
pub mod pack;
#[cfg(not(feature = "net"))]
pub mod page;
pub mod seller;
pub mod send;
pub mod shared;
pub mod topup;
pub mod tx;

#[cfg(not(feature = "net"))]
pub use page::eravon_vault::{payout, session, store, tokens, vfault};
#[cfg(not(feature = "net"))]
pub mod vault {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Seat {
        Seller,
        Buyer,
    }

    impl Seat {
        pub const fn word(self) -> &'static str {
            match self {
                Seat::Seller => "seller",
                Seat::Buyer => "buyer",
            }
        }
    }
}
#[cfg(not(feature = "net"))]
pub mod settings {
    pub type Flow = eravon_literals::ethbridge::Flow<eravon_literals::json::In>;
    pub use eravon_literals::ethbridge::FlowStep;
}
