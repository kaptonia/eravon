#![forbid(unsafe_code)]

pub mod abi;
pub mod call;
pub mod event;
pub mod fault;
pub mod gate;
pub mod order;
pub mod sol;
pub mod trade;
pub mod tx;

pub mod mark {
    pub const FEATURE: eravon_literals::trace::Feature = eravon_literals::trace::Feature::A1;

    #[inline]
    pub fn mark(feature: eravon_literals::trace::Feature) {
        eravon_literals::trace::mark(feature);
    }
}
