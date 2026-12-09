#![forbid(unsafe_code)]

pub mod answer;
pub mod audit;
pub mod body;
pub mod cryptox;
pub mod draft;
pub mod entry;
pub mod envelope;
pub mod face;
pub mod hexform;
pub mod json;
pub mod kit;
pub mod literals;
pub mod marks;
pub mod rlp;
pub mod sign;
#[cfg(test)]
mod testkit;
pub mod token;
pub mod tokens;
pub mod trace;

pub const LAW: &str = "galeed/1";
