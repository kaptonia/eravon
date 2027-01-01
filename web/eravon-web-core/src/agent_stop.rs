use crate::agent_calls::{swaps, usdc_of, Calls, Card, For};
use crate::agent_pages::shop_cases;
use crate::agents::{AgentKey, Stage};
use crate::fmt::{code, native};
use crate::fuel::{Came, For as FuelFor};
use crate::say::{maybe, obj, str_of, text, Secret};
use crate::web::{Args, Asked, Go, How, Reply, Web};
use eravon_buyer::agent::{Do, Top, Topup};
use eravon_buyer::page::check::On;
use eravon_buyer::page::out::{Leg, Went};
use eravon_buyer::send::{self as cost, Opts};
use eravon_literals::json::{Out, Raw};
use eravon_standard as a1;
use eravon_standard::call::Call;
use eravon_store::vault::Seat;
use eravon_terms::u256::U256;
use eravon_wallet::ahead as wa;
use std::collections::BTreeMap;

const DECLARE_GAS: u64 = 150_000;
const ACCEDE_GAS: u64 = 150_000;
const CONSENT_GAS: u64 = 120_000;
const MOVE_GAS: u64 = 80_000;
const AGAIN_MS: u64 = 5_000;
const SWAP_LEAST: u64 = 500_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Declare,
    Accede,
    Consent,
    Return,
    Over,
}

#[derive(Clone, Debug, Default)]
pub struct End {
    pub seat: Option<Seat>,
    pub nets: Vec<u64>,
    pub open: u64,
    pub paid: u64,
    pub to: String,
    pub next: Option<String>,
    pub fees: Vec<String>,
    pub idle: bool,
    pub taken: bool,
}

#[derive(Default)]
pub struct Stopping {
    who: Option<(Seat, u32)>,
    step: Option<(u64, Step)>,
    over: Vec<u64>,
    consents: BTreeMap<u64, u64>,
    busy: bool,
    stuck: Option<&'static str>,
    short: Option<String>,
    at_ms: u64,
    swapping: bool,
    swapped: bool,
    taken: Option<String>,
    taken_orders: Vec<(String, String)>,
    past_taken: bool,
    fees: Vec<String>,
    end: Option<End>,
    learnt: bool,
    lists: bool,
}

impl Stopping {
    pub fn runs(&self) -> bool {
        self.who.is_some()
    }

    pub fn ended(&self) -> bool {
        self.end.is_some()
    }
}

#[derive(Clone)]
struct Paid {
    id: String,
    logic: String,
    digest: [u8; 32],
    instance: String,
}

#[derive(Clone, Debug)]
struct Now {
    current: String,
    pending: String,
    old_eth: U256,
    old_usdc: U256,
    new_eth: U256,
    price: U256,
    unsaid: Vec<(String, [u8; 32])>,
    paid: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Turn {
    Taken(String),
    Declare,
    Accede,
    Moved,
    Consent,
    Return,
}

fn turn_of(k: &AgentKey, past_taken: bool, chain: u64, n: &Now) -> Turn {
    if k.idle || past_taken {
        return Turn::Return;
    }
    let old = k.address.to_ascii_lowercase();
    let new = k.to.as_ref().map(|(_, a)| a.to_ascii_lowercase()).unwrap_or_default();
    if new.is_empty() || !n.current.eq_ignore_ascii_case(&new) {
        return if n.current != old && n.current != zeros() {
            Turn::Taken(n.current.clone())
        } else if !new.is_empty() && n.pending.eq_ignore_ascii_case(&new) {
            Turn::Accede
        } else {
            Turn::Declare
        };
    }
    if !k.moved.contains(&chain) {
        Turn::Moved
    } else if n.unsaid.is_empty() {
        Turn::Return
    } else {
        Turn::Consent
    }
}

fn limit_stands(c: &Calls) -> bool {
    c.for_ == For::Zero && !c.done()
}

fn zeros() -> String {
    format!("0x{}", "0".repeat(40))
}

fn eth_of(on: &On, who: &str) -> Result<U256, String> {
    eravon_buyer::page::orders::native(on, who).map_err(|s| s.name).map(|n| U256::from_dec(&n).unwrap_or(U256::ZERO))
}

fn now_on(on: &On, chain: u64, old: &str, new: &str, paid: &[Paid]) -> Result<Now, String> {
    let w = on.wire();
    let bad = |f: a1::fault::Fault| f.name();
    let current = a1::chain::current(&w.t, &w.table, old).map_err(bad)?.value.to_ascii_lowercase();
    let pending = a1::chain::pending(&w.t, &w.table, old).map_err(bad)?.value.to_ascii_lowercase();
    let old_usdc = match usdc_of(chain) {
        Some(u) => match a1::chain::erc20_balance(&w.t, &w.table, u, old) {
            Err(a1::fault::Fault::Abi(_)) => U256::ZERO,
            got => U256::from_be(&got.map_err(bad)?.value),
        },
        None => U256::ZERO,
    };
    let (mut unsaid, mut count) = (Vec::new(), 0);
    for p in paid {
        let held = a1::chain::code_matches(&w.t, &w.table, &p.instance, &p.logic, a1::chain::CaseOf::Itself).is_ok();
        if held {
            continue;
        }
        count += 1;
        if a1::consent::registered(&w.t, &w.table, &p.logic, old, &p.digest).state != a1::consent::Registration::Held {
            unsaid.push((p.logic.clone(), p.digest));
        }
    }
    Ok(Now { current, pending, old_eth: eth_of(on, old)?, old_usdc, new_eth: if new.is_empty() { U256::ZERO } else { eth_of(on, new)? }, price: wa::price_on(&w).map_err(|f| f.name().to_string())?, unsaid, paid: count })
}

fn less(a: &U256, b: &U256) -> bool {
    a.cmp_u(b) == std::cmp::Ordering::Less
}

fn plus(a: &U256, b: &U256) -> U256 {
    a.overflowing_add(b).0
}

fn gas(price: &U256, n: u64) -> U256 {
    wa::wanted(price, n, &U256::ZERO, &U256::ZERO)
}

impl Web {
    fn stopping_key(&self) -> Option<&AgentKey> {
        let (seat, i) = self.agents.stop.who?;
        self.agents.keys.iter().find(|k| k.seat == seat && k.i == i)
    }

