use std::cmp::Ordering;

use eravon_literals::constants as k7;
use eravon_literals::json::Out;
use eravon_terms::u256::U256;
use eravon_wallet::ahead as wa;
use eravon_wallet::gasless::{self as gl, Offer};

use crate::house::i18n::{filln_in, get, Key, Lang};
use crate::house::seller::Said;

pub trait Swaps {
    fn begin(&self, f: &Fuel, kind: &str, body: Out) -> Result<String, Said>;
    fn turn(&self, id: &str) -> Result<bool, Said>;
    fn nap(&self);
    fn hand(&self, id: &str) -> Result<bool, Said>;
    fn done(&self, id: &str);
}

impl Swaps for Ctx<'_> {
    fn begin(&self, f: &Fuel, kind: &str, body: Out) -> Result<String, Said> {
        let held = crate::house::swap::held_on(self.data, self.me, f.chain, gl::usdc_on(f.chain), kind != FOR_PAY)?;
        begin(self, f, held, kind, body)
    }

    fn turn(&self, id: &str) -> Result<bool, Said> {
        turn(self, id)
    }

    fn nap(&self) {
        nap();
    }

    fn hand(&self, id: &str) -> Result<bool, Said> {
        wa::hand_over(self.data, self.me, id).map_err(bad)
    }

    fn done(&self, id: &str) {
        let _ = wa::done(self.data, self.me, id);
    }
}

pub const FOR_PAY: &str = "pay";
pub const FOR_POST: &str = "post";
pub const FOR_RESTOCK: &str = "restock";
pub const FOR_REVOKE: &str = "revoke";
pub const FOR_RELIST: &str = "relist";
pub const SELLER: [&str; 4] = [FOR_POST, FOR_RESTOCK, FOR_REVOKE, FOR_RELIST];

pub const E_AHEAD_UNDER: &str = "E_AHEAD_UNDER";
const USDC_UNITS: u64 = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct Fuel {
    pub chain: u64,
    pub on: bool,
    pub typed: Option<String>,
    pub need: U256,
    pub have: U256,
    pub path: U256,
    pub want: U256,
    pub goods: U256,
    pub usdc: U256,
    pub deposit: Option<U256>,
    pub got: Result<Offer, Said>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub chain: u64,
    pub need: U256,
    pub have: U256,
    pub path: U256,
    pub goods: U256,
    pub deposit: Option<U256>,
}

fn over(a: &U256, b: &U256) -> bool {
    a.cmp_u(b) == Ordering::Greater
}

fn less(a: &U256, b: &U256) -> U256 {
    if over(a, b) { a.overflowing_sub(b).0 } else { U256::ZERO }
}

impl Need {
    pub fn short(&self) -> bool {
        over(&self.need, &self.have)
    }

    pub fn floor(&self) -> U256 {
        less(&self.need, &self.have)
    }
}

impl Fuel {
    pub fn supported(&self) -> bool {
        gl::usdc_on(self.chain).is_some()
    }

    pub fn floor(&self) -> U256 {
        less(&self.need, &self.have)
    }

    pub fn total(&self) -> Option<U256> {
        self.got.as_ref().ok().map(|o| self.goods.overflowing_add(&o.sell).0)
    }

    pub fn gap(&self) -> Option<U256> {
        self.total().filter(|t| over(t, &self.usdc)).map(|t| less(&t, &self.usdc))
    }

    pub fn deposit_left(&self) -> bool {
        matches!((&self.deposit, self.total()), (Some(d), Some(t)) if over(d, &less(&self.usdc, &t)))
    }

    pub fn ready(&self) -> bool {
        self.on && self.got.is_ok() && self.gap().is_none()
    }

    pub fn stops(&self) -> bool {
        self.on && !self.ready()
    }
}

fn wei_of(text: &str) -> Result<U256, Said> {
    let raw = eravon_literals::units::units_of(text.trim(), k7::NATIVE_DECIMALS).map_err(|e| Said::bad(eravon_cli::former::AMOUNT, e))?;
    U256::from_dec(&raw).ok_or_else(|| Said::bad(eravon_cli::former::AMOUNT, text.to_string()))
}

pub fn unread(n: &Need, typed: Option<&str>, on: bool, why: Said) -> Fuel {
    let floor = n.floor();
    Fuel { chain: n.chain, on, typed: typed.map(str::to_string), need: n.need, have: n.have, path: n.path, want: rounded(if over(&n.floor(), &n.path) { &floor } else { &n.path }), goods: n.goods, usdc: U256::ZERO, deposit: n.deposit, got: Err(why) }
}

