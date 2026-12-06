use eravon_literals::constants::{self as k7, PriceFeed};
use eravon_terms::u256::U256;

pub const NO_FEED: &str = "noFeed";
pub const UNREAD: &str = "unread";
pub const STALE: &str = "stale";
pub const NOT_POSITIVE: &str = "notPositive";
pub const DECIMALS: &str = "decimals";
pub const TOO_BIG: &str = "tooBig";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Worth {
    Cents(U256),
    Unpriced(&'static str),
}

impl Worth {
    pub fn cents(&self) -> Option<&U256> {
        match self {
            Worth::Cents(c) => Some(c),
            Worth::Unpriced(_) => None,
        }
    }

    pub fn usd(&self) -> Option<String> {
        self.cents().map(usd_text)
    }

    pub fn why(&self) -> Option<&'static str> {
        match self {
            Worth::Cents(_) => None,
            Worth::Unpriced(w) => Some(w),
        }
    }
}

pub fn usd_text(cents: &U256) -> String {
    let raw = cents.to_dec();
    let raw = format!("{raw:0>3}");
    let (int, frac) = raw.split_at(raw.len() - 2);
    format!("{int}.{frac}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegRead {
    pub answer: String,
    pub updated_at: u64,
    pub decimals: u64,
}

pub fn legs_judged(feed: &PriceFeed, reads: &[Option<LegRead>], now: u64) -> Result<Vec<(U256, u8)>, &'static str> {
    if reads.len() != feed.legs.len() {
        return Err(UNREAD);
    }
    let mut out = Vec::new();
    for (leg, read) in feed.legs.iter().zip(reads) {
        let Some(r) = read else { return Err(UNREAD) };
        if r.decimals != u64::from(leg.decimals) {
            return Err(DECIMALS);
        }
        if r.answer.starts_with('-') || r.answer.bytes().all(|b| b == b'0') {
            return Err(NOT_POSITIVE);
        }
        if !crate::feed::fresh_enough(&r.answer, r.updated_at, now, leg.max_age) {
            return Err(STALE);
        }
        let a = U256::from_dec(&r.answer).ok_or(NOT_POSITIVE)?;
        out.push((a, leg.decimals));
    }
    Ok(out)
}

pub fn cents(amount: &U256, token_decimals: u8, legs: &[(U256, u8)]) -> Result<U256, &'static str> {
    let Some(((first, _), rest)) = legs.split_first() else { return Err(NO_FEED) };
    let mut x = amount.mul_wide(first);
    for (a, _) in rest {
        x = x.checked_mul(a).ok_or(TOO_BIG)?;
    }
    x = x.checked_mul(&U256::from_u64(100)).ok_or(TOO_BIG)?;
    let mut shift: u32 = u32::from(token_decimals) + legs.iter().map(|(_, d)| u32::from(*d)).sum::<u32>();
    while shift > 0 {
        let step = shift.min(19);
        x = x.div_small(10u64.pow(step));
        shift -= step;
    }
    x.narrow().ok_or(TOO_BIG)
}

pub fn worth_of(chain: u64, token: &str, have: &str, token_decimals: Option<u64>, reads: &[Option<LegRead>], now: u64) -> Worth {
    let Some(feed) = k7::price_feed(chain, token) else { return Worth::Unpriced(NO_FEED) };
    let Some(d) = token_decimals.and_then(|d| u8::try_from(d).ok()) else { return Worth::Unpriced(DECIMALS) };
    let Some(amount) = U256::from_dec(have) else { return Worth::Unpriced(UNREAD) };
    match legs_judged(feed, reads, now).and_then(|legs| cents(&amount, d, &legs)) {
        Ok(c) => Worth::Cents(c),
        Err(why) => Worth::Unpriced(why),
    }
}

pub fn leg_read<T: eravon_chain::transport::Transport>(t: &T, table: &eravon_chain::endpoints::Table, feed: &str) -> Option<LegRead> {
    match crate::feed::observe(t, table, feed) {
        Ok(crate::feed::Seen::Round(r)) => Some(LegRead { answer: r.answer, updated_at: r.updated_at, decimals: r.decimals }),
        _ => None,
    }
}

pub fn on<T: eravon_chain::transport::Transport>(t: &T, table: &eravon_chain::endpoints::Table, token: &str, have: &str, decimals: Option<u64>, now: u64) -> Worth {
    let legs = k7::price_feed(table.on, token).map(|f| f.legs).unwrap_or_default();
    let reads: Vec<Option<LegRead>> = legs.iter().map(|l| leg_read(t, table, l.address)).collect();
    worth_of(table.on, token, have, decimals, &reads, now)
}

pub fn native_legs<T: eravon_chain::transport::Transport>(t: &T, table: &eravon_chain::endpoints::Table, now: u64) -> Result<Vec<(U256, u8)>, &'static str> {
    let Some(feed) = k7::native_feed(table.on) else { return Err(NO_FEED) };
    let reads: Vec<Option<LegRead>> = feed.legs.iter().map(|l| leg_read(t, table, l.address)).collect();
    legs_judged(feed, &reads, now)
}

