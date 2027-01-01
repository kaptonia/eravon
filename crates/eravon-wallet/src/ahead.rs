use std::cmp::Ordering;

use eravon_cli::fault::{Fault as Cf, R as CR};
use eravon_cli::shared::Wire;
use eravon_literals::constants as k7;
use eravon_store::settings::Flow;
use eravon_terms::u256::U256;

#[cfg(feature = "net")]
use crate::flows::{self as fl, State, Wires};
use crate::gasless::{self as gl, Offer};
#[cfg(feature = "net")]
use crate::tx::Keep;

pub const KEEP_FOR: &str = "for";
pub const KEEP_ERRAND: &str = "errand";
pub const KEEP_HANDED: &str = "handedOver";

pub const E_AHEAD_SMALL: &str = "E_AHEAD_SMALL";
pub const E_AHEAD_MOVED: &str = "E_AHEAD_MOVED";
pub const E_AHEAD_EXPIRED: &str = "E_AHEAD_EXPIRED";
pub const E_AHEAD_STOPPED: &str = "E_AHEAD_STOPPED";

pub const E_AHEAD_LEFT: &str = "E_AHEAD_LEFT";
pub const NAMES: [&str; 5] = [E_AHEAD_SMALL, E_AHEAD_MOVED, E_AHEAD_EXPIRED, E_AHEAD_STOPPED, E_AHEAD_LEFT];

pub const LATER_GAS: u64 = 800_000;
pub const TIMES: u64 = 2;
pub const FRESH_SECS: u64 = 3_600;
pub const LOOK_SECS: u64 = 3;
const TRIES: usize = 4;
const SPARE_BPS: u64 = 20;
const LOOSE_BPS: u64 = 200;
const BPS: u64 = 10_000;

fn p9(token: &str, why: impl Into<String>) -> Cf {
    Cf::Down { layer: "P9", token: token.to_string(), why: why.into() }
}

fn token(f: &Cf) -> &str {
    match f {
        Cf::Down { token, .. } => token,
        Cf::Waits { stop, .. } => token(stop),
        other => other.name(),
    }
}

fn over(a: &U256, b: &U256) -> bool {
    a.cmp_u(b) == Ordering::Greater
}

fn plus(a: &U256, b: &U256) -> U256 {
    let (s, o) = a.overflowing_add(b);
    if o { U256::MAX } else { s }
}

fn less(a: &U256, b: &U256) -> U256 {
    if over(a, b) { a.overflowing_sub(b).0 } else { U256::ZERO }
}

pub fn wanted(price: &U256, gas: u64, flat: &U256, floor: &U256) -> U256 {
    let run = price.mul_wide(&U256::from_u64(gas)).narrow().unwrap_or(U256::MAX);
    let once = plus(&run, flat);
    let twice = once.mul_div_small(TIMES, 1).unwrap_or(U256::MAX);
    if over(floor, &twice) { *floor } else { twice }
}

pub fn price_on(w: &Wire) -> CR<U256> {
    Ok(U256::from_dec(&eravon_chain::gas::price(&w.t, &w.table)?.0).unwrap_or(U256::ZERO))
}

fn scaled(a: &U256, want: &U256, got: &U256) -> U256 {
    let wide = a.mul_wide(want);
    if got.is_zero() {
        return U256::MAX;
    }
    let mut rest = U256::ZERO;
    let mut out = U256::ZERO;
    for i in (0..512).rev() {
        let top = rest.bit(255);
        rest = rest.overflowing_add(&rest).0;
        if (wide.0[i / 64] >> (i % 64)) & 1 == 1 {
            rest = rest.overflowing_add(&U256::ONE).0;
        }
        if top || !over(got, &rest) {
            rest = rest.overflowing_sub(got).0;
            if i > 255 {
                return U256::MAX;
            }
            out.0[i / 64] |= 1 << (i % 64);
        }
    }
    out
}

pub fn next_sell(o: &Offer, want: &U256) -> U256 {
    let used = less(&o.sell, &o.fee);
    let more = scaled(&used, want, &o.least);
    let spare = more.mul_div_small(SPARE_BPS, BPS).unwrap_or(U256::ZERO);
    plus(&plus(&plus(&more, &spare), &o.fee), &U256::ONE)
}

fn close(sell: &U256, tight: &U256) -> bool {
    !over(sell, &tight.mul_div_small(BPS + LOOSE_BPS, BPS).unwrap_or(U256::MAX))
}

