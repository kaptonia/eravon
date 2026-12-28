#![forbid(unsafe_code)]

pub mod action {
    pub use zikaron_anchor::action::*;

    pub(crate) fn height(w: &crate::wire::W) -> Option<u64> {
        let digits = w.as_str()?.strip_prefix("0x")?;
        let read = !digits.is_empty() && digits.len() <= 16 && digits.bytes().all(|b| b.is_ascii_hexdigit());
        read.then(|| u64::from_str_radix(digits, 16).ok()).flatten()
    }
}
pub mod ahead {
    pub use zikaron_anchor::ahead::*;
}
pub mod ask;
pub mod attest;
pub mod book {
    pub use zikaron_anchor::book::*;
}
pub mod clock;
pub mod cow;
pub mod deploy;
pub mod endpoints {
    pub use crate::table::{Table, V_TABLE};
    pub use zikaron_anchor::endpoints::*;
}
pub mod fault;
pub mod gas;
pub mod input {
    pub use zikaron_anchor::input::*;

    pub fn assemble(fragment: &eravon::json::Value, root: &str, pile: &[String]) -> Option<eravon::json::Value> {
        crate::seam();
        zikaron_anchor::input::assemble(fragment, root, pile)
    }
}
pub mod judge;
pub mod node;
pub mod nonce {
    pub use zikaron_anchor::nonce::*;
}
pub mod oneread {
    pub use zikaron_anchor::oneread::*;
}
pub mod patience {
    pub use zikaron_anchor::patience::*;

    pub fn within(asks: u32) -> std::time::Duration {
        crate::here();
        zikaron_anchor::patience::within(asks)
    }
}
pub mod poll;
pub mod read;
pub mod recall;
pub mod proofs {
    pub use zikaron_anchor::proofs::*;
}
pub mod rest {
    pub use zikaron_anchor::rest::*;
}
pub mod revoke {
    pub use zikaron_anchor::revoke::*;
}
pub mod rlp {
    pub use zikaron_anchor::rlp::*;
}
pub mod rpc {
    pub use eravon_net::{env, follow_the_terminal};
    pub use zikaron_anchor::rpc::*;
}
pub mod said {
    pub use zikaron_anchor::said::*;
}
pub mod scan;
pub mod seam;
pub mod send;
pub mod settled;
pub mod sending;
pub mod table;
pub mod task;
pub mod trace;
pub mod transport;
pub mod trie {
    pub use zikaron_anchor::trie::*;
}
pub mod trouble {
    pub use zikaron_anchor::trouble::*;
}
pub mod tx {
    pub use zikaron_anchor::tx::*;
}
pub mod wire {
    pub use zikaron_anchor::wire::*;
}

pub fn here() {
    static HERE: std::sync::Once = std::sync::Once::new();
    HERE.call_once(|| {
        eravon_net::here();
        assert!(zikaron_anchor::judge::compare_by(judge::FACTS), "the chain layer was given another product's fact tables before this one's");
        assert!(node::register(), "the chain layer was given another way to open nodes before this one's");
    });
}

pub fn seam() {
    mark::mark(mark::FEATURE);
}

pub mod json_in {
    pub type In = eravon_literals::json::In;
}

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::A2;

    #[inline]
    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
