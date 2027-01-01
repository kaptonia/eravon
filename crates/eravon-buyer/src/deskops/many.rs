use eravon_link::listing::Listing;
use eravon_literals::literals::COUNT_MAX;

pub const ONE_SERIES: &str = "series";
pub const ONE_PINNED: &str = "pinned";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Not {
    Form,
    Max,
}

pub fn one_only(p: &Listing, now: u64) -> Option<&'static str> {
    if p.terms.series.is_some() {
        return Some(ONE_SERIES);
    }
    let open = p.order.open_window;
    (p.order.expiry <= now.saturating_add(open)).then_some(ONE_PINNED)
}

pub fn count_top(cap: Option<u64>, placed: u64) -> u64 {
    let Some(cap) = cap else { return COUNT_MAX };
    cap.saturating_sub(placed).max(1)
}

pub fn takes(n: u64, one: bool, cap: Option<u64>, placed: u64) -> Result<u64, Not> {
    if (one && n != 1) || !(1..=COUNT_MAX).contains(&n) {
        return Err(Not::Form);
    }
    if n > count_top(cap, placed) { Err(Not::Max) } else { Ok(n) }
}
