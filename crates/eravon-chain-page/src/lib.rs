#![forbid(unsafe_code)]

extern crate self as eravon_net;

pub mod ahead;
pub mod book;
#[path = "../../eravon-chain/src/clock.rs"]
pub mod clock;
pub mod cow;
pub mod deploy;
pub mod drive;
pub mod fault;
pub mod gas;
pub mod read;
mod rest;
#[allow(dead_code)]
#[path = "../../eravon-chain/src/seam.rs"]
pub mod seam;
pub mod send;
pub mod sending;
#[path = "../../eravon-chain/src/table.rs"]
pub mod table;
pub mod trace;
pub mod transport;

pub use zikaron_webread::address::{read_address, sayable, NotAnAddress, Scheme, Target};

pub mod endpoints {
    pub fn until_enough<T, R>(items: Vec<T>, work: impl Fn(T) -> R + 'static, _lost: impl Fn() -> R, mut enough: impl FnMut(&[Option<R>]) -> bool, _answered: impl Fn(&R) -> bool) -> Vec<Option<R>> {
        let mut out: Vec<Option<R>> = items.into_iter().map(|i| Some(work(i))).collect();
        let _ = enough(&out);
        out.shrink_to_fit();
        out
    }

    pub fn every<S>(_: &[S]) -> bool {
        false
    }

    pub use crate::table::{Table, V_TABLE};
    pub use zikaron_webread::endpoints::distinct_places;
    #[cfg(not(test))]
    pub use zikaron_webread::endpoints::place_of;

    #[cfg(test)]
    pub fn place_of(row: &str) -> String {
        match crate::rest::of_lane(row) {
            Some((base, _)) => crate::read_address(base).map_or_else(|_| row.to_string(), |t| t.host.to_ascii_lowercase()),
            None => zikaron_webread::endpoints::place_of(row),
        }
    }
}

pub mod json_in {
    pub type In = eravon_literals::json::In;
}

pub mod recall {
    pub struct Kept;

    pub fn current() -> Option<Kept> {
        None
    }

    pub(crate) fn base_fee_missed(_chain: u64) {}
}

pub mod nonce {
    pub use zikaron_webread::nonce::Gap;
}

pub mod said {
    pub use zikaron_webread::said::Refusal;
}

pub mod settled {
    pub use zikaron_webread::settled::margin_of;
}