const TOO_SMALL: &str = "SellAmountDoesNotCoverFee";

fn too_small(f: &Cf) -> bool {
    token(f) == gl::E_GL_REFUSED && f.detail().contains(TOO_SMALL)
}

pub fn sized(first: U256, want: &U256, ask: &mut dyn FnMut(&U256) -> CR<Offer>) -> CR<Offer> {
    let mut sell = first;
    let mut good: Option<Offer> = None;
    for _ in 0..TRIES {
        match ask(&sell) {
            Ok(o) => {
                let tight = next_sell(&o, want);
                let reaches = !over(want, &o.least);
                if reaches && close(&sell, &tight) {
                    return Ok(o);
                }
                if reaches {
                    good = Some(o);
                }
                sell = tight;
            }
            Err(e) if too_small(&e) => {
                if let Some(o) = good {
                    return Err(p9(E_AHEAD_SMALL, format!("{SMALL_HEAD}{}{SMALL_TAIL}", o.least.to_dec())));
                }
                sell = sell.mul_div_small(4, 1).unwrap_or(U256::MAX);
            }
            Err(e) => return Err(e),
        }
    }
    good.ok_or_else(|| p9(E_AHEAD_MOVED, "the price kept moving while it was read; nothing was signed"))
}

const SMALL_HEAD: &str = "the order service takes no order this small; the least it was seen to take gives ";
const SMALL_TAIL: &str = " wei";

pub fn small_of(detail: &str) -> Option<U256> {
    U256::from_dec(detail.split_once(SMALL_HEAD)?.1.split_once(SMALL_TAIL)?.0)
}