pub fn ahead<T: eravon_chain::transport::Transport>(t: &T, table: &eravon_chain::endpoints::Table, tokens: &[String]) {
    let mut feeds: Vec<String> = Vec::new();
    for tok in tokens {
        for l in k7::price_feed(table.on, tok).map(|f| f.legs).unwrap_or_default() {
            let a = l.address.to_ascii_lowercase();
            if !feeds.contains(&a) {
                feeds.push(a);
            }
        }
    }
    let (Ok(round), Ok(places)) = (crate::call::feed_latest_round(), crate::call::feed_decimals()) else { return };
    let views: Vec<(String, Vec<u8>)> = feeds.into_iter().flat_map(|f| [(f.clone(), round.clone()), (f, places.clone())]).collect();
    crate::chain::ahead_views(t, table, &views);
}

pub fn total<'a>(worths: impl IntoIterator<Item = &'a Worth>) -> (U256, usize) {
    let (mut sum, mut unpriced) = (U256::ZERO, 0usize);
    for w in worths {
        match w {
            Worth::Cents(c) => sum = sum.overflowing_add(c).0,
            Worth::Unpriced(_) => unpriced += 1,
        }
    }
    (sum, unpriced)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(answer: &str, at: u64) -> Option<LegRead> {
        Some(LegRead { answer: answer.into(), updated_at: at, decimals: 8 })
    }

    const USDC: &str = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
    const WBTC: &str = "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599";
    const NOW: u64 = 1_800_000_000;

    #[test]
    fn one_leg_floors_to_the_cent() {
        assert_eq!(worth_of(1, USDC, "12345678", Some(6), &[read("99990000", NOW)], NOW), Worth::Cents(U256::from_u64(1234)), "12.345678 USDC at 0.9999 is 12.344443…, floored to 12.34");
        assert_eq!(worth_of(1, USDC, "1", Some(6), &[read("100000000", NOW)], NOW), Worth::Cents(U256::ZERO), "a millionth of a dollar floors to nothing");
        assert_eq!(usd_text(&U256::from_u64(1234)), "12.34");
        assert_eq!(usd_text(&U256::from_u64(5)), "0.05");
    }

    #[test]
    fn two_legs_multiply_before_one_floor() {
        let w = worth_of(1, WBTC, "150000000", Some(8), &[read("99800000", NOW - 10), read("6000000000000", NOW - 10)], NOW);
        assert_eq!(w, Worth::Cents(U256::from_u64(8_982_000)), "1.5 WBTC × 0.998 BTC × 60,000 USD = 89,820.00");
    }

    #[test]
    fn a_huge_amount_does_not_overflow_and_one_past_reach_is_unpriced() {
        let huge = U256::MAX.to_dec();
        let w = worth_of(1, WBTC, &huge, Some(8), &[read("100000000", NOW), read("100000000", NOW)], NOW);
        let want = U256::MAX.div_rem_small(1_000_000).0;
        assert_eq!(w, Worth::Cents(want), "max units at one dollar each, eight places: exact, floored");
        let big = format!("1{}", "0".repeat(70));
        assert_eq!(worth_of(1, WBTC, &big, Some(0), &[read(&"9".repeat(70), NOW), read(&"9".repeat(70), NOW)], NOW), Worth::Unpriced(TOO_BIG));
    }

    #[test]
    fn each_way_a_leg_fails_leaves_the_coin_unpriced_by_its_own_name() {
        assert_eq!(worth_of(1, WBTC, "100", Some(8), &[read("99800000", NOW), None], NOW), Worth::Unpriced(UNREAD), "a leg not read");
        assert_eq!(worth_of(1, WBTC, "100", Some(8), &[read("99800000", NOW), read("6000000000000", NOW - 5_401)], NOW), Worth::Unpriced(STALE), "the second leg past its own ceiling");
        assert_eq!(worth_of(1, USDC, "100", Some(6), &[read("0", NOW)], NOW), Worth::Unpriced(NOT_POSITIVE));
        assert_eq!(worth_of(1, USDC, "100", Some(6), &[read("-5", NOW)], NOW), Worth::Unpriced(NOT_POSITIVE));
        assert_eq!(worth_of(1, USDC, "100", Some(6), &[Some(LegRead { answer: "100000000".into(), updated_at: NOW, decimals: 18 })], NOW), Worth::Unpriced(DECIMALS), "a feed answering in other places than the table's");
        assert_eq!(worth_of(11_155_111, "0x08210F9170F89Ab7658F0B5E3fF39b0E03C594D4", "100", Some(6), &[], NOW), Worth::Unpriced(NO_FEED));
        assert_eq!(worth_of(560_048, USDC, "100", Some(6), &[read("100000000", NOW)], NOW), Worth::Unpriced(NO_FEED), "a custom chain");
        assert_eq!(worth_of(1, USDC, "100", Some(6), &[read("100000000", NOW - 124_200)], NOW), Worth::Cents(U256::ZERO), "at the ceiling itself still fresh");
    }

    #[test]
    fn the_total_adds_the_priced_and_counts_the_rest() {
        let ws = [Worth::Cents(U256::from_u64(150)), Worth::Unpriced(STALE), Worth::Cents(U256::from_u64(50)), Worth::Unpriced(NO_FEED)];
        assert_eq!(total(&ws), (U256::from_u64(200), 2));
    }
}