pub fn read(w: &eravon_cli::shared::Wire, me: &str, n: &Need, held: &U256, typed: Option<&str>, on: bool) -> Fuel {
    let mut f = unread(n, typed, on, Said::bad(gl::E_GL_CHAIN, String::new()));
    let Some(usdc) = gl::usdc_on(n.chain) else {
        f.on = false;
        return f;
    };
    let bad = |e: eravon_cli::fault::Fault| crate::house::wallet::bad(eravon_wallet::fault::lift(e));
    f.got = (|| {
        let have = U256::from_be(&eravon_standard::chain::erc20_balance(&w.t, &w.table, usdc, me).map_err(|e| Said::bad(&e.name(), e.detail()))?.value);
        f.usdc = less(&have, held);
        if let Some(t) = typed {
            f.want = wei_of(t)?;
        }
        if over(&n.floor(), &f.want) || f.want.is_zero() {
            return Err(Said::bad(E_AHEAD_UNDER, n.floor().to_dec()));
        }
        wa::offer_for(w, me, &f.want, k7::SLIPPAGE_DEFAULT_BPS).map_err(bad)
    })();
    f
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub chain: u64,
    pub on: bool,
    pub supported: bool,
    pub cell: String,
    pub rows: Vec<Line>,
    pub notes: Vec<String>,
    pub why: Option<String>,
}

fn eth(lang: Lang, chain: u64, wei: &U256) -> String {
    crate::house::coin::native_shown(chain, lang, &wei.to_dec())
}

fn usdc(lang: Lang, chain: u64, raw: &U256) -> String {
    let coin = gl::usdc_on(chain).unwrap_or_default();
    crate::house::coin::amount(chain, lang, &raw.to_dec(), Some(USDC_UNITS), coin, crate::house::coin::Form::Full)
}

pub fn why_of(f: &Fuel, lang: Lang) -> Option<String> {
    if !f.supported() {
        return Some(filln_in(lang, Key::AheadNoChain, &[&crate::house::coin::chain_name_in(lang, f.chain, None)]));
    }
    if !f.on {
        return None;
    }
    match &f.got {
        Err(e) if e.name == E_AHEAD_UNDER => Some(filln_in(lang, Key::AheadUnder, &[&eth(lang, f.chain, &f.floor())])),
        Err(e) if e.name == wa::E_AHEAD_SMALL => Some(filln_in(lang, Key::AheadSmall, &[&eth(lang, f.chain, &wa::small_of(&e.detail).unwrap_or(U256::ZERO))])),
        Err(e) => Some(crate::house::refusal::line(lang, &e.name, &e.detail)),
        Ok(_) => f.gap().map(|g| filln_in(lang, Key::AheadGap, &[&usdc(lang, f.chain, &g)])),
    }
}

pub fn view(f: &Fuel, buyer: bool, lang: Lang) -> View {
    let t = |k: Key| get(lang, k).0;
    let mut rows = Vec::new();
    let mut notes = Vec::new();
    if let (true, Ok(o)) = (f.on, &f.got) {
        rows.push(Line { label: t(Key::AheadSell), value: usdc(lang, f.chain, &o.sell) });
        rows.push(Line { label: t(Key::GlServiceFee), value: usdc(lang, f.chain, &o.fee) });
        rows.push(Line { label: t(Key::WlMinGet), value: eth(lang, f.chain, &o.least) });
        if !f.goods.is_zero() {
            rows.push(Line { label: t(Key::AheadTotal), value: usdc(lang, f.chain, &f.total().unwrap_or(U256::ZERO)) });
        }
    }
    if f.on && f.supported() {
        if !buyer && f.deposit_left() {
            notes.push(t(Key::AheadDepositLeft));
        }
    }
    let cell = f.typed.clone().unwrap_or_else(|| eravon_literals::units::units_text(&f.want.to_dec(), k7::NATIVE_DECIMALS, false));
    View { chain: f.chain, on: f.on, supported: f.supported(), cell, rows, notes, why: why_of(f, lang) }
}

pub fn common_notes(buyer: bool, lang: Lang) -> [String; 2] {
    [if buyer { Key::AheadLaterBuyer } else { Key::AheadLaterSeller }, Key::GlSay].map(|k| get(lang, k).0)
}