pub fn offer_for(w: &Wire, me: &str, want: &U256, slippage: u32) -> CR<Offer> {
    let usdc = gl::usdc_on(w.chain_id).ok_or_else(|| p9(gl::E_GL_CHAIN, format!("chain {} has no gasless swap", w.chain_id)))?;
    if want.is_zero() {
        return Err(eravon_cli::former::p7(eravon_cli::former::AMOUNT, "the ETH to get is zero"));
    }
    let settle = price_on(w)?.mul_wide(&U256::from_u64(k7::COW_SETTLE_GAS)).narrow().unwrap_or(U256::MAX);
    let first = crate::swap::quote(w, me, None, Some(usdc), &plus(want, &settle))?.out;
    sized(plus(&first, &U256::ONE), want, &mut |sell| gl::quote(w, me, sell, slippage))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Errand {
    pub kind: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ahead {
    pub least: U256,
    pub errand: Option<Errand>,
}

impl Ahead {
    pub fn keep(&self, f: &mut Flow) {
        if let Some(e) = &self.errand {
            f.put(KEEP_FOR, &e.kind);
            f.put(KEEP_ERRAND, &e.body);
        }
    }

    pub fn stands(&self, o: Offer) -> CR<Offer> {
        if over(&self.least, &o.buy) {
            return Err(p9(E_AHEAD_MOVED, format!("the price moved: {} wei was shown as the least, {} wei is offered now; nothing was signed", self.least.to_dec(), o.buy.to_dec())));
        }
        Ok(if over(&self.least, &o.least) { Offer { least: self.least, ..o } } else { o })
    }
}

pub fn errand_of(f: &Flow) -> Option<Errand> {
    Some(Errand { kind: f.kept(KEEP_FOR)?.to_string(), body: f.kept(KEEP_ERRAND).unwrap_or_default().to_string() })
}

pub fn handed(f: &Flow) -> bool {
    f.kept(KEEP_HANDED).is_some()
}

pub fn fresh(f: &Flow, now: u64) -> bool {
    now <= f.began.saturating_add(FRESH_SECS)
}

#[cfg(feature = "net")]
pub fn hand_over(data: &str, me: &str, id: &str) -> CR<bool> {
    let mut first = false;
    fl::change(data, me, id, |f| {
        first = !handed(f);
        f.put(KEEP_HANDED, "1");
    })
    .map_err(Cf::Io)?;
    Ok(first)
}

#[cfg(feature = "net")]
pub fn done(data: &str, me: &str, id: &str) -> CR<()> {
    fl::done(data, me, id).map_err(Cf::Io)
}

#[cfg(feature = "net")]
fn no_flags() -> CR<eravon_cli::shared::Flags> {
    eravon_cli::shared::Flags::read(&[]).map_err(|m| Cf::Arg(format!("{m:?}")))
}

#[cfg(feature = "net")]
pub struct Go {
    pub sell: U256,
    pub slippage: u32,
    pub held: U256,
    pub ahead: Ahead,
}

#[cfg(feature = "net")]
pub fn begin(k: &Keep<'_>, w: &Wire, s: &eravon_vault::session::Session, me: &str, g: &Go, now: u64, still: &dyn Fn() -> bool) -> CR<String> {
    let flags = no_flags()?;
    let ask = gl::Ask { amount: g.sell, slippage: g.slippage, send: true, held: g.held, flags: &flags, ahead: Some(&g.ahead) };
    match gl::order_out(k, w, s, me, &ask, now, still) {
        Ok(d) => d
            .rows
            .iter()
            .find_map(|(n, v)| match v {
                eravon_literals::json::Out::S(id) if *n == "flow" => Some(id.clone()),
                _ => None,
            })
            .ok_or_else(|| p9(E_AHEAD_STOPPED, "the order went out without a record")),
        Err(Cf::Waits { stop, flow, .. }) => {
            if token(&stop) == gl::E_GL_REFUSED {
                done(k.data, me, &flow)?;
                return Err(*stop);
            }
            Ok(flow)
        }
        Err(e) => Err(e),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Got {
    Filled(Box<Flow>),
    Expired,
    Stopped,
    Refused(Box<Cf>),
}

#[cfg(feature = "net")]
pub fn turn(look: &mut dyn FnMut() -> CR<Option<fl::Row>>, again: &mut dyn FnMut(&fl::Row) -> CR<()>, still: &dyn Fn() -> bool) -> CR<Option<Got>> {
    if !still() {
        return Ok(Some(Got::Stopped));
    }
    let Some(row) = look()? else { return Ok(Some(Got::Expired)) };
    match row.state {
        State::Filled => return Ok(Some(Got::Filled(Box::new(row.flow)))),
        State::Expired => return Ok(Some(Got::Expired)),
        State::Unsubmitted if row.unread.is_none() && row.flow.kept(gl::KEEP_CANCEL_ASKED).is_none() => {
            if let Err(e) = again(&row) {
                if token(&e) == gl::E_GL_REFUSED {
                    return Ok(Some(Got::Refused(Box::new(e))));
                }
            }
        }
        _ => {}
    }
    Ok(None)
}

#[cfg(feature = "net")]
pub fn turn_on(k: &Keep<'_>, wires: Wires<'_>, s: &eravon_vault::session::Session, me: &str, id: &str, now: u64, still: &dyn Fn() -> bool) -> CR<Option<Got>> {
    let flags = no_flags()?;
    let mut look = || fl::look_id(k.data, me, wires, &fl::ask_circle, now, id).map_err(|(n, d)| p9(&n, d));
    let mut again = |row: &fl::Row| gl::next_out(k, wires, s, me, me, row, &flags, now, still).map(|_| ());
    let got = turn(&mut look, &mut again, still)?;
    if matches!(got, Some(Got::Expired | Got::Refused(_))) {
        done(k.data, me, id)?;
    }
    Ok(got)
}

#[cfg(feature = "net")]
pub fn left(data: &str, me: &str, kinds: &[&str]) -> CR<Vec<Flow>> {
    Ok(fl::read(data, me).map_err(|(n, d)| p9(&n, d))?.into_iter().filter(|f| f.kept(KEEP_FOR).is_some_and(|x| kinds.contains(&x))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(x: u64) -> U256 {
        U256::from_u64(x)
    }

    fn market(fee: u64, least_sell: u64) -> impl FnMut(&U256) -> CR<Offer> {
        move |sell| {
            let s = sell.0[0];
            if s <= least_sell {
                return Err(p9(gl::E_GL_REFUSED, format!("{TOO_SMALL}: too small")));
            }
            let least = u(s.saturating_sub(fee)).mul_wide(&u(333_000_000)).narrow().unwrap_or(U256::ZERO);
            Ok(Offer { chain: 8453, sell: *sell, buy: least, least, fee: u(fee), cap: u(fee * 3), valid_to: 9 })
        }
    }

    #[test]
    fn the_usdc_sold_covers_the_eth_asked_for_and_not_much_more() {
        let want = u(333_000_000).mul_wide(&u(1_000_000)).narrow().unwrap_or(U256::ZERO);
        for first in [100_000, 400_000, 1_300_000, 90_000_000] {
            let o = sized(u(first), &want, &mut market(310_000, 310_000)).expect("a size");
            assert!(!over(&want, &o.least), "victim: a buyer whose swap brings less ETH than the card asked for (from {first})");
            assert!(o.sell.0[0] <= 1_310_000 * 102 / 100 + 2, "victim: a buyer who gives up far more USDC than the step needs: {} from {first}", o.sell.0[0]);
        }
    }

    #[test]
    fn an_amount_the_service_does_not_take_is_said_with_one_it_does() {
        let want = u(333_000_000);
        let e = sized(u(400_000), &want, &mut market(310_000, 350_000)).expect_err("too small to be taken");
        assert_eq!(token(&e), E_AHEAD_SMALL);
        let seen = small_of(&e.detail()).expect("victim: a buyer told it is too small without what is enough");
        assert!(over(&seen, &want));
    }

    #[test]
    fn the_default_is_twice_the_whole_way_and_never_under_what_this_step_needs() {
        assert_eq!(wanted(&u(10), 1_000, &u(500), &u(1)), u(21_000));
        assert_eq!(wanted(&u(10), 1_000, &u(500), &u(90_000)), u(90_000), "victim: a buyer whose swap fills and still cannot pay");
    }

    #[test]
    fn the_order_never_promises_less_than_the_card_did() {
        let a = Ahead { least: u(100), errand: Some(Errand { kind: "pay".into(), body: String::new() }) };
        let o = |buy: u64, least: u64| Offer { chain: 1, sell: u(5), buy: u(buy), least: u(least), fee: u(1), cap: u(3), valid_to: 9 };
        assert_eq!(a.stands(o(101, 99)).map(|x| x.least).ok(), Some(u(100)), "victim: a buyer stopped at every breath of the price");
        assert_eq!(a.stands(o(120, 119)).map(|x| x.least).ok(), Some(u(119)));
        assert_eq!(a.stands(o(99, 98)).map_err(|e| token(&e).to_string()).err().as_deref(), Some(E_AHEAD_MOVED));
    }

    #[test]
    fn a_share_is_exact_past_sixty_four_bits() {
        let big = u(u64::MAX).mul_wide(&u(u64::MAX)).narrow().unwrap_or(U256::ZERO);
        assert_eq!(scaled(&big, &u(7), &u(7)), big);
        assert_eq!(scaled(&u(10), &u(10), &u(3)), u(33));
        assert_eq!(scaled(&u(10), &u(10), &U256::ZERO), U256::MAX);
    }

    fn row(state: State) -> fl::Row {
        fl::Row { state, ..fl::Row::default() }
    }

    #[test]
    fn waiting_ends_on_a_fill_a_lapse_a_refusal_or_a_lock_and_sends_the_same_order_again() {
        let run = |states: Vec<Option<State>>, says: Option<&'static str>, stop_at: usize| {
            let (mut n, mut sent) = (0, 0);
            let looks = std::cell::Cell::new(0);
            let got = loop {
                let end = turn(
                    &mut || {
                        let r = states.get(n).cloned().flatten().map(row);
                        n += 1;
                        looks.set(n);
                        Ok(r)
                    },
                    &mut |_| {
                        sent += 1;
                        says.map_or(Ok(()), |t| Err(p9(t, "x")))
                    },
                    &|| looks.get() < stop_at,
                )
                .expect("a look");
                if let Some(g) = end {
                    break g;
                }
            };
            (got, sent)
        };
        assert!(matches!(run(vec![Some(State::Unsubmitted), Some(State::Open), Some(State::Filled)], None, 9), (Got::Filled(_), 1)));
        assert!(matches!(run(vec![Some(State::Unsubmitted), Some(State::Unsubmitted), Some(State::Filled)], Some(gl::E_GL_DOWN), 9), (Got::Filled(_), 2)), "victim: a buyer whose order was signed while the service was down and never went out");
        assert!(matches!(run(vec![Some(State::Unsubmitted)], Some(gl::E_GL_REFUSED), 9), (Got::Refused(_), 1)));
        assert!(matches!(run(vec![Some(State::Open), Some(State::Expired)], None, 9), (Got::Expired, 0)));
        assert!(matches!(run(vec![Some(State::Open), None], None, 9), (Got::Expired, 0)));
        assert!(matches!(run(vec![Some(State::Open), Some(State::Open), Some(State::Filled)], None, 1), (Got::Stopped, 0)), "a locked app stops here and goes on from the record");
    }
}