    fn idle(&self, k: &AgentKey) -> bool {
        let read = k.chains.iter().all(|c| self.lists.on.get(c).is_some_and(|s| s.read.is_some() && s.said.is_none()));
        k.seat == Seat::Buyer && read && self.receipts_told(&k.address) && !self.entries().iter().any(|e| e.buyer().eq_ignore_ascii_case(&k.address) && !e.done())
    }

    pub(crate) fn stop_sub(&self) -> &'static str {
        if self.agents.busy {
            return "busy";
        }
        if self.agents.left.is_some() && self.is_here("agent-stop") {
            return "wrong";
        }
        match self.agents.draft.seat.and_then(|s| self.agent_now(s)) {
            Some(k) if k.seat == Seat::Seller => "shop",
            Some(k) if self.idle(k) => "buyer-idle",
            _ => "buyer",
        }
    }

    pub(crate) fn stopping_sub(&self) -> &'static str {
        let s = &self.agents.stop;
        let c = &self.agents.calls;
        if c.for_ == For::Zero && !c.done() {
            return match (c.now, c.stop) {
                (_, Some("unread")) | (None, None) => "limit",
                (_, Some(_)) => "stuck-wallet",
                (Some("ask"), _) => "limit-asking",
                _ => "limit-waiting",
            };
        }
        if s.taken.is_some() && !s.past_taken {
            return "taken";
        }
        match s.stuck {
            Some("fee") if !s.over.is_empty() => "nets",
            Some("fee") => "stuck-fee",
            Some("half") => "stuck-half",
            Some("consent") => "stuck-consent",
            Some("back") => "stuck-return",
            Some("site") => "stuck-site",
            Some(_) => "stuck-node",
            None => match s.step {
                Some((_, Step::Accede)) => "accede",
                Some((_, Step::Consent)) => "consent",
                Some((_, Step::Return)) => "return",
                _ => "declare",
            },
        }
    }

    pub(crate) fn stopped_sub(&self) -> &'static str {
        match &self.agents.stop.end {
            Some(e) if e.taken => "taken",
            Some(e) if e.idle => "idle",
            Some(e) if e.nets.len() > 1 => "nets",
            Some(e) if e.seat == Some(Seat::Seller) => "shop",
            _ => "buyer",
        }
    }

    pub(crate) fn stop_resumes(&mut self, k: AgentKey) -> Go {
        self.agents.stop = Stopping { who: Some((k.seat, k.i)), ..Stopping::default() };
        self.agents.calls = Calls::default();
        if k.seat == Seat::Seller {
            let cards = k.chains.iter().map(|c| Card::of(*c, vec![Do::Zero])).collect();
            self.agents.stop.learnt = true;
            self.calls_begin(Calls::new(For::Zero, &k.address, true, false, k.fund.clone(), cards));
        } else {
            self.stop_goes();
        }
        let sub = self.stopping_sub();
        Go::Done(self.go("agent-stopping", sub, How::Clear, Args::default()))
    }

    fn begins_stop(&mut self, pin: Secret) -> Option<Go> {
        let k = self.agent_now(self.agents.draft.seat?)?.clone();
        self.agents.busy = true;
        self.set("agent-stop", "busy");
        Some(self.ask(pin, move |w, asked| {
            w.agents.busy = false;
            match asked {
                Asked::Right(_) => {}
                Asked::Wrong(left) => {
                    w.agents.left = Some(left);
                    return Go::Done(w.go("agent-stop", "wrong", How::Replace, Args::default().left(left)).failed());
                }
                Asked::Dead => return Go::Done(w.go("unlock", "dead", How::Clear, Args::default()).failed()),
                Asked::Not(t) => return Go::Done(Reply::stay().trouble(t)),
            }
            let to = if k.seat == Seat::Seller { w.next_of(&k) } else { k.to.clone() };
            let new = AgentKey { stage: Stage::Stopping, idle: false, unasked: false, to, ..k };
            w.keeps(new, |w, k| w.stop_resumes(k))
        }))
    }

    fn next_of(&self, k: &AgentKey) -> Option<(u32, String)> {
        k.to.clone().or_else(|| {
            let i = self.next_index(k.seat);
            self.agent_at(k.seat, i).map(|(a, _)| (i, a))
        })
    }

    fn stop_learns(&mut self, k: &AgentKey) {
        self.agents.stop.busy = true;
        self.stir = true;
        if k.unasked {
            self.fetch_more(vec![k.address.clone()]);
            return self.stop_reads();
        }
        self.fetch_then(&k.address, |w, told| {
            let Some(k) = w.stopping_key() else { return };
            if w.agents.stop.learnt || k.unasked {
                return;
            }
            if !told && k.to.is_none() {
                return w.halts("site", None);
            }
            w.stop_reads();
        });
    }

    fn stop_reads(&mut self) {
        let s = &mut self.agents.stop;
        s.lists = true;
        if s.stuck == Some("site") {
            s.stuck = None;
        }
        let going = self.stopping_key().is_some_and(|k| k.chains.iter().any(|c| self.syncs(*c)));
        if self.fetching() || !going {
            self.sync(true);
        }
        self.stop_lists();
    }

    fn stops_unasked(&mut self) {
        let Some((seat, i)) = self.agents.stop.who.filter(|_| self.agents.stop.stuck == Some("site")) else { return };
        let Some(k) = self.agents.keys.iter_mut().find(|k| k.seat == seat && k.i == i) else { return };
        k.unasked = true;
        let k = k.clone();
        self.agent_becomes(k.clone(), |_, _| {});
        self.stop_learns(&k);
    }

    pub(crate) fn stop_lists(&mut self) {
        let Some(k) = self.stopping_key().filter(|_| self.agents.stop.lists).cloned() else { return };
        if k.chains.iter().any(|c| self.syncs(*c)) {
            return;
        }
        self.agents.stop.lists = false;
        if !k.chains.iter().all(|c| self.orders_told(&k, *c)) {
            return self.halts("node", None);
        }
        (self.agents.stop.learnt, self.agents.stop.busy) = (true, false);
        let idle = k.to.is_none() && self.idle(&k);
        let new = AgentKey { idle, to: if idle { None } else { self.next_of(&k) }, ..k.clone() };
        if new == k {
            return self.stop_goes();
        }
        self.agent_becomes(new, |w, took| if took { w.stop_goes() } else { w.halts("node", None) });
    }

    fn orders_told(&self, k: &AgentKey, chain: u64) -> bool {
        let fresh = self.lists.on.get(&chain).is_some_and(|s| s.read.as_ref().is_some_and(|r| r.listed.unscanned == s.said));
        fresh && !self.not_read_yet(chain) && self.entries().iter().filter(|e| e.chain() == chain && e.buyer().eq_ignore_ascii_case(&k.address)).filter_map(|e| e.row).all(|r| r.row.status.is_ok() && r.budget.as_ref().is_none_or(Result::is_ok))
    }

    pub(crate) fn stop_next(&self) -> Option<u64> {
        let s = &self.agents.stop;
        (s.runs() && !s.busy && !s.swapping && matches!(s.stuck, Some("node" | "site")) && self.is_here("agent-stopping")).then(|| s.at_ms + 3 * AGAIN_MS)
    }

    pub(crate) fn stop_looks(&mut self) {
        if self.stop_next().is_some_and(|t| t <= self.now_ms) {
            self.stop_goes();
        }
    }

    fn halts(&mut self, why: &'static str, short: Option<String>) {
        let now = self.now_ms;
        let s = &mut self.agents.stop;
        (s.busy, s.stuck, s.short, s.at_ms) = (false, Some(why), short, now);
        self.stir = true;
        if self.is_here("agent-stopping") {
            let sub = self.stopping_sub();
            let r = self.go("agent-stopping", sub, How::Replace, Args::default());
            self.leads(r);
        }
    }

    fn steps_to(&mut self, chain: u64, step: Step) {
        let s = &mut self.agents.stop;
        s.step = Some((chain, step));
        (s.stuck, s.short) = (None, None);
        self.stir = true;
        if self.is_here("agent-stopping") {
            let sub = self.stopping_sub();
            if self.at("agent-stopping") != sub {
                let r = self.go("agent-stopping", sub, How::Replace, Args::default());
                self.leads(r);
            }
        }
    }

    pub(crate) fn stop_goes(&mut self) {
        let Some(k) = self.stopping_key().cloned() else { return };
        let c = &self.agents.calls;
        let s = &self.agents.stop;
        if s.busy || s.swapping || limit_stands(c) || (s.taken.is_some() && !s.past_taken) {
            return;
        }
        if !s.learnt {
            return self.stop_learns(&k);
        }
        let Some(chain) = k.chains.iter().copied().find(|c| !s.over.contains(c)) else { return self.stops_over(k) };
        let Some(on) = self.on(chain) else { return self.halts("node", None) };
        let new = k.to.as_ref().map(|(_, a)| a.clone()).unwrap_or_default();
        let paid = self.paid_on(&k, chain);
        let (ground, old) = (on.clone(), k.address.clone());
        self.agents.stop.busy = true;
        let to = new.clone();
        let job = self.read(move || now_on(&ground, chain, &old, &to, &paid), move |w, said| {
            w.agents.stop.busy = false;
            match said {
                Some(Ok(n)) => w.stop_step(k, chain, on, new, n),
                _ => w.halts("node", None),
            }
        });
        let _ = job;
        if self.agents.stop.step.is_none() {
            self.steps_to(chain, Step::Declare);
        }
    }

    fn paid_on(&self, k: &AgentKey, chain: u64) -> Vec<Paid> {
        if k.seat != Seat::Buyer {
            return Vec::new();
        }
        self.entries().iter().filter(|e| e.chain() == chain && e.buyer().eq_ignore_ascii_case(&k.address) && !e.done()).filter_map(|e| {
            let o = e.order?;
            let paid = e.row.and_then(|r| r.budget.as_ref()).is_some_and(|b| b.as_ref().is_ok_and(|b| b.paid()));
            let (p, r) = (&o.pack.listing, &o.pack.receipt);
            let d = eravon_buyer::shared::order_of(p.terms_text.as_bytes(), r.candidate, &r.buyer_key, &r.buyer_payout, r.open_by, &r.prev).ok()?.derive(chain, &p.logic).ok()?;
            paid.then(|| Paid { id: o.id.clone(), logic: p.logic.clone(), digest: d.order_digest, instance: o.pack.instance.clone() })
        }).filter(|p| !p.id.is_empty()).collect()
    }

    fn stop_step(&mut self, k: AgentKey, chain: u64, on: On, new: String, n: Now) {
        let old = k.address.to_ascii_lowercase();
        let turn = turn_of(&k, self.agents.stop.past_taken, chain, &n);
        if !matches!(turn, Turn::Taken(_)) && !k.idle {
            self.agents.stop.consents.insert(chain, n.paid);
        }
        match turn {
            Turn::Taken(by) => return self.is_taken(k, by),
            Turn::Accede => {
                let gift = gas(&n.price, ACCEDE_GAS + CONSENT_GAS * n.unsaid.len() as u64);
                self.steps_to(chain, Step::Accede);
                if less(&n.new_eth, &gas(&n.price, ACCEDE_GAS)) {
                    let need = plus(&gift, &gas(&n.price, MOVE_GAS));
                    return self.pays_or(k, chain, on, &n, need, "half", Call { to: new, data: Vec::new() }, gift.to_dec());
                }
                let Ok(call) = a1::call::accede(&old) else { return self.halts("half", None) };
                return self.sends_stop(on, new, call, "0".into(), "half");
            }
            Turn::Declare => {
                let gift = gas(&n.price, ACCEDE_GAS + CONSENT_GAS * n.unsaid.len() as u64);
                self.steps_to(chain, Step::Declare);
                let Ok(call) = a1::call::declare(&new) else { return self.halts("node", None) };
                let need = plus(&gift, &gas(&n.price, DECLARE_GAS + MOVE_GAS));
                return self.pays_or(k, chain, on, &n, need, "node", call, "0".into());
            }
            Turn::Moved => {
                let mut k = k;
                k.moved.push(chain);
                if let Some(h) = self.house().filter(|_| k.seat == Seat::Buyer) {
                    h.hands_on(&old, &new);
                }
                return self.agent_becomes(k, |w, took| if took { w.stop_goes() } else { w.halts("node", None) });
            }
            Turn::Consent => {
                let Some((logic, digest)) = n.unsaid.first() else { return self.halts("consent", None) };
                self.steps_to(chain, Step::Consent);
                if less(&n.new_eth, &gas(&n.price, CONSENT_GAS / 2)) {
                    let gift = gas(&n.price, CONSENT_GAS * n.unsaid.len() as u64);
                    let need = plus(&gift, &gas(&n.price, MOVE_GAS));
                    return self.pays_or(k, chain, on, &n, need, "consent", Call { to: new, data: Vec::new() }, gift.to_dec());
                }
                let Ok(call) = a1::call::consent(logic, &old, digest) else { return self.halts("consent", None) };
                return self.sends_stop(on, new, call, "0".into(), "consent");
            }
            Turn::Return => {}
        }
        self.steps_to(chain, Step::Return);
        if k.payout.is_empty() {
            self.agents.stop.over.push(chain);
            return self.stop_goes();
        }
        self.returns(k, chain, on, n);
    }

    #[allow(clippy::too_many_arguments)]
    fn pays_or(&mut self, k: AgentKey, chain: u64, on: On, n: &Now, need: U256, why: &'static str, call: Call, value: String) {
        if !less(&n.old_eth, &need) {
            return self.sends_stop(on, k.address.to_ascii_lowercase(), call, value, why);
        }
        let lacks = need.overflowing_sub(&n.old_eth).0;
        let tried = std::mem::replace(&mut self.agents.stop.swapped, true);
        if swaps(chain) && !tried && !less(&n.old_usdc, &U256::from_u64(SWAP_LEAST)) {
            return self.swaps_stop(k, chain, on, n.clone(), need);
        }
        let short = if swaps(chain) { self.usdc_said(&U256::from_u64(1_000_000)) } else { native(&lacks.to_dec(), chain, self.lang) };
        self.agents.stop.swapped = false;
        self.halts("fee", Some(short));
    }

    fn swaps_stop(&mut self, k: AgentKey, chain: u64, on: On, n: Now, need: U256) {
        self.agents.stop.busy = true;
        let (ground, me) = (on.clone(), k.address.to_ascii_lowercase());
        let who = me.clone();
        self.read(move || {
            let w = ground.wire();
            let ask = eravon_wallet::fuel::Need { chain, need, have: n.old_eth, path: need.overflowing_sub(&n.old_eth).0, goods: U256::ZERO, deposit: None };
            eravon_wallet::fuel::read(&w, &who, &ask, &U256::ZERO, None, true).got
        }, move |w, said| {
            w.agents.stop.busy = false;
            let Some(Ok(o)) = said else { return w.stop_goes() };
            w.agents.stop.swapping = true;
            w.swaps_from(on, &me.clone(), o.sell, o.least, FuelFor::Agent(me), Vec::new(), |w, said| {
                if said.as_ref().is_err_and(|s| s.name != "E_SWAP_IN_FLIGHT") {
                    w.agents.stop.swapping = false;
                    w.stop_goes();
                }
            });
        });
    }

    pub(crate) fn agent_fuelled(&mut self, _came: Came) {
        self.agents.stop.swapping = false;
        self.stop_goes();
    }

    fn sends_stop(&mut self, on: On, from: String, call: Call, value: String, why: &'static str) {
        self.agents.stop.busy = true;
        let leg = Leg { from, call, value, opts: Opts::default(), tag: None };
        self.sends_leg(on, leg, "agent-stop", "", move |w, ended| {
            w.agents.stop.busy = false;
            match ended.went {
                Went::Mined(_) => {
                    w.agents.stop.swapped = false;
                    w.stop_goes();
                }
                Went::Not(f) if cost::fee_gap(&f.detail()).is_some() => {
                    let short = cost::fee_gap(&f.detail()).map(|_| w.usdc_said(&U256::from_u64(1_000_000)));
                    w.halts("fee", short);
                }
                _ => w.halts(why, None),
            }
        });
    }

    fn returns(&mut self, k: AgentKey, chain: u64, on: On, n: Now) {
        let (old, to) = (k.address.to_ascii_lowercase(), k.payout.to_ascii_lowercase());
        if !n.old_usdc.is_zero() && let Some(u) = usdc_of(chain) {
            let move_ = gas(&n.price, MOVE_GAS);
            if less(&n.old_eth, &move_) {
                if swaps(chain) && !std::mem::replace(&mut self.agents.stop.swapped, true) && !less(&n.old_usdc, &U256::from_u64(SWAP_LEAST)) {
                    return self.swaps_stop(k, chain, on, n, move_);
                }
                let left = self.usdc_said(&n.old_usdc);
                if less(&n.old_usdc, &U256::from_u64(SWAP_LEAST)) {
                    return self.returned(chain, None);
                }
                return self.halts("back", Some(left));
            }
            let Ok(call) = a1::call::erc20_transfer(u, &to, &n.old_usdc.to_be()) else { return self.halts("back", None) };
            let said = self.usdc_said(&n.old_usdc);
            self.agents.stop.fees.push(said);
            return self.sends_stop(on, old, call, "0".into(), "back");
        }
        self.agents.stop.busy = true;
        let ground = on.clone();
        let (from, whom) = (old.clone(), to.clone());
        self.read(move || {
            let w = ground.wire();
            let call = Call { to: whom.clone(), data: Vec::new() };
            cost::plan(&w, &from, &[cost::Leg::Call(&call)], &Opts::default()).map(|p| (p.leg(0), p.cost))
        }, move |w, said| {
            w.agents.stop.busy = false;
            let Some(Ok((opts, c))) = said else { return w.halts("back", None) };
            let (have, need) = (U256::from_dec(&c.balance).unwrap_or(U256::ZERO), U256::from_dec(&c.need).unwrap_or(U256::MAX));
            let floor = need.mul_div_small(2, 1).unwrap_or(U256::MAX);
            if !less(&floor, &have) {
                return w.returned(chain, None);
            }
            let value = have.overflowing_sub(&need).0;
            let said = native(&value.to_dec(), chain, w.lang);
            w.agents.stop.busy = true;
            let leg = Leg { from: old, call: Call { to, data: Vec::new() }, value: value.to_dec(), opts, tag: None };
            w.sends_leg(on, leg, "agent-stop", "", move |w, ended| {
                w.agents.stop.busy = false;
                match ended.went {
                    Went::Mined(_) => w.returned(chain, Some(said)),
                    _ => w.halts("back", None),
                }
            });
        });
    }

    fn returned(&mut self, chain: u64, said: Option<String>) {
        let s = &mut self.agents.stop;
        s.fees.extend(said);
        s.over.push(chain);
        (s.step, s.swapped) = (None, false);
        self.stop_goes();
    }

    fn is_taken(&mut self, k: AgentKey, by: String) {
        let orders: Vec<(String, String)> = self.entries().iter().filter(|e| e.buyer().eq_ignore_ascii_case(&k.address) && !e.done()).map(|e| {
            let token = e.token();
            (self.title_of(e), e.money(&token, self.lang).shown(&e.amount()))
        }).collect();
        self.agents.stop.taken = Some(by.clone());
        self.agents.stop.taken_orders = orders;
        let shop: Vec<On> = if k.seat == Seat::Seller { k.chains.iter().filter_map(|c| self.on(*c)).collect() } else { Vec::new() };
        let key = k.address.clone();
        if !shop.is_empty() {
            self.read(move || shop.iter().filter_map(|on| shop_cases(on, &key)).flatten().filter(|c| !c.done).map(|c| (c.chain, c.instance)).collect::<Vec<_>>(), |w, said| {
                let all = said.unwrap_or_default().into_iter().map(|(c, i)| (eravon_literals::constants::order_number(c, &i), String::new())).collect();
                w.agents.stop.taken_orders = all;
                w.stir = true;
            });
        }
        self.agent_becomes(AgentKey { taken: Some(by), ..k }, |_, _| {});
        self.stir = true;
        if self.is_here("agent-stopping") {
            let r = self.go("agent-stopping", "taken", How::Replace, Args::default());
            self.leads(r);
        }
    }

    fn stops_over(&mut self, k: AgentKey) {
        let s = &self.agents.stop;
        let taken = s.taken.is_some();
        let end = End {
            seat: Some(k.seat),
            nets: k.chains.clone(),
            open: if taken || k.idle { 0 } else { self.open_orders(&k).unwrap_or(0) },
            paid: s.consents.values().sum(),
            to: k.payout.clone(),
            next: k.to.as_ref().filter(|_| !k.moved.is_empty()).map(|(_, a)| a.clone()),
            fees: s.fees.clone(),
            idle: k.idle,
            taken,
        };
        self.agents.stop = Stopping { end: Some(end), ..Stopping::default() };
        self.agents.calls = Calls::default();
        self.agents.top = None;
        self.agents.read.clear();
        let here = self.is_here("agent-stopping");
        self.agent_becomes(AgentKey { stage: Stage::Stopped, ..k }, move |w, _| {
            w.sync(true);
            w.stir = true;
            if here {
                let sub = w.stopped_sub();
                let r = w.go("agent-stopped", sub, How::Clear, Args::default());
                w.leads(r);
            }
        });
    }

    pub(crate) fn stop_steps(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        let show = |w: &mut Web| {
            let sub = w.stopping_sub();
            Some(Go::Done(w.go("agent-stopping", sub, How::Replace, Args::default())))
        };
        match (here, name) {
            ("agent-stop", "agent-stop-go") => self.begins_stop(Secret::new(str_of(args, "pin").unwrap_or_default())),
            ("agent-stopping", "agent-send") => {
                self.calls_go();
                show(self)
            }
            ("agent-stopping", "agent-seen") => {
                self.calls_look(None);
                show(self)
            }
            ("agent-stopping", "agent-stop-on") => {
                if self.agents.stop.taken.is_some() {
                    self.agents.stop.past_taken = true;
                }
                (self.agents.stop.stuck, self.agents.stop.swapped) = (None, false);
                self.stop_goes();
                show(self)
            }
            ("agent-stopping", "agent-stop-unasked") => {
                self.stops_unasked();
                show(self)
            }
            ("agent-stopping", "agent-stop-fee") => {
                let k = self.stopping_key()?.clone();
                let chain = self.agents.stop.step.map(|(c, _)| c).or_else(|| k.chains.first().copied())?;
                self.agents.stop.swapped = false;
                self.topup_for(Topup { what: Top::Fee, chain, key: k.address, order: None }, "stop");
                Some(Go::Done(self.go("agent-topup", "loading", How::Push, Args::default())))
            }
            ("agent-stopped", "agent-disconnect") => {
                let home = self.site.as_ref().and_then(|s| s.home.clone());
                Some(Go::Done(Reply { leave: home, ..Reply::stay() }))
            }
            ("agent-stopped", "agent-finish") => {
                self.agents.stop = Stopping::default();
                self.weighs_keys(true);
                let (to, sub) = self.arrive_agents("agent-keys")?;
                Some(Go::Done(self.go(to, sub, How::Clear, Args::default())))
            }
            ("agent-stopped", "agent-rebuild") => {
                let seat = self.agents.stop.end.as_ref()?.seat?;
                self.agents.stop = Stopping::default();
                Some(self.again_from_start(seat))
            }
            _ => None,
        }
    }

    pub(crate) fn stop_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        match screen {
            "agent-stop" => {
                let k = self.agents.draft.seat.and_then(|s| self.agent_now(s));
                vec![("stop", obj(vec![("idle", Out::B(k.is_some_and(|k| self.idle(k)))), ("seat", text(k.map_or("buyer", AgentKey::word))), ("to", text(k.map(|k| k.payout.clone()).unwrap_or_default()))]))]
            }
            "agent-stopping" => vec![("stop", self.stopping_out())],
            "agent-stopped" => {
                let e = self.agents.stop.end.clone().unwrap_or_default();
                let list = |v: &[String]| Out::A(v.iter().map(|x| text(x.clone())).collect());
                vec![("end", obj(vec![
                    ("fees", list(&e.fees)),
                    ("nets", self.names_on(&e.nets)),
                    ("next", maybe(e.next.clone(), text)),
                    ("open", Out::N(e.open)),
                    ("paid", Out::N(e.paid)),
                    ("rebuild", Out::B(self.agents.draft.rebuild)),
                    ("seat", text(if e.seat == Some(Seat::Seller) { "shop" } else { "buyer" })),
                    ("to", text(e.to.clone())),
                ]))]
            }
            _ => Vec::new(),
        }
    }

    fn stopping_out(&self) -> Out {
        let s = &self.agents.stop;
        let Some(k) = self.stopping_key() else { return Out::Null };
        let c = &self.agents.calls;
        let zeroing = c.for_ == For::Zero && !c.done();
        let order = [Step::Declare, Step::Accede, Step::Consent, Step::Return, Step::Over];
        let rank = |x: Step| order.iter().position(|y| *y == x).unwrap_or(0);
        let nets = k.chains.iter().map(|chain| {
            let over = s.over.contains(chain);
            let here = s.step.filter(|(c, _)| c == chain && !zeroing).map(|(_, x)| x);
            let state = |x: Step| match here {
                _ if over => "done",
                Some(at) if rank(x) < rank(at) => "done",
                Some(at) if at == x && s.stuck.is_some() => "fail",
                Some(at) if at == x => "run",
                _ => "wait",
            };
            let one = |id: &str, n: Option<u64>, st: &str| obj(vec![("id", text(id)), ("n", maybe(n, Out::N)), ("state", text(st))]);
            let mut steps = Vec::new();
            if k.seat == Seat::Seller {
                let done = c.for_ != For::Zero || c.cards.iter().find(|x| x.chain == *chain).is_none_or(|x| x.calls.iter().all(|o| o.done));
                let st = match (done, c.now, c.stop) {
                    (true, ..) => "done",
                    (_, _, Some(w)) if w != "unread" => "fail",
                    (_, Some("ask"), _) => "ask",
                    (_, Some(_), _) => "chain",
                    _ => "now",
                };
                steps.push(one("limit", None, st));
            }
            if !k.idle {
                steps.push(one("declare", None, state(Step::Declare)));
                steps.push(one("accede", None, state(Step::Accede)));
                if let Some(n) = s.consents.get(chain).filter(|n| **n > 0) {
                    steps.push(one("consent", Some(*n), state(Step::Consent)));
                }
            }
            steps.push(one("return", None, state(Step::Return)));
            obj(vec![("name", text(self.name_on(*chain))), ("off", Out::B(k.moved.contains(chain))), ("steps", Out::A(steps))])
        }).collect();
        let stuck = match (s.stuck, zeroing && c.stop.is_some_and(|x| x != "unread")) {
            (_, true) => Some("wallet"),
            (Some("fee"), _) if !s.over.is_empty() => Some("net"),
            (x, _) => x,
        };
        let head = match stuck {
            Some("net") => s.step.map(|(c, _)| self.name_on(c)),
            Some("consent") => s.step.and_then(|(c, _)| s.consents.get(&c)).map(u64::to_string),
            _ => None,
        };
        let taken = s.taken.as_ref().filter(|_| !s.past_taken).map(|by| {
            let fee = self.agents.read.get(&(k.address.clone(), k.chains.first().copied().unwrap_or(0))).and_then(|p| p.usdc).unwrap_or(U256::ZERO);
            let orders = s.taken_orders.iter().map(|(t, a)| obj(vec![("amount", obj(vec![("shown", text(a.clone()))])), ("title", text(t.clone()))])).collect();
            obj(vec![("fee", text(self.usdc_said(&fee))), ("key", text(by.clone())), ("orders", Out::A(orders))])
        });
        let link = self.errand_link();
        obj(vec![
            ("code", if link.is_empty() { obj(vec![("rows", Out::A(Vec::new()))]) } else { code(&link) }),
            ("head", maybe(head, text)),
            ("idle", Out::B(k.idle)),
            ("link", text(link)),
            ("nets", Out::A(nets)),
            ("seat", text(k.word())),
            ("short", maybe(s.short.clone(), text)),
            ("stop", maybe(c.stop.filter(|_| zeroing), text)),
            ("stuck", maybe(stuck, text)),
            ("taken", maybe(taken, |t| t)),
            ("to", text(k.payout.clone())),
            ("way", text(self.way_out())),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "0x00000000000000000000000000000000000000a1";
    const NEW: &str = "0x00000000000000000000000000000000000000a2";

    fn now(current: &str, pending: &str) -> Now {
        Now { current: current.into(), pending: pending.into(), old_eth: U256::ZERO, old_usdc: U256::ZERO, new_eth: U256::ZERO, price: U256::ZERO, unsaid: Vec::new(), paid: 0 }
    }

    fn key(seat: Seat) -> AgentKey {
        AgentKey { to: Some((1, NEW.into())), chains: vec![1, 8453], stage: Stage::Stopping, ..AgentKey::new(seat, 0, OLD.into()) }
    }

    #[test]
    fn a_shop_goes_on_only_once_its_limit_reads_zero_on_every_network() {
        let mut c = Calls::new(For::Zero, OLD, true, false, None, vec![Card::of(1, vec![Do::Zero]), Card::of(8453, vec![Do::Zero])]);
        assert!(limit_stands(&c));
        c.cards[0].calls[0].done = true;
        assert!(limit_stands(&c), "victim: a shop told its key is stopped while the other network still gives it the deposit");
        c.cards[1].calls[0].done = true;
        assert!(!limit_stands(&c));
    }

    #[test]
    fn a_key_is_out_only_where_the_chain_names_the_next_one() {
        let (k, none) = (key(Seat::Buyer), zeros());
        assert_eq!(turn_of(&k, false, 1, &now(OLD, &none)), Turn::Declare);
        assert_eq!(turn_of(&k, false, 1, &now(OLD, NEW)), Turn::Accede, "victim: one told that the old key is out when only the first of the two went through");
        assert_eq!(turn_of(&k, false, 1, &now(NEW, &none)), Turn::Moved);
        let half = AgentKey { moved: vec![1], ..k.clone() };
        assert_eq!(turn_of(&half, false, 1, &now(NEW, &none)), Turn::Return);
        assert_eq!(turn_of(&half, false, 8453, &now(OLD, &none)), Turn::Declare, "the other network is still to do");
        let owed = Now { unsaid: vec![(NEW.into(), [7; 32])], ..now(NEW, &none) };
        assert_eq!(turn_of(&half, false, 1, &owed), Turn::Consent, "a paid order is signed for again before the fees go back");
        let other = "0x00000000000000000000000000000000000000ee";
        assert_eq!(turn_of(&k, false, 1, &now(other, &none)), Turn::Taken(other.into()));
        assert_eq!(turn_of(&AgentKey { idle: true, ..k }, false, 1, &now(OLD, &none)), Turn::Return, "nothing open: nothing to replace");
    }
}