pub fn rounded(want: &U256) -> U256 {
    let text = want.to_dec();
    if text.len() <= 3 {
        return *want;
    }
    let step = U256::from_dec(&format!("1{}", "0".repeat(text.len() - 2))).unwrap_or(U256::ONE);
    let cut = U256::from_dec(&format!("{}{}", &text[..2], "0".repeat(text.len() - 2))).unwrap_or(*want);
    if over(want, &cut) { cut.overflowing_add(&step).0 } else { cut }
}

impl View {
    pub fn out(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        Out::O(vec![
            ("cell", s(&self.cell)),
            ("chain", Out::N(self.chain)),
            ("notes", Out::A(self.notes.iter().map(|x| s(x)).collect())),
            ("on", Out::B(self.on)),
            ("rows", Out::A(self.rows.iter().map(|r| Out::O(vec![("label", s(&r.label)), ("value", s(&r.value))])).collect())),
            ("supported", Out::B(self.supported)),
            ("why", self.why.as_deref().map_or(Out::Null, s)),
        ])
    }
}

pub const STAGE_NONE: u64 = 0;
pub const STAGE_SWAP: u64 = 1;
pub const STAGE_SWAPPED: u64 = 2;

pub const fn stage_word(stage: u64, buyer: bool) -> Option<Key> {
    match (stage, buyer) {
        (STAGE_SWAP, _) => Some(Key::AheadSwapping),
        (STAGE_SWAPPED, true) => Some(Key::AheadPaying),
        (STAGE_SWAPPED, false) => Some(Key::AheadPosting),
        _ => None,
    }
}

pub fn step_word(stage: u64) -> Key {
    if stage == STAGE_SWAPPED { Key::AheadGoing } else { Key::AheadSwapping }
}

pub struct Ctx<'a> {
    pub s: &'a eravon_vault::session::Session,
    pub data: &'a str,
    pub me: &'a str,
    pub still: &'a dyn Fn() -> bool,
}

impl Ctx<'_> {
    fn keep(&self) -> eravon_wallet::tx::Keep<'_> {
        eravon_wallet::tx::Keep { data: self.data, writer: crate::house::seam::WRITER, owner: self.me }
    }
}

fn bad(e: eravon_cli::fault::Fault) -> Said {
    crate::house::wallet::bad(eravon_wallet::fault::lift(e))
}

pub fn begin(c: &Ctx<'_>, f: &Fuel, held: U256, kind: &str, body: Out) -> Result<String, Said> {
    let body = String::from_utf8(eravon_literals::json::write(&body)).unwrap_or_default();
    begin_for(c, f, held, Some(wa::Errand { kind: kind.to_string(), body }))
}

pub fn begin_for(c: &Ctx<'_>, f: &Fuel, held: U256, errand: Option<wa::Errand>) -> Result<String, Said> {
    let o = f.got.clone()?;
    let w = crate::house::orders::wire_on(c.data, c.me, f.chain)?;
    let go = wa::Go { sell: o.sell, slippage: k7::SLIPPAGE_DEFAULT_BPS, held: held.overflowing_add(&f.goods).0, ahead: wa::Ahead { least: o.least, errand } };
    wa::begin(&c.keep(), &w, c.s, c.me, &go, crate::house::desk::wall_now(), c.still).map_err(bad)
}

pub fn wall() -> u64 {
    crate::house::desk::wall_now()
}

pub fn nap() {
    eravon_chain::action::after_a_beat(std::time::Duration::from_secs(wa::LOOK_SECS), || ());
}

pub fn turn(c: &Ctx<'_>, id: &str) -> Result<bool, Said> {
    let wires = crate::house::flows::wires(c.data.to_string(), c.me.to_string());
    match wa::turn_on(&c.keep(), &wires, c.s, c.me, id, crate::house::desk::wall_now(), c.still).map_err(bad)? {
        None => Ok(false),
        Some(wa::Got::Filled(_)) => {
            eravon_chain::action::new_head();
            Ok(true)
        }
        Some(wa::Got::Expired) => Err(Said::bad(wa::E_AHEAD_EXPIRED, String::new())),
        Some(wa::Got::Stopped) => Err(Said::bad(wa::E_AHEAD_STOPPED, String::new())),
        Some(wa::Got::Refused(e)) => Err(bad(*e)),
    }
}

pub fn link_of(f: &eravon_store::settings::Flow) -> String {
    wa::errand_of(f).and_then(|e| eravon_literals::json::read_raw(e.body.as_bytes()).ok()).and_then(|v| v.get("link").and_then(eravon_literals::json::Raw::as_str).map(str::to_string)).unwrap_or_default()
}

