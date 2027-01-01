use crate::acting::Fees;
use crate::after::{raw, Way};
use crate::fmt::{code, native, Coin};
use crate::orders::Entry;
use crate::own::{own, Own as O};
use crate::safe::{opened, sealed, Lack};
use crate::say::{arr_of, fill, maybe, num_of, obj, say, str_of, text, Word as W};
use crate::shelf::Change;
use crate::web::{Go, How, Web};
use eravon_buyer::deskops::said::Said;
use eravon_buyer::fault::{down_of, Fault, R};
use eravon_buyer::page::check::On;
use eravon_buyer::settings::{Flow, FlowStep};
use eravon_literals::constants as k7;
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_terms::u256::U256;
use eravon_wallet::ahead::{self as wa, Ahead};
use eravon_wallet::flows as fl;
use eravon_wallet::fuel::{self, Fuel, Need};
use eravon_wallet::gasless::{self as gl, page as gp, page::At};

pub const FUEL: &str = "fuel/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum For {
    Act { what: String, place: String },
    Later(String),
    Agent(String),
}

impl For {
    fn out(&self) -> Out {
        match self {
            For::Act { what, place } => obj(vec![("act", text(what.clone())), ("place", text(place.clone()))]),
            For::Later(id) => obj(vec![("order", text(id.clone()))]),
            For::Agent(key) => obj(vec![("agent", text(key.clone()))]),
        }
    }

