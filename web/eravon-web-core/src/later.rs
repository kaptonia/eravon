use crate::asked::Want;
use crate::fmt::{code, native, Coin};
use crate::fuel::{said_of, Came, For};
use crate::safe::{opened, sealed, Lack};
use crate::say::{num_of, obj, str_of, text};
use crate::shelf::Change;
use crate::web::{Args, Go, How, Reply, Trouble, Web};
use eravon_buyer::page::check::On;
use eravon_literals::constants as k7;
use eravon_literals::json::{read_raw, write, Out};
use eravon_terms::u256::U256;
use eravon_wallet::ahead as wa;
use eravon_wallet::fuel::rounded;
use eravon_wallet::gasless as gl;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

pub const LATER: &str = "later/";
const LOOK_MS: u64 = 15_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    Due,
    Swap,
    Left,
    Ok,
    Off,
}

impl Stand {
    fn word(self) -> &'static str {
        match self {
            Stand::Due => "due",
            Stand::Swap => "swap",
            Stand::Left => "left",
            Stand::Ok => "ok",
            Stand::Off => "off",
        }
    }

    fn of(w: &str) -> Option<Stand> {
        [Stand::Due, Stand::Swap, Stand::Left, Stand::Ok, Stand::Off].into_iter().find(|s| s.word() == w)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub sell: U256,
    pub want: U256,
    pub least: U256,
    pub base: U256,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Later {
    pub chain: u64,
    pub sell: U256,
    pub want: U256,
    pub least: U256,
    pub base: U256,
    pub stand: Stand,
    pub got: String,
    pub why: String,
}

impl Later {
    pub fn of(chain: u64, o: &Offered) -> Later {
        Later { chain, sell: o.sell, want: o.want, least: o.least, base: o.base, stand: Stand::Due, got: String::new(), why: String::new() }
    }

    fn bytes(&self) -> Vec<u8> {
        let n = |x: &U256| text(x.to_dec());
        write(&obj(vec![("base", n(&self.base)), ("chain", Out::N(self.chain)), ("got", text(self.got.clone())), ("least", n(&self.least)), ("sell", n(&self.sell)), ("stand", text(self.stand.word())), ("v", Out::N(1)), ("want", n(&self.want)), ("why", text(self.why.clone()))]))
    }

    fn read(b: &[u8]) -> Option<Later> {
        let v = read_raw(b).ok()?;
        let n = |k: &str| U256::from_dec(&str_of(&v, k)?);
        Some(Later { chain: num_of(&v, "chain")?, sell: n("sell")?, want: n("want")?, least: n("least")?, base: n("base")?, stand: Stand::of(&str_of(&v, "stand")?)?, got: str_of(&v, "got")?, why: str_of(&v, "why")? })
    }

    fn there(&self, have: &U256) -> bool {
        let (need, over) = self.base.overflowing_add(&self.sell);
        !over && have.cmp_u(&need) != Ordering::Less
    }
}

#[derive(Default)]
pub struct Laters {
    job: BTreeMap<String, u64>,
    busy: BTreeSet<String>,
    at_ms: u64,
}

pub fn offers(on: &On, me: &str, orders: u64, gas: Option<&U256>) -> Option<Offered> {
    let w = on.wire();
    let usdc = gl::usdc_on(on.table.on)?;
    let have = U256::from_dec(&eravon_buyer::page::orders::native(on, me).ok()?)?;
    let want = match gas.filter(|g| !g.is_zero()) {
        Some(g) => *g,
        None => rounded(&wa::wanted(&wa::price_on(&w).ok()?, wa::LATER_GAS.saturating_mul(orders.max(1)), &U256::ZERO, &U256::ZERO)),
    };
    if want.is_zero() || have.cmp_u(&want) != Ordering::Less {
        return None;
    }
    let base = U256::from_be(&eravon_standard::chain::erc20_balance(&w.t, &w.table, usdc, me).ok()?.value);
    let ask = |want: &U256| wa::offer_for(&w, me, want, k7::SLIPPAGE_DEFAULT_BPS).map_err(|f| said_of(&f));
    let (want, o) = match ask(&want) {
        Ok(o) => (want, o),
        Err(s) if s.name == wa::E_AHEAD_SMALL => {
            let least = wa::small_of(&s.detail)?;
            (least, ask(&least).ok()?)
        }
        Err(_) => return None,
    };
    Some(Offered { sell: o.sell, want, least: o.least, base })
}

impl Web {
    pub(crate) fn quotes_later(&mut self, key: &str) {
        let (Some(me), Some(c)) = (self.address(), self.checkouts.get(key)) else { return };
        let (chain, n, gas) = (c.asked.p.chain_id, c.orders_now(), c.gas);
        if let Some(j) = c.fuel_job {
            self.drop_job(j);
        }
        let Some(on) = self.on(chain).filter(|_| gl::usdc_on(chain).is_some() && self.trading()) else { return };
        let k = key.to_string();
        let job = self.read(move || offers(&on, &me, n, gas.as_ref()), move |w, said| {
            if let Some(c) = w.checkouts.get_mut(&k) {
                (c.fuel_job, c.fuel) = (None, said.flatten());
            }
        });
        if let Some(c) = self.checkouts.get_mut(key) {
            (c.fuel_job, c.fuel) = (Some(job), None);
        }
    }

    pub(crate) fn later_of(&self, id: &str) -> Option<Later> {
        let key = format!("{LATER}{id}");
        Later::read(&opened(&self.open.as_ref()?.master, self.shelf.get(&key)?, &key)?)
    }

    pub(crate) fn later_change(&self, id: &str, x: &Later) -> Result<Change, Lack> {
        let key = format!("{LATER}{id}");
        let master = self.open.as_ref().map(|o| o.master.clone()).ok_or(Lack::Memory)?;
        Ok((key.clone(), Some(sealed(&self.host, &master, &x.bytes(), &key)?)))
    }

    fn laters(&self) -> Vec<(String, Later)> {
        self.shelf.under(LATER).map(str::to_string).filter_map(|id| Some((id.clone(), self.later_of(&id)?))).collect()
    }

    pub(crate) fn lead_of(&self, id: &str) -> String {
        self.lot_of(id).into_iter().next().unwrap_or_else(|| id.to_string())
    }

    pub(crate) fn later_here(&self, id: &str) -> Option<(String, Later)> {
        let lead = self.lead_of(id);
        self.later_of(&lead).filter(|x| x.stand != Stand::Off).map(|x| (lead, x))
    }

    pub(crate) fn later_want(&self, id: &str) -> Option<Want> {
        let (lead, x) = self.later_here(id).filter(|(_, x)| x.stand == Stand::Due)?;
        Some(Want { name: format!("later-{lead}"), token: gl::usdc_on(x.chain)?.to_string(), to: self.address()?.to_ascii_lowercase(), amount: x.sell })
    }

    fn later_becomes(&mut self, id: &str, change: impl FnOnce(&mut Later)) {
        let Some(mut x) = self.later_of(id) else { return };
        change(&mut x);
        if let Ok(c) = self.later_change(id, &x) {
            self.later(vec![c], |_, _| {});
        }
    }

    pub(crate) fn later_next(&self) -> Option<u64> {
        if self.open.is_none() {
            return None;
        }
        let due = self.laters().into_iter().any(|(id, x)| x.stand == Stand::Due && !self.runs(self.laters.job.get(&id).copied()));
        due.then(|| self.laters.at_ms + LOOK_MS)
    }

    pub(crate) fn later_looks(&mut self) {
        if !self.later_next().is_some_and(|t| t <= self.now_ms) {
            return;
        }
        self.laters.at_ms = self.now_ms;
        let Some(me) = self.address() else { return };
        for (id, x) in self.laters().into_iter().filter(|(_, x)| x.stand == Stand::Due) {
            if self.runs(self.laters.job.get(&id).copied()) {
                continue;
            }
            let (Some(on), Some(usdc)) = (self.on(x.chain), gl::usdc_on(x.chain)) else { continue };
            let (who, slot) = (me.clone(), id.clone());
            let job = self.read(
                move || {
                    let w = on.wire();
                    eravon_standard::chain::erc20_balance(&w.t, &w.table, usdc, &who).ok().map(|r| U256::from_be(&r.value))
                },
                move |w, said| {
                    w.laters.job.remove(&slot);
                    if said.flatten().is_some_and(|have| w.later_of(&slot).is_some_and(|x| x.stand == Stand::Due && x.there(&have))) {
                        w.swaps_later(&slot, false);
                    }
                },
            );
            self.laters.job.insert(id, job);
        }
    }

    pub(crate) fn swaps_later(&mut self, id: &str, anew: bool) {
        let Some(mut x) = self.later_of(id).filter(|x| matches!(x.stand, Stand::Due | Stand::Left)) else { return };
        let Some(on) = self.on(x.chain) else { return };
        if self.swaps().iter().any(|s| s.flow.from == x.chain) || !self.laters.busy.insert(id.to_string()) {
            return;
        }
        let (slot, least) = (id.to_string(), if anew { U256::ZERO } else { x.least });
        (x.stand, x.why) = (Stand::Swap, String::new());
        let Ok(mark) = self.later_change(id, &x) else {
            self.laters.busy.remove(id);
            return;
        };
        let Some(me) = self.address() else { return };
        self.swaps_from(on, &me, x.sell, least, For::Later(id.to_string()), vec![mark, Web::forgets_ask(&format!("later-{id}"))], move |w, said| {
            w.laters.busy.remove(&slot);
            if let Err(s) = said {
                if s.name == "E_SWAP_IN_FLIGHT" {
                    return;
                }
                w.later_becomes(&slot, |x| (x.stand, x.why) = (Stand::Left, s.name.clone()));
            }
        });
    }

    pub(crate) fn later_ends(&self, id: &str, came: &Came) -> Option<Change> {
        let mut x = self.later_of(id)?;
        (x.stand, x.got, x.why) = match came {
            Came::Filled(eth) => (Stand::Ok, eth.clone(), String::new()),
            Came::Expired => (Stand::Left, String::new(), wa::E_AHEAD_EXPIRED.to_string()),
            Came::Refused(s) => (Stand::Left, String::new(), s.name.clone()),
        };
        self.later_change(id, &x).ok()
    }

    pub(crate) fn later_out(&self, id: &str) -> Out {
        let Some((lead, x)) = self.later_here(id) else { return Out::Null };
        let Some((me, usdc)) = self.address().zip(gl::usdc_on(x.chain)) else { return Out::Null };
        let coin = Coin { chain: x.chain, token: usdc, decimals: Some(6), lang: self.lang };
        let uri = eravon_standard::call::erc20_transfer(usdc, &me, &x.sell.to_be()).map(|c| eravon_buyer::deskops::buyerpage::wallet_uri(x.chain, &c.to, &c.data, "0")).unwrap_or_default();
        let eth = if x.stand == Stand::Ok { x.got.clone() } else { x.want.to_dec() };
        obj(vec![
            ("address", text(me)),
            ("asked", text(self.asked_word(&format!("later-{lead}")))),
            ("code", code(&uri)),
            ("eth", text(native(&eth, x.chain, self.lang))),
            ("state", text(x.stand.word())),
            ("uri", text(uri)),
            ("usdc", text(coin.shown(&x.sell.to_dec()))),
        ])
    }

    pub(crate) fn offered_out(&self) -> Out {
        let Some((c, o)) = self.co().and_then(|c| Some((c, c.fuel.as_ref()?))) else { return Out::Null };
        let chain = c.asked.p.chain_id;
        let coin = Coin { chain, token: gl::usdc_on(chain).unwrap_or_default(), decimals: Some(6), lang: self.lang };
        obj(vec![("eth", text(native(&o.want.to_dec(), chain, self.lang))), ("on", Out::B(c.fuel_on)), ("usdc", text(coin.shown(&o.sell.to_dec())))])
    }

    pub(crate) fn lately(&mut self, here: &str, name: &str) -> Option<Go> {
        let screen = ["pay-arrived", "pay-batch"].into_iter().find(|s| *s == here)?;
        if !["fuel-ask", "fuel-skip", "fuel-retry"].contains(&name) {
            return None;
        }
        let id = self.order_now()?.id.clone();
        let (lead, x) = self.later_here(&id)?;
        let stay = move |w: &mut Web| {
            let sub = w.live_state(screen).unwrap_or("");
            w.go(screen, sub, How::Replace, Args::default())
        };
        match name {
            "fuel-skip" if matches!(x.stand, Stand::Due | Stand::Left) => {
                let off = self.later_change(&lead, &Later { stand: Stand::Off, ..x }).ok()?;
                Some(Go::Save(vec![off], Box::new(move |w, took| {
                    let r = stay(w);
                    Go::Done(if took { r } else { r.trouble(crate::web::unstored()) })
                })))
            }
            "fuel-retry" if x.stand == Stand::Left => {
                self.swaps_later(&lead, true);
                Some(Go::Done(stay(self)))
            }
            "fuel-ask" if x.stand == Stand::Due && self.purse_here() => {
                let Some(want) = self.later_want(&id) else { return Some(Go::Done(Reply::stay().failed())) };
                let on = self.on(x.chain)?;
                self.asks_for(on, vec![want], |_, _| {});
                Some(Go::Done(stay(self)))
            }
            _ => Some(Go::Done(Reply::stay().failed())),
        }
    }

    pub(crate) fn pays_from_purse(&mut self) -> Option<Go> {
        let o = self.order_now()?;
        let (id, token, to, chain) = (o.id.clone(), o.pack.listing.token.clone(), o.pack.instance.clone(), o.pack.chain_id);
        if !self.purse_here() || !self.shows_address() {
            return Some(Go::Done(Reply::stay().failed()));
        }
        let owe = U256::from_dec(&self.owes(&id)?)?;
        let on = self.on(chain)?;
        let mut wants = vec![Want { name: id.clone(), token, to, amount: owe }];
        wants.extend(self.later_want(&id).filter(|w| ["idle", "refused", "chain", "account"].contains(&self.asked_word(&w.name))));
        let slot: std::rc::Rc<std::cell::RefCell<Option<Result<(), Trouble>>>> = Default::default();
        let put = slot.clone();
        self.asks_for(on, wants, move |_, r| *put.borrow_mut() = Some(r));
        Some(Go::Wait(Box::new(move |w| {
            let r = slot.borrow_mut().take()?;
            let sub = w.address_state();
            let to = w.go("pay-address", sub, How::Replace, Args::default());
            Some(Go::Done(match r {
                Ok(()) => to,
                Err(t) => {
                    w.looks(&id, true);
                    to.trouble(t)
                }
            }))
        })))
    }
}