pub fn owed_for(data: &str, me: &str, link: &str) -> Option<String> {
    wa::left(data, me, &[FOR_PAY]).ok()?.into_iter().find(|f| !wa::handed(f) && link_of(f) == link).map(|f| f.id)
}

pub fn waiting(data: &str, flows: Option<&crate::house::flows::Flows>, me: &str, kinds: &[&str]) -> Vec<(eravon_store::settings::Flow, eravon_wallet::flows::State)> {
    use eravon_wallet::flows::State;
    let Some(flows) = flows else { return Vec::new() };
    let seen: Vec<(&str, State)> = flows.mine(me).iter().filter(|r| matches!(r.state, State::Filled | State::Open | State::Unsubmitted | State::Unconfirmed | State::Expired)).map(|r| (r.flow.id.as_str(), r.state.clone())).collect();
    if seen.is_empty() {
        return Vec::new();
    }
    let left = wa::left(data, me, kinds).unwrap_or_default();
    seen.into_iter().filter_map(|(id, state)| left.iter().find(|f| f.id == id).map(|f| (f.clone(), state))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(x: u64) -> U256 {
        U256::from_u64(x)
    }

    fn fuel(chain: u64, goods: u64, usdc: u64, sell: u64) -> Fuel {
        let o = Offer { chain, sell: u(sell), buy: u(3_000_000_000_000), least: u(2_900_000_000_000), fee: u(310_000), cap: u(930_000), valid_to: 9 };
        Fuel { chain, on: true, typed: None, need: u(2_000_000_000_000), have: u(0), path: u(2_900_000_000_000), want: u(2_900_000_000_000), goods: u(goods), usdc: u(usdc), deposit: None, got: Ok(o) }
    }

    #[test]
    fn a_wallet_that_covers_the_goods_but_not_the_swap_as_well_stops_the_card_and_names_the_gap() {
        let f = fuel(8453, 10_000_000, 10_200_000, 1_000_000);
        assert_eq!(f.gap(), Some(u(800_000)), "victim: a buyer whose USDC is swapped away and who then cannot pay for the goods");
        assert!(f.stops() && !f.ready());
        assert!(view(&f, true, Lang::En).why.is_some_and(|w| w.contains("0.8")));
        let f = fuel(8453, 10_000_000, 11_000_000, 1_000_000);
        assert!(f.ready() && f.gap().is_none());
    }

    #[test]
    fn the_card_says_what_goes_for_fees_the_service_fee_the_least_eth_and_the_total() {
        let v = view(&fuel(8453, 10_000_000, 20_000_000, 1_000_000), true, Lang::En);
        let all: Vec<&str> = v.rows.iter().map(|r| r.value.as_str()).collect();
        assert_eq!(v.rows.len(), 4, "{all:?}");
        assert!(all[0].contains('1') && all[1].contains("0.31") && all[3].contains("11"), "victim: a buyer who presses without seeing the most that can leave the wallet: {all:?}");
        let seller = view(&fuel(1, 0, 20_000_000, 1_000_000), false, Lang::En);
        assert_eq!(seller.rows.len(), 3, "nothing is bought: no total to add up");
    }

    #[test]
    fn a_chain_the_service_does_not_trade_on_is_said_and_offers_no_switch() {
        let f = Fuel { on: false, got: Err(Said::bad(gl::E_GL_CHAIN, String::new())), ..fuel(10, 1, 1, 1) };
        let v = view(&f, true, Lang::En);
        assert!(!v.supported && v.why.is_some() && !f.stops(), "the usual payment still goes on and says what is short");
    }

    #[test]
    fn a_seller_left_without_a_deposit_is_told_and_may_go_on() {
        let f = Fuel { deposit: Some(u(5_000_000)), ..fuel(8453, 0, 5_500_000, 1_000_000) };
        assert!(f.deposit_left() && f.ready());
        assert_eq!(view(&f, false, Lang::En).notes.len(), 1);
        let f = Fuel { deposit: Some(u(4_000_000)), ..fuel(8453, 0, 5_500_000, 1_000_000) };
        assert!(!f.deposit_left());
    }

    #[test]
    fn the_amount_in_the_cell_is_short_and_never_under_what_was_worked_out() {
        assert_eq!(rounded(&u(2_345_678)), u(2_400_000));
        assert_eq!(rounded(&u(2_300_000)), u(2_300_000));
        assert_eq!(rounded(&u(99_000_001)), u(100_000_000));
        assert_eq!(rounded(&u(7)), u(7));
    }
}