    fn read(v: &Raw) -> Option<For> {
        if let Some(key) = str_of(v, "agent") {
            return Some(For::Agent(key));
        }
        match str_of(v, "order") {
            Some(id) => Some(For::Later(id)),
            None => Some(For::Act { what: str_of(v, "act")?, place: str_of(v, "place")? }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swap {
    pub flow: Flow,
    pub for_: For,
}

impl Swap {
    fn bytes(&self) -> Vec<u8> {
        let f = &self.flow;
        let s = |x: &str| text(x);
        let state = fl::step(f, gl::STEP_ORDER).map(|s| s.state.clone()).unwrap_or_default();
        write(&obj(vec![
            ("amount", s(&f.amount)),
            ("at", Out::N(f.began)),
            ("chain", Out::N(f.from)),
            ("coin", s(&f.coin)),
            ("for", self.for_.out()),
            ("keep", Out::A(f.keep.iter().map(|(k, v)| Out::A(vec![s(k), s(v)])).collect())),
            ("key", s(&f.key)),
            ("state", s(&state)),
            ("v", Out::N(1)),
        ]))
    }

    fn read(id: &str, b: &[u8]) -> Option<Swap> {
        let v = read_raw(b).ok()?;
        let chain = num_of(&v, "chain")?;
        let keep = arr_of(&v, "keep").iter().map(|p| if let Raw::Arr(a) = p { Some((a.first()?.as_str()?.to_string(), a.get(1)?.as_str()?.to_string())) } else { None }).collect::<Option<Vec<_>>>()?;
        let flow = Flow { id: id.to_string(), kind: k7::FLOW_GASLESS.to_string(), from: chain, to: chain, coin: str_of(&v, "coin")?, amount: str_of(&v, "amount")?, key: str_of(&v, "key")?, steps: vec![FlowStep { step: gl::STEP_ORDER.into(), chain, state: str_of(&v, "state")?, tx: String::new() }], keep, began: num_of(&v, "at")?, ..Flow::default() };
        Some(Swap { flow, for_: For::read(v.get("for")?)? })
    }

    fn placed(&self) -> bool {
        fl::step(&self.flow, gl::STEP_ORDER).is_some_and(|s| s.state == fl::LANDED)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    Filled(String),
    Expired,
    Refused(Said),
}

#[derive(Default)]
pub struct Fuels {
    pub read: Option<Fuel>,
    pub held: Option<U256>,
    pub asked: bool,
    pub cell: Option<String>,
    pub job: Option<u64>,
    pub swapping: bool,
    pub going: bool,
    pub said: Option<Said>,
    pub looks: std::collections::BTreeMap<String, Option<u64>>,
    pub at_ms: u64,
    pub state: std::collections::BTreeMap<String, At>,
}

pub(crate) fn said_of(f: &Fault) -> Said {
    let d = f.detail();
    match f {
        Fault::Down { token, why, .. } => Said::bad(token, why.clone()),
        Fault::Waits { stop, .. } | Fault::Told { stop, .. } => said_of(stop),
        _ => down_of(&d).map_or_else(|| Said::bad(f.name(), d.clone()), |(_, t, w)| Said::bad(t, w)),
    }
}

impl Web {
    pub(crate) fn swaps(&self) -> Vec<Swap> {
        let Some(open) = self.open.as_ref() else { return Vec::new() };
        self.shelf.under(FUEL).filter_map(|n| {
            let name = format!("{FUEL}{n}");
            Swap::read(n, &opened(&open.master, self.shelf.get(&name)?, &name)?)
        }).collect()
    }

    fn swap_change(&self, s: &Swap) -> Result<Change, Lack> {
        let name = format!("{FUEL}{}", s.flow.id);
        let master = self.open.as_ref().map(|o| o.master.clone()).ok_or(Lack::Memory)?;
        Ok((name.clone(), Some(sealed(&self.host, &master, &s.bytes(), &name)?)))
    }

    pub(crate) fn swaps_from(&mut self, on: On, me: &str, sell: U256, least: U256, for_: For, more: Vec<Change>, then: impl FnOnce(&mut Web, Result<(), Said>) + 'static) {
        let me = me.to_string();
        let chain = on.table.on;
        if self.swaps().iter().any(|s| s.flow.from == chain) {
            return then(self, Err(Said::bad("E_SWAP_IN_FLIGHT", "")));
        }
        let Some(key) = self.key_of(&me) else { return then(self, Err(Said::bad("E_VAULT_LOCKED", ""))) };
        let now = self.secs();
        let work = move || -> R<Flow> {
            let ahead = Ahead { least, errand: None };
            let signs = |d: &[u8; 32]| eravon_buyer::shared::sign(&key.bytes(), d);
            gp::signed(&on.wire(), &me, &gp::Order { amount: sell, slippage: k7::SLIPPAGE_DEFAULT_BPS, held: U256::ZERO, ahead: &ahead, now }, &signs)
        };
        self.read(work, move |w, got| match got.unwrap_or_else(|| Err(Fault::Named { name: "E_CHAIN_UNREAD", why: String::new() })) {
            Err(f) => then(w, Err(said_of(&f))),
            Ok(mut flow) => {
                flow.id = flow.id.trim_start_matches("0x").chars().take(40).collect();
                let s = Swap { flow, for_ };
                let change = match w.swap_change(&s) {
                    Ok(c) => c,
                    Err(l) => return then(w, Err(Said::bad(l.code(), l.detail()))),
                };
                let changes = std::iter::once(change).chain(more).collect();
                w.later(changes, move |w, took| {
                    if !took {
                        return then(w, Err(Said::bad("E_WEB_STORE", "")));
                    }
                    w.looks_at_swap(&s.flow.id);
                    then(w, Ok(()));
                });
            }
        });
    }

    fn looks_at_swap(&mut self, id: &str) {
        let Some(s) = self.swaps().into_iter().find(|s| s.flow.id == id) else { return };
        if self.after.fuel.looks.get(id).is_some_and(|j| self.runs(*j)) {
            return;
        }
        let Some(on) = self.on(s.flow.from) else { return };
        let (flow, placed) = (s.flow.clone(), s.placed());
        let job = self.read(move || {
            let w = on.wire();
            let went = if placed { Ok(()) } else { gp::placed(&flow) };
            let mut now = flow.clone();
            if went.is_ok() {
                gp::landed(&mut now);
            }
            (went, gp::stands(&w, &now))
        }, move |w, said| {
            let now_ms = w.now_ms;
            w.after.fuel.looks.insert(s.flow.id.clone(), None);
            w.after.fuel.at_ms = now_ms;
            let Some((went, at)) = said else { return };
            if let Ok(a) = &at {
                w.after.fuel.state.insert(s.flow.id.clone(), a.clone());
            }
            match (went, at) {
                (_, Ok(At::Filled { bought, .. })) => w.swap_over(s, Came::Filled(bought)),
                (Err(f), _) if said_of(&f).name == gl::E_GL_REFUSED => w.swap_over(s, Came::Refused(said_of(&f))),
                (_, Ok(At::Expired)) => w.swap_over(s, Came::Expired),
                (Ok(()), _) if !placed => {
                    let mut s = s;
                    gp::landed(&mut s.flow);
                    if let Ok(c) = w.swap_change(&s) {
                        w.later(vec![c], |_, _| {});
                    }
                }
                _ => {}
            }
        });
        self.after.fuel.looks.insert(id.to_string(), Some(job));
    }

    fn swap_over(&mut self, s: Swap, came: Came) {
        let id = s.flow.id.clone();
        let mut changes = vec![(format!("{FUEL}{id}"), None)];
        if let For::Later(order) = &s.for_ {
            changes.extend(self.later_ends(order, &came));
        }
        self.later(changes, move |w, _| {
            w.after.fuel.looks.remove(&s.flow.id);
            match s.for_ {
                For::Act { what, place } => w.act_fuelled(&what, &place, came),
                For::Agent(_) => w.agent_fuelled(came),
                For::Later(_) => {}
            }
        });
    }

    fn act_fuelled(&mut self, what: &str, place: &str, came: Came) {
        let here = self.after.flow.as_ref().filter(|f| f.key == place && f.what.word() == what).map(|f| f.what);
        let Some(what) = here else { return };
        self.after.fuel.swapping = false;
        match came {
            Came::Filled(_) => {
                self.after.fuel.going = true;
                if let Some(r) = self.goes_after_fuel(what) {
                    self.leads(r);
                }
            }
            Came::Expired => self.after.fuel.said = Some(Said::bad(wa::E_AHEAD_EXPIRED, "")),
            Came::Refused(s) => self.after.fuel.said = Some(s),
        }
    }

    pub(crate) fn fuel_next(&self) -> Option<u64> {
        let waits = self.swaps().into_iter().any(|s| !self.after.fuel.looks.get(&s.flow.id).is_some_and(|j| self.runs(*j)));
        let every = if self.after.fuel.swapping { wa::LOOK_SECS * 1_000 } else { 15_000 };
        waits.then(|| self.after.fuel.at_ms + every)
    }

    pub(crate) fn fuel_looks(&mut self) {
        if !self.fuel_next().is_some_and(|t| t <= self.now_ms) {
            return;
        }
        self.after.fuel.at_ms = self.now_ms;
        for s in self.swaps() {
            self.looks_at_swap(&s.flow.id);
        }
    }

    fn fuel_need(&self) -> Option<(On, Need)> {
        let f = self.after.flow.as_ref()?;
        let on = self.entry_place(&f.key).and_then(|e| self.on(e.chain()))?;
        let x: &Fees = self.look_at(f.what, &f.key)?.fees.as_ref()?.as_ref().ok()?;
        let chain = on.table.on;
        Some((on, Need { chain, need: x.need, have: x.have, path: x.wanted, goods: U256::ZERO, deposit: None }))
    }

    pub(crate) fn fuels_up(&mut self, _place: &str, cell: Option<String>) {
        let quoting = self.after.fuel.asked;
        let (Some((on, need)), Some(me)) = (self.fuel_need(), self.after_me()) else { return };
        if let Some(before) = self.after.fuel.job.take() {
            self.drop_job(before);
        }
        self.after.fuel.cell = cell.clone().or_else(|| self.after.fuel.cell.take());
        let typed = self.after.fuel.cell.clone();
        self.after.fuel.said = None;
        let job = self.read(move || {
            let w = on.wire();
            if quoting {
                return fuel::read(&w, &me, &need, &U256::ZERO, typed.as_deref(), true);
            }
            let mut f = fuel::unread(&need, typed.as_deref(), true, Said::bad("", ""));
            if let Some(usdc) = gl::usdc_on(need.chain) {
                match eravon_standard::chain::erc20_balance(&w.t, &w.table, usdc, &me) {
                    Ok(r) => f.usdc = U256::from_be(&r.value),
                    Err(e) => f.got = Err(Said::bad(&e.name(), e.detail())),
                }
            }
            f
        }, |w, said| {
            w.after.fuel.job = None;
            if let Some(f) = said {
                w.after.fuel.held = Some(f.usdc);
                w.after.fuel.read = Some(f);
            }
        });
        self.after.fuel.job = Some(job);
    }

    pub(crate) fn usdc_sub(&self) -> &'static str {
        let x = &self.after.fuel;
        if x.going {
            return "usdc-going";
        }
        if x.swapping {
            return "usdc-swapping";
        }
        if x.said.is_some() {
            return "usdc-refused";
        }
        if self.runs(x.job) && x.asked {
            return "usdc-quoting";
        }
        match &x.read {
            _ if !x.asked => "usdc",
            None => "usdc-quoting",
            Some(f) => match &f.got {
                Err(s) if s.name == fuel::E_AHEAD_UNDER => "usdc-under",
                Err(s) if s.name == wa::E_AHEAD_SMALL => "usdc-small",
                Err(_) => "usdc-refused",
                Ok(_) if f.gap().is_some() => "usdc-need",
                Ok(_) => "usdc-ready",
            },
        }
    }

    pub(crate) fn fee_usdc_sub(&self) -> &'static str {
        let x = &self.after.fuel;
        let swap = self.swaps().into_iter().next();
        if let Some(s) = &swap {
            return match x.state.get(&s.flow.id) {
                Some(At::Unconfirmed) => "unconfirmed",
                _ if !s.placed() => "unsubmitted",
                _ => "swapping",
            };
        }
        let said = x.said.as_ref().or_else(|| x.read.as_ref().and_then(|f| f.got.as_ref().err()));
        if let Some(s) = said.filter(|s| !s.name.is_empty()) {
            return match s.name.as_str() {
                n if n == fuel::E_AHEAD_UNDER => "under",
                n if n == wa::E_AHEAD_SMALL => "small",
                n if n == gl::E_GL_LOW => "low",
                n if n == gl::E_GL_FEE => "fee-over",
                n if n == gl::E_GL_DOWN => "down",
                n if n == gl::E_GL_REFUSED => "refused",
                n if n == gl::E_GL_CHECK => "check",
                n if n == gl::E_GL_PERMIT => "permit",
                n if n == gl::E_GL_CODE => "code",
                n if n == gl::E_GL_UID => "uid",
                n if n == gl::E_GL_CHAIN => "unsupported",
                n if n == wa::E_AHEAD_MOVED => "moved",
                n if n == wa::E_AHEAD_EXPIRED => "expired",
                n if n == wa::E_AHEAD_LEFT => "left",
                "E_SWAP_IN_FLIGHT" => "in-flight",
                _ => "down",
            };
        }
        match &x.read {
            _ if x.going => "swapped",
            Some(f) if f.got.is_ok() => if f.gap().is_some() { "gap" } else { "ready" },
            _ if x.held.is_some_and(|h| h.is_zero()) => "no-usdc",
            _ => "reading",
        }
    }

    pub(crate) fn fuelling(&mut self, name: &str, args: &Raw, place: &str) -> Option<Go> {
        let stay = |w: &mut Web| {
            let args = w.after_args();
            let sub = w.after_sub("fee-gate");
            Some(Go::Done(w.go("fee-gate", sub, How::Replace, args)))
        };
        match name {
            "fee-usdc-quote" | "tg-gas" => {
                self.after.fuel.asked = true;
                (self.after.fuel.said, self.after.fuel.read) = (None, None);
                self.fuels_up(place, str_of(args, "cell").map(|c| c.trim().to_string()).filter(|c| !c.is_empty()));
                stay(self)
            }
            _ => {
                let f = self.after.fuel.read.as_ref().filter(|f| f.ready())?;
                let o = f.got.as_ref().ok()?;
                let (sell, least) = (o.sell, o.least);
                let flow = self.after.flow.as_ref()?;
                let for_ = For::Act { what: flow.what.word().to_string(), place: flow.key.clone() };
                let on = self.entry_place(place).and_then(|e| self.on(e.chain()))?;
                self.after.fuel.swapping = true;
                let me = self.after_me()?;
                self.swaps_from(on, &me, sell, least, for_, Vec::new(), |w, said| {
                    if let Err(s) = said {
                        w.after.fuel.swapping = false;
                        w.after.fuel.said = Some(s);
                    }
                });
                stay(self)
            }
        }
    }

    pub(crate) fn usdc_out(&self, e: &Entry<'_>, fees: Option<&Fees>) -> Out {
        let l = self.lang;
        let chain = e.chain();
        let usdc = gl::usdc_on(chain).unwrap_or_default();
        let coin = Coin { chain, token: usdc, decimals: Some(6), lang: l };
        let me = self.after_me().unwrap_or_default();
        let x = &self.after.fuel;
        let eth = |v: &U256| native(&v.to_dec(), chain, l);
        let read = x.read.as_ref();
        let top = read.and_then(Fuel::gap).unwrap_or(U256::ZERO);
        let uri = if usdc.is_empty() { String::new() } else { eravon_standard::call::erc20_transfer(usdc, &me, &top.to_be()).map(|c| eravon_buyer::deskops::buyerpage::wallet_uri(chain, &c.to, &c.data, "0")).unwrap_or_default() };
        let cellv = x.cell.clone().or_else(|| read.map(|f| eravon_literals::units::units_text(&f.want.to_dec(), k7::NATIVE_DECIMALS, false))).or_else(|| fees.map(|f| eravon_literals::units::units_text(&f.wanted.to_dec(), k7::NATIVE_DECIMALS, false))).unwrap_or_default();
        let line = |w: W, v: String| obj(vec![("label", text(say(w, l))), ("value", text(v))]);
        let rows = match read.map(|f| &f.got) {
            Some(Ok(o)) => vec![line(W::AheadSell, coin.shown(&o.sell.to_dec())), line(W::GlServiceFee, coin.shown(&o.fee.to_dec())), line(W::WlMinGet, eth(&o.least))],
            _ => vec![line(W::AheadSell, String::new()), line(W::GlServiceFee, String::new()), line(W::WlMinGet, String::new())],
        };
        let said = x.said.as_ref().or_else(|| read.and_then(|f| f.got.as_ref().err()));
        let small = said.filter(|s| s.name == wa::E_AHEAD_SMALL).and_then(|s| wa::small_of(&s.detail)).map(|v| eth(&v)).unwrap_or_default();
        let state = match self.usdc_sub() {
            "usdc" => "idle",
            s => s.strip_prefix("usdc-").unwrap_or("idle"),
        };
        let state = if self.after.flow.as_ref().is_some_and(|f| f.way == Some(Way::Usdc)) { state } else { "idle" };
        obj(vec![
            ("address", text(me)),
            ("cell", text(cellv)),
            ("held", coin.out(&x.held.unwrap_or(U256::ZERO).to_dec())),
            ("notes", Out::A(vec![text(own(O::SetAheadLater, l)), text(say(W::GlSay, l))])),
            ("raw", text(said.map(|s| raw(&s.name, &s.detail)).unwrap_or_default())),
            ("rows", Out::A(rows)),
            ("small", text(small)),
            ("state", text(state)),
            ("top", coin.out(&top.to_dec())),
            ("topCode", code(&uri)),
            ("topUri", text(uri)),
            ("under", text(fees.map(|f| eth(&f.gap())).unwrap_or_default())),
        ])
    }

    pub(crate) fn fee_usdc_fields(&self) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let Some(e) = self.after.flow.as_ref().and_then(|f| self.entry_place(&f.key)) else { return vec![("fee", Out::Null)] };
        let chain = e.chain();
        let x = &self.after.fuel;
        let usdc = gl::usdc_on(chain).unwrap_or_default();
        let coin = Coin { chain, token: usdc, decimals: Some(6), lang: l };
        let gap = x.read.as_ref().and_then(Fuel::gap);
        let me = self.after_me().unwrap_or_default();
        let uri = if usdc.is_empty() { String::new() } else { eravon_standard::call::erc20_transfer(usdc, &me, &gap.unwrap_or(U256::ZERO).to_be()).map(|c| eravon_buyer::deskops::buyerpage::wallet_uri(chain, &c.to, &c.data, "0")).unwrap_or_default() };
        let said = x.said.as_ref().or_else(|| x.read.as_ref().and_then(|f| f.got.as_ref().err())).filter(|s| !s.name.is_empty()).map(|s| {
            let next = if gl::offered(chain, Some(usdc), None) { O::SetFeeRetryOrWallet } else { O::SetFeeUseWallet };
            let (head, _) = crate::fault::words(&s.name, "", l);
            let head = if s.name == gl::E_GL_CHECK { own(O::SetGlCheck, l).to_string() } else { head };
            obj(vec![("detail", text(raw(&s.name, &s.detail))), ("head", text(head)), ("next", text(own(next, l)))])
        });
        let u = self.usdc_out(&e, None);
        let part = |k: &str| if let Out::O(m) = &u { m.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()).unwrap_or(Out::Null) } else { Out::Null };
        let ahead = x.read.as_ref().map(|f| {
            let why = match &f.got {
                Err(s) if s.name == fuel::E_AHEAD_UNDER => Some(fill(W::AheadUnder, l, &[&native(&f.floor().to_dec(), chain, l)])),
                Err(s) if s.name == wa::E_AHEAD_SMALL => Some(fill(W::AheadSmall, l, &[&native(&wa::small_of(&s.detail).unwrap_or(U256::ZERO).to_dec(), chain, l)])),
                Ok(_) => f.gap().map(|g| fill(W::AheadGap, l, &[&coin.shown(&g.to_dec())])),
                _ => None,
            };
            obj(vec![("cell", part("cell")), ("notes", part("notes")), ("rows", part("rows")), ("why", maybe(why, text))])
        });
        let until = self.swaps().into_iter().next().and_then(|s| s.flow.kept(gl::KEEP_VALID_TO).and_then(|v| v.parse::<u64>().ok()));
        let say_ = match self.fee_usdc_sub() {
            "swapping" | "unsubmitted" | "unconfirmed" => say(W::AheadSwapping, l),
            "swapped" => say(W::AheadGoing, l),
            _ => "",
        };
        vec![("fee", obj(vec![
            ("chainName", text(self.name_on(chain))),
            ("key", text(me)),
            ("order", maybe(until, |u| obj(vec![("until", text(crate::when::minute(u))), ("untilSecs", crate::when::secs(u))]))),
            ("said", maybe(said, |x| x)),
            ("stepGas", obj(vec![("ahead", maybe(ahead, |x| x)), ("reading", Out::B(self.runs(x.job))), ("ready", Out::B(x.read.as_ref().is_some_and(Fuel::ready))), ("say", text(say_))])),
            ("usdc", obj(vec![("code", code(&uri)), ("gap", text(gap.map(|g| coin.shown(&g.to_dec())).unwrap_or_default())), ("supported", Out::B(!usdc.is_empty())), ("uri", text(uri))])),
        ]))]
    }
}
