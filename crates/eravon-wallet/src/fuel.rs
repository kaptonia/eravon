use std::cmp::Ordering;

use eravon_cli::deskops::said::Said;
use eravon_literals::constants as k7;
use eravon_terms::u256::U256;

use crate::ahead as wa;
use crate::gasless::{self as gl, Offer};

fn bad(f: crate::fault::Fault) -> Said {
    Said::bad(&f.token, f.detail)
}

pub const E_AHEAD_UNDER: &str = "E_AHEAD_UNDER";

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

pub fn over(a: &U256, b: &U256) -> bool {
    a.cmp_u(b) == Ordering::Greater
}

pub fn less(a: &U256, b: &U256) -> U256 {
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

pub fn wei_of(text: &str) -> Result<U256, Said> {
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
    let bad = |e: eravon_cli::fault::Fault| bad(crate::fault::lift(e));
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

pub fn rounded(want: &U256) -> U256 {
    let text = want.to_dec();
    if text.len() <= 3 {
        return *want;
    }
    let step = U256::from_dec(&format!("1{}", "0".repeat(text.len() - 2))).unwrap_or(U256::ONE);
    let cut = U256::from_dec(&format!("{}{}", &text[..2], "0".repeat(text.len() - 2))).unwrap_or(*want);
    if over(want, &cut) { cut.overflowing_add(&step).0 } else { cut }
}

pub fn spendable(have: &U256, held: &U256) -> U256 {
    let (left, under) = have.overflowing_sub(held);
    if under { U256::ZERO } else { left }
}
