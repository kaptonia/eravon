use crate::agent_calls::{swaps, usdc_of, Calls, Card, For};
use crate::agents::{AgentKey, Stage};
use crate::fmt::{code, native, Coin};
use crate::reads::Heard;
use crate::say::{arr_of, list, maybe, obj, str_of, text, Secret};
use crate::web::{unstored, Args, Asked, Go, How, Reply, Standing, Trouble, Web};
use eravon_buyer::agent::{self as ag, Do, Errand, Pair, Top, Topup};
use eravon_literals::json::{read_raw, Out, Raw};
use eravon_literals::literals as lit;
use eravon_store::vault::Seat;
use eravon_terms::u256::U256;
use std::collections::BTreeMap;

const WITHIN_MS: u64 = 15_000;
const CLOCK_SECS: u64 = 600;
const LOW_LIMIT: u64 = 20_000_000;
pub const LIMIT_DEFAULT: &str = "200";
pub const FEE_DEFAULT: &str = "5";
const FEE_TOP: u64 = 1_000_000;
pub const ETH_TOP: u64 = 400_000_000_000_000;
const ETH_FIRST: u64 = 1_700_000_000_000_000;

pub const PAGES: [&str; 16] = ["agent-link", "agent-make", "agent-pass", "agent-grant", "agent-app", "agent-wallet", "agent-register", "agent-done", "agent-keys", "agent-line", "agent-change", "agent-net", "agent-stop", "agent-stopping", "agent-stopped", "agent-topup"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum After {
    #[default]
    Make,
    Again,
    Change,
    Net,
}

#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub seat: Option<Seat>,
    pub to: String,
    pub why: Option<&'static str>,
    pub have: Option<String>,
    pub nets: Vec<u64>,
    pub limit: String,
    pub fee: String,
    pub limit_bad: bool,
    pub after: After,
    pub rebuild: bool,
    pub failed: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Purse {
    pub native: Option<U256>,
    pub usdc: Option<U256>,
    pub limit: Option<U256>,
    pub orders: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct TopNow {
    pub asked: Topup,
    pub then: &'static str,
    pub amount: U256,
    pub state: &'static str,
    pub due: Option<(u64, u64)>,
    pub order: Option<(String, String, String, String)>,
    pub limit: String,
    pub coin: Option<(String, Option<u64>)>,
}

#[derive(Clone, Debug)]
pub struct Reg {
    pub key: AgentKey,
    pub first: bool,
    pub state: &'static str,
    pub why: Option<&'static str>,
    pub job: Option<u64>,
}

#[derive(Default)]
pub struct Agents {
    pub keys: Vec<AgentKey>,
    pub pair: Option<Result<Pair, ()>>,
    pub draft: Draft,
    pub calls: Calls,
    pub reg: Option<Reg>,
    pub line: Option<(String, String)>,
    pub sent: bool,
    pub read: BTreeMap<(String, u64), Purse>,
    pub job: Option<u64>,
    pub unread: bool,
    pub origin: String,
    pub app_for: &'static str,
    pub top: Option<TopNow>,
    pub asked_top: Option<Result<Topup, ()>>,
    pub top_job: Option<u64>,
    pub busy: bool,
    pub left: Option<u32>,
    pub stop: crate::agent_stop::Stopping,
    pub sought: Option<u64>,
    pub added: Vec<u64>,
}

impl Agents {
    pub fn closes(&mut self) {
        let (pair, origin, top) = (self.pair.take(), std::mem::take(&mut self.origin), self.asked_top.take());
        let calls = if self.calls.for_ == For::Wallet { std::mem::take(&mut self.calls) } else { Calls::default() };
        *self = Agents { pair, origin, asked_top: top, calls, ..Agents::default() };
    }

    pub fn comes(&mut self, entry: Option<&Raw>) {
        let Some(e) = entry else { return };
        if let Some(p) = str_of(e, "pair") {
            self.pair = Some(Pair::read(&p).ok_or(()));
        }
        if let Some(t) = str_of(e, "topup") {
            self.asked_top = Some(Topup::read(&t).ok_or(()));
            (self.top, self.calls) = (None, Calls::default());
        }
        if let Some(w) = str_of(e, "wallet") {
            self.calls = match Errand::read(&w) {
                Some(x) => Calls::new(For::Wallet, &x.key, x.seat == Seat::Seller, !x.made, None, x.on.into_iter().filter(|(c, _)| usdc_of(*c).is_some()).map(|(c, all)| Card::of(c, all)).collect()),
                None => Calls { for_: For::Wallet, ..Calls::default() },
            };
        }
    }
}

const TOPUP_SECS: u64 = 1_800;

fn topup_name(chain: u64, key: &str) -> String {
    format!("topup/{chain}-{}", key.to_ascii_lowercase())
}

pub fn encoded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn usdc_units(s: &str) -> Option<U256> {
    eravon_literals::units::units_of(s.trim(), 6).ok().and_then(|d| U256::from_dec(&d)).filter(|a| !a.is_zero())
}

fn word_of(seat: Seat) -> &'static str {
    if seat == Seat::Buyer { "buyer" } else { "shop" }
}

fn seat_word(w: &str) -> Option<Seat> {
    match w {
        "buyer" => Some(Seat::Buyer),
        "shop" => Some(Seat::Seller),
        _ => None,
    }
}

pub(crate) struct ShopCase {
    pub chain: u64,
    pub instance: String,
    pub done: bool,
}

pub(crate) fn shop_cases(on: &eravon_buyer::page::check::On, key: &str) -> Option<Vec<ShopCase>> {
    let w = on.wire();
    let got = eravon_scan::scan::by_keys(&w.t, &w.table, &w.logic, eravon_scan::scan::Side::Seller, &[key.to_string()], eravon_scan::terms::floor(w.chain_id), eravon_chain_page::seam::Upto::Latest, &[]).ok()?;
    got.cases.into_iter().map(|c| {
        let st = eravon_standard::chain::stage(&w.t, &w.table, &c.instance).ok()?.value;
        Some(ShopCase { chain: w.chain_id, instance: c.instance, done: st.ended })
    }).collect()
}

impl Web {
    pub(crate) fn has_market(&self) -> bool {
        self.site.as_ref().is_some_and(|s| s.market.is_some())
    }

    pub(crate) fn grok_held(&self) -> bool {
        self.agents.keys.iter().any(AgentKey::live)
    }

    fn cur(&self) -> Option<&AgentKey> {
        self.agent_now(self.agents.draft.seat?)
    }

    fn pair_ok(&self) -> Option<&Pair> {
        self.agents.pair.as_ref()?.as_ref().ok().filter(|p| p.until > self.secs())
    }

    pub(crate) fn pair_waits(&self) -> bool {
        self.has_market() && self.pair_ok().is_some_and(|p| !self.pair_used(p))
    }

    fn pair_used(&self, p: &Pair) -> bool {
        self.agents.keys.iter().any(|k| k.pair.as_ref().is_some_and(|(_, id)| *id == p.id) && k.stage != Stage::Made)
    }

    pub(crate) fn link_state(&self) -> &'static str {
        if !self.has_market() {
            return "no-site";
        }
        let Some(Ok(p)) = &self.agents.pair else { return "bad-seat" };
        if p.until <= self.secs() {
            return "expired";
        }
        match self.standing() {
            Standing::Absent => return "no-wallet",
            Standing::Open => {}
            _ => return "locked",
        }
        if self.pair_used(p) {
            return "used";
        }
        match self.agent_now(p.seat) {
            Some(_) if p.seat == Seat::Buyer => "have",
            Some(_) => "have-shop",
            None => "",
        }
    }

    fn make_state(&self) -> &'static str {
        let d = &self.agents.draft;
        let shop = d.seat == Some(Seat::Seller);
        match (shop, d.why, d.to.is_empty()) {
            (false, Some("own"), _) => "buyer-own",
            (false, Some(_), _) => "buyer-bad",
            (false, None, true) => "buyer",
            (false, None, false) => "buyer-filled",
            (true, Some("own"), _) => "shop-own",
            (true, Some(_), _) => "shop-bad",
            (true, None, true) => "shop",
            (true, None, false) if d.limit_bad => "shop-limit",
            (true, None, false) if d.have.is_some() => "shop-have",
            (true, None, false) => "shop-filled",
        }
    }

    fn grant_state(&self) -> &'static str {
        let c = &self.agents.calls;
        if c.done() {
            return "done";
        }
        let some = c.left() < c.count();
        match (self.way_out(), c.now, c.stop) {
            ("phone", _, Some("unread")) => "phone-unread",
            ("phone", Some(_), _) if some => "phone-part",
            ("phone", Some(_), _) => "phone-waiting",
            ("phone", ..) => "phone",
            ("scan", ..) => "scan",
            (_, _, Some("refused" | "account")) => "refused",
            (_, _, Some("half")) => "half",
            (_, _, Some("chain")) => "wrong-chain",
            (_, _, Some("eth")) => "no-eth",
            (_, Some("ask"), _) if c.all => "asking",
            (_, Some(_), _) if c.all => "sending",
            (_, Some(_), _) => self.each_sub(["each-1", "each-2", "each-3"]),
            _ if c.cards.len() > 1 => "nets",
            _ if c.had() => "have",
            _ if self.once() => "once",
            _ => "each",
        }
    }

    fn keys_state(&self) -> &'static str {
        let (b, s) = (self.agent_now(Seat::Buyer), self.agent_now(Seat::Seller));
        let all: Vec<&AgentKey> = b.into_iter().chain(s).collect();
        if all.is_empty() {
            return "none";
        }
        match self.keys_bar() {
            Some(bar) => return bar,
            None if self.agents.read.is_empty() => return "loading",
            None => {}
        }
        if s.is_some_and(|k| self.limit_low(k)) {
            return "limit-low";
        }
        match (b.is_some(), s.is_some()) {
            (true, true) => "both",
            (true, false) => "buyer",
            _ => "shop",
        }
    }

    fn keys_bar(&self) -> Option<&'static str> {
        let all: Vec<&AgentKey> = [Seat::Buyer, Seat::Seller].into_iter().filter_map(|s| self.agent_now(s)).collect();
        if all.iter().any(|k| k.stage == Stage::Stopping) {
            Some("stopping")
        } else if all.iter().any(|k| k.stage == Stage::Made || !k.adding.is_empty()) {
            Some("unfinished")
        } else if all.iter().any(|k| k.payout.is_empty()) {
            Some("refill")
        } else if all.iter().any(|k| k.relock) {
            Some("relock")
        } else if self.agents.unread {
            Some("unread")
        } else {
            None
        }
    }

    fn sum_of(&self, k: &AgentKey, of: impl Fn(&Purse) -> Option<U256>) -> Option<U256> {
        k.chains.iter().map(|c| self.agents.read.get(&(k.address.clone(), *c)).and_then(&of)).try_fold(U256::ZERO, |s, x| Some(s.overflowing_add(&x?).0))
    }

    fn limit_low(&self, k: &AgentKey) -> bool {
        let set = usdc_units(&k.limit).unwrap_or(U256::from_u64(LOW_LIMIT * 10));
        k.chains.iter().filter_map(|c| self.agents.read.get(&(k.address.clone(), *c)).and_then(|p| p.limit)).any(|l| l.mul_div_small(10, 1).is_some_and(|x| x.cmp_u(&set) == std::cmp::Ordering::Less))
    }

    pub(crate) fn usdc_said(&self, a: &U256) -> String {
        Coin { chain: 8453, token: usdc_of(8453).unwrap_or_default(), decimals: Some(6), lang: self.lang }.shown(&a.to_dec())
    }

    fn fee_said(&self, k: &AgentKey) -> Option<String> {
        let (usdc, eth) = (self.sum_of(k, |p| p.usdc)?, self.sum_of(k, |p| p.native)?);
        Some(match (usdc.is_zero(), eth.is_zero()) {
            (false, true) => self.usdc_said(&usdc),
            (false, false) => format!("{} · {}", self.usdc_said(&usdc), native(&eth.to_dec(), 1, self.lang)),
            _ => native(&eth.to_dec(), 1, self.lang),
        })
    }

    pub(crate) fn open_orders(&self, k: &AgentKey) -> Option<u64> {
        if k.seat == Seat::Buyer {
            return Some(self.entries().iter().filter(|e| e.buyer().eq_ignore_ascii_case(&k.address) && !e.done() && e.row.is_some()).count() as u64);
        }
        k.chains.iter().map(|c| self.agents.read.get(&(k.address.clone(), *c)).and_then(|p| p.orders)).try_fold(0, |s, x| Some(s + x?))
    }

    pub(crate) fn weighs_keys(&mut self, anew: bool) {
        if self.runs(self.agents.job) || (!anew && !self.agents.read.is_empty()) {
            return;
        }
        let all: Vec<(AgentKey, u64)> = self.agents.keys.iter().filter(|k| k.stage != Stage::Stopped && !k.address.is_empty()).flat_map(|k| k.chains.iter().map(move |c| (k.clone(), *c))).collect();
        let on: Vec<_> = all.into_iter().filter_map(|(k, c)| Some((self.on(c)?, k, c))).collect();
        if on.is_empty() {
            return;
        }
        let job = self.read(move || on.iter().map(|(on, k, c)| {
            let p = eravon_buyer::page::orders::purse(on, &k.address);
            let usdc = usdc_of(*c).and_then(|u| p.coins.iter().find(|(t, _)| t.eq_ignore_ascii_case(u))).and_then(|(_, a)| a.as_ref().ok()).and_then(|a| U256::from_dec(a));
            let limit = k.fund.as_ref().zip(usdc_of(*c)).and_then(|(f, u)| crate::agent_calls::allowance(on, u, f));
            let orders = if k.seat == Seat::Seller { shop_cases(on, &k.address).map(|v| v.iter().filter(|x| !x.done).count() as u64) } else { Some(0) };
            ((k.address.clone(), *c), Purse { native: p.native.ok().and_then(|n| U256::from_dec(&n)), usdc, limit, orders })
        }).collect::<Vec<_>>(), |w, said| {
            w.agents.job = None;
            w.agents.unread = said.as_ref().is_none_or(|v| v.iter().any(|(_, p)| p.native.is_none() || p.usdc.is_none()));
            w.agents.read.extend(said.unwrap_or_default());
            w.stir = true;
        });
        self.agents.job = Some(job);
    }

    pub(crate) fn arrive_agents(&self, screen: &str) -> Option<(&'static str, &'static str)> {
        let to = PAGES.into_iter().find(|p| *p == screen)?;
        let keys = || ("agent-keys", self.keys_state());
        let sub = match to {
            "agent-link" => self.link_state(),
            "agent-wallet" => self.wallet_sub(),
            _ if !self.has_market() => return Some(("home", "ready")),
            "agent-make" if self.agents.draft.seat.is_some() => self.make_state(),
            "agent-pass" if self.agents.draft.seat.is_some() => if self.agents.busy { "busy" } else if self.agents.left.is_some() { "wrong" } else { "ask" },
            "agent-grant" if self.agents.calls.for_ == For::Grant && !self.agents.calls.cards.is_empty() => self.grant_state(),
            "agent-app" if !self.errand_link().is_empty() => "",
            "agent-register" if self.agents.reg.is_some() => self.agents.reg.as_ref().map_or("", |r| r.state),
            "agent-done" if self.agents.line.is_some() => self.done_sub(),
            "agent-line" if self.agents.line.is_some() && self.cur().is_some() => self.cur().map_or("buyer", AgentKey::word),
            "agent-change" if self.cur().is_some() => self.change_sub(),
            "agent-net" if self.cur().is_some() => self.nets_sub(),
            "agent-stop" if self.cur().is_some() => self.stop_sub(),
            "agent-stopping" if self.agents.stop.runs() => self.stopping_sub(),
            "agent-stopped" if self.agents.stop.ended() => self.stopped_sub(),
            "agent-topup" if self.agents.top.is_some() || self.agents.asked_top.is_some() => self.topup_sub(),
            _ => return Some(keys()),
        };
        Some((to, sub))
    }

    fn done_sub(&self) -> &'static str {
        let d = &self.agents.draft;
        match (self.agents.sent, d.after, d.seat) {
            (true, ..) => "sent",
            (_, After::Again, _) => "again",
            (_, _, Some(Seat::Buyer)) => "buyer",
            _ => if self.at("agent-done") == "shop-bound" { "shop-bound" } else { "shop" },
        }
    }

    fn change_sub(&self) -> &'static str {
        let now = self.at("agent-change");
        if ["bad", "own", "wrong", "busy", "fail", "done", "done-shop"].contains(&now) {
            return now;
        }
        match self.cur() {
            Some(k) if k.payout.is_empty() => if k.seat == Seat::Buyer { "refill" } else { "refill-shop" },
            Some(k) => k.word(),
            None => "buyer",
        }
    }

    fn nets_sub(&self) -> &'static str {
        let now = self.at("agent-net");
        if ["none", "wrong", "busy", "fail", "done"].contains(&now) { now } else { self.cur().map_or("buyer", AgentKey::word) }
    }

    pub(crate) fn agent_live(&self, screen: &str) -> Option<&'static str> {
        Some(match screen {
            "agent-grant" if !self.agents.calls.cards.is_empty() => self.grant_state(),
            "agent-wallet" => self.wallet_sub(),
            "agent-keys" => self.keys_state(),
            "agent-topup" => self.topup_sub(),
            "agent-stopping" if self.agents.stop.runs() => self.stopping_sub(),
            "agent-register" => self.agents.reg.as_ref()?.state,
            _ => return None,
        })
    }

    pub(crate) fn settle_agents(&mut self, screen: &str) {
        match screen {
            "agent-keys" => {
                self.agents.left = None;
                self.sync(false);
                self.weighs_keys(false);
            }
            "agent-topup" => self.topup_reads(false),
            "agent-wallet" | "agent-grant" if self.agents.calls.at_ms == 0 => self.calls_look(None),
            "agent-change" | "agent-net" | "agent-stop" => {
                self.states.remove(PAGES.into_iter().find(|p| *p == screen).unwrap_or(""));
            }
            "agent-register" if self.agents.reg.as_ref().is_some_and(|r| r.state.is_empty() && r.job.is_none()) => self.registers(),
            "agent-stopping" => self.stop_goes(),
            _ => {}
        }
    }

    pub(crate) fn agents_next(&self) -> Option<u64> {
        self.calls_next().into_iter().chain(self.stop_next()).min()
    }

    pub(crate) fn agents_look(&mut self) {
        self.calls_looks();
        self.stop_looks();
    }

    pub(crate) fn agents_moved(&mut self) {
        if self.agents.calls.for_ == For::Zero && self.agents.calls.done() {
            self.stop_goes();
        }
        if self.agents.calls.for_ == For::Top && self.agents.calls.done() {
            self.topup_arrives();
        }
    }

    fn draft_for(&mut self, seat: Seat) {
        let base = self.sells().into_iter().find(|c| *c == 8453).or_else(|| self.sells().first().copied());
        self.agents.draft = Draft { seat: Some(seat), nets: base.into_iter().collect(), limit: LIMIT_DEFAULT.into(), fee: FEE_DEFAULT.into(), ..Draft::default() };
        self.agents.left = None;
        self.agents.sent = false;
    }

    fn nets_out(&self, on: &[u64], had: &[u64]) -> Out {
        list(self.sells(), |c| obj(vec![("chainId", Out::N(c)), ("fixed", Out::B(had.contains(&c))), ("name", text(self.name_on(c))), ("on", Out::B(on.contains(&c) || had.contains(&c))), ("swap", Out::B(swaps(c)))]))
    }

    fn grok_back(&self, line: Option<&str>) -> Option<Go> {
        let words = line.unwrap_or_default();
        Some(Go::Done(Reply { leave: Some(format!("{}{}", lit::GROK_PROMPT, encoded(words))), ..Reply::stay() }))
    }

    fn market_page(&self, k: &AgentKey) -> Option<String> {
        let m = self.site.as_ref()?.market.clone()?;
        Some(format!("{m}{}?{}={}&eravon_address={}&eravon_seat={}", lit::PATH_AGENT_KEY_PAGE, lit::BACK_STATUS, lit::BACK_AGENT_KEY, k.address, k.seat.word()))
    }

    fn wrong_pin(&mut self, page: &'static str, asked: Asked) -> Go {
        self.agents.busy = false;
        match asked {
            Asked::Wrong(left) => {
                self.agents.left = Some(left);
                Go::Done(self.go(page, "wrong", How::Replace, Args::default().left(left)).failed())
            }
            Asked::Dead => Go::Done(self.go("unlock", "dead", How::Clear, Args::default()).failed()),
            Asked::Not(t) => {
                let sub = if page == "agent-pass" { "ask" } else { self.at(page) };
                Go::Done(self.go(page, sub, How::Replace, Args::default()).trouble(t))
            }
            Asked::Right(_) => Go::Done(Reply::stay()),
        }
    }

    fn first_cards(&self, chains: &[u64], limit: &U256, fee: &U256, had: bool) -> Vec<Card> {
        chains.iter().map(|c| {
            let mut all = vec![Do::Register, if swaps(*c) { Do::Fee(*fee) } else { Do::Eth(U256::from_u64(ETH_FIRST)) }];
            if had {
                all.push(Do::Zero);
            }
            all.push(Do::Limit(*limit));
            Card::of(*c, all)
        }).collect()
    }

    fn to_grant(&mut self, k: &AgentKey, chains: &[u64]) -> Go {
        let (limit, fee) = (usdc_units(&k.limit).unwrap_or(U256::from_u64(LOW_LIMIT)), usdc_units(&k.fee).unwrap_or(U256::from_u64(5_000_000)));
        let c = Calls::new(For::Grant, &k.address, true, true, k.fund.clone(), self.first_cards(chains, &limit, &fee, self.agents.draft.have.is_some()));
        self.calls_begin(c);
        Go::Wait(Box::new(move |w| {
            if w.runs(w.agents.calls.job) {
                return None;
            }
            let had = w.agents.calls.cards.iter().any(|c| c.calls.iter().any(|o| matches!(o.todo, Do::Limit(_)) && !o.done && o.have.is_some_and(|h| !h.is_zero())));
            if had && !w.agents.calls.had() {
                for c in &mut w.agents.calls.cards {
                    let Some(at) = c.calls.iter().position(|o| matches!(o.todo, Do::Limit(_)) && !o.done && o.have.is_some_and(|h| !h.is_zero())) else { continue };
                    let have = c.calls[at].have;
                    c.calls.insert(at, crate::agent_calls::One { todo: Do::Zero, done: false, base: None, have, asked_ms: 0 });
                }
            }
            let sub = w.grant_state();
            Some(Go::Done(w.go("agent-grant", sub, How::Clear, Args::default())))
        }))
    }

    fn builds(&mut self) -> Go {
        let d = self.agents.draft.clone();
        let Some(seat) = d.seat else { return Go::Done(Reply::stay().failed()) };
        let pair = self.pair_ok().filter(|p| p.seat == seat).map(|p| (p.half, p.id.clone()));
        if d.after == After::Again {
            let Some(mut k) = self.agent_now(seat).cloned() else { return Go::Done(Reply::stay().failed()) };
            k.pair = pair.or(k.pair);
            return self.keeps(k, |w, k| {
                if k.stage == Stage::Made {
                    return w.starts_register(k, After::Make, true);
                }
                w.shows_line(&k)
            });
        }
        let i = self.next_index(seat);
        let Some((address, _)) = self.agent_at(seat, i) else { return Go::Done(Reply::default().trouble(Trouble::new("E_WEB_VAULT", "words"))) };
        let to = d.to.to_ascii_lowercase();
        let mut chains = d.nets.clone();
        chains.sort_unstable();
        chains.dedup();
        let k = AgentKey { payout: to.clone(), fund: (seat == Seat::Seller).then_some(to), chains: chains.clone(), at: self.secs(), pair, limit: d.limit.clone(), fee: d.fee.clone(), ..AgentKey::new(seat, i, address) };
        self.keeps(k, move |w, k| if seat == Seat::Seller { w.to_grant(&k, &chains) } else { w.starts_register(k, After::Make, true) })
    }

    pub(crate) fn keeps(&mut self, k: AgentKey, then: impl FnOnce(&mut Web, AgentKey) -> Go + 'static) -> Go {
        match self.agent_change(&k) {
            Ok(c) => Go::Save(vec![c], Box::new(move |w, took| {
                w.agents.busy = false;
                if !took {
                    return Go::Done(Reply::stay().trouble(unstored()));
                }
                w.takes_agent(k.clone());
                then(w, k)
            })),
            Err(l) => Go::Done(Reply::stay().trouble(l.into())),
        }
    }

    fn shows_line(&mut self, k: &AgentKey) -> Go {
        self.agents.sent = false;
        let Some(line) = self.line_of(k) else {
            let sub = self.keys_state();
            return Go::Done(self.go("agent-keys", sub, How::Clear, Args::default()).failed());
        };
        self.agents.line = Some((k.address.clone(), line));
        self.set("agent-done", "");
        let sub = self.done_sub();
        Go::Done(self.go("agent-done", sub, How::Clear, Args::default()))
    }

    fn starts_register(&mut self, k: AgentKey, after: After, first: bool) -> Go {
        self.agents.draft.seat = Some(k.seat);
        self.agents.draft.after = after;
        self.agents.reg = Some(Reg { key: k, first, state: "", why: None, job: None });
        self.registers();
        Go::Done(self.go("agent-register", "", How::Clear, Args::default()))
    }

    fn register_body(&self, k: &AgentKey, first: bool) -> Option<(String, Vec<u8>)> {
        let (market, host) = (self.site.as_ref()?.market.clone()?, self.market_host()?);
        let host = host.split(':').next()?.to_string();
        let (owner, secret) = self.owner_at(k.seat, k.i)?;
        let t = k.terms();
        let said = t.register_text(&host, &owner);
        let own = ag::signed(&secret, &said)?;
        let sig = if first { Some(ag::signed(&*self.agent_at(k.seat, k.i)?.1, &said)?) } else { None };
        Some((format!("{market}{}", lit::PATH_AGENT_KEYS), ag::register_body(&t, &owner, sig.as_deref(), &own)))
    }

    fn posts_key(&mut self, k: &AgentKey, first: bool, then: impl FnOnce(&mut Web, Result<(), (&'static str, &'static str)>) + 'static) -> Option<u64> {
        let Some((url, body)) = self.register_body(k, first) else {
            then(self, Err(("fail", "key")));
            return None;
        };
        let t = k.terms();
        let ahead = self.lists.on.values().filter_map(|s| Some((s.read.as_ref()?.listed.now?, s.at_ms / 1_000))).map(|(n, at)| n.abs_diff(at)).min().is_some_and(|d| d > CLOCK_SECS);
        Some(self.post(&url, body, WITHIN_MS, move |w, h| {
            let said = match h {
                Heard::Said(200..=299, b) => {
                    let same = read_raw(&b).ok().is_some_and(|v| str_of(&v, "address").is_some_and(|a| a.eq_ignore_ascii_case(&t.address)) && str_of(&v, "payout").is_some_and(|p| p.eq_ignore_ascii_case(&t.payout)));
                    if same { Ok(()) } else { Err(("fail", "answer")) }
                }
                Heard::Said(400, _) if ahead => Err(("clock", "clock")),
                Heard::Said(400, _) => Err(("fail", "chain")),
                Heard::Said(409, _) => Err(("fail", "taken")),
                Heard::Said(403, _) => Err(("fail", "order")),
                _ => Err(("fail", "down")),
            };
            then(w, said);
            w.stir = true;
        }))
    }

    fn registers(&mut self) {
        let Some(mut r) = self.agents.reg.clone().filter(|r| r.job.is_none()) else { return };
        r.key.at = self.secs().max(r.key.at);
        (r.state, r.why) = ("", None);
        self.agents.reg = Some(r.clone());
        let job = self.posts_key(&r.key, r.first, |w, said| w.registered(said));
        if let Some(x) = self.agents.reg.as_mut().filter(|_| job.is_some()) {
            x.job = job;
        }
    }

    fn registered(&mut self, said: Result<(), (&'static str, &'static str)>) {
        let Some(r) = self.agents.reg.as_mut() else { return };
        r.job = None;
        if let Err((state, why)) = said {
            (r.state, r.why) = (state, Some(why));
            if self.is_here("agent-register") {
                let x = self.go("agent-register", state, How::Replace, Args::default()).failed();
                self.leads(x);
            }
            return;
        }
        let mut k = r.key.clone();
        k.stage = Stage::On;
        k.chains.extend(k.adding.drain(..));
        k.chains.sort_unstable();
        k.chains.dedup();
        let after = self.agents.draft.after;
        self.agent_becomes(k.clone(), move |w, took| {
            if !took {
                if let Some(r) = w.agents.reg.as_mut() {
                    (r.state, r.why) = ("fail", Some("store"));
                }
                let x = w.go("agent-register", "fail", How::Replace, Args::default()).trouble(unstored());
                return w.leads(x);
            }
            w.agents.reg = None;
            w.agents.read.clear();
            let go = if after == After::Net { w.shows_change(&k, "agent-net", "done") } else { w.shows_line(&k) };
            if let Go::Done(r) = go {
                w.leads(r);
            }
        });
    }

    fn shows_change(&mut self, k: &AgentKey, page: &'static str, sub: &'static str) -> Go {
        self.agents.line = self.change_line(k).map(|l| (k.address.clone(), l));
        Go::Done(self.go(page, sub, How::Replace, Args::default()))
    }

    fn change_failed(&mut self, page: &'static str, why: &'static str) -> Go {
        self.agents.draft.failed = Some(why);
        Go::Done(self.go(page, "fail", How::Replace, Args::default()).failed())
    }

    fn saves_to(&mut self, to: String, pin: Secret) -> Option<Go> {
        let k = self.cur()?.clone();
        let at = to.trim().to_ascii_lowercase();
        self.agents.draft.to = to.trim().to_string();
        let bad = if !ag::is_address(&at) { Some("bad") } else if self.is_ours(&at) { Some("own") } else { None };
        if let Some(b) = bad {
            return Some(Go::Done(self.go("agent-change", b, How::Replace, Args::default()).failed()));
        }
        self.set("agent-change", "busy");
        Some(self.ask(pin, move |w, asked| {
            if !matches!(asked, Asked::Right(_)) {
                return w.wrong_pin("agent-change", asked);
            }
            let refill = k.payout.is_empty();
            let fund = if k.seat == Seat::Seller && refill { Some(at.clone()) } else { k.fund.clone() };
            let new = AgentKey { payout: at, fund, at: w.secs().max(k.at + 1), relock: k.seat == Seat::Seller, ..k };
            let (sent, slot) = (new.clone(), std::rc::Rc::new(std::cell::RefCell::new(None)));
            let put = slot.clone();
            w.posts_key(&new, false, move |_, said| *put.borrow_mut() = Some(said));
            Go::Wait(Box::new(move |_| {
                let said = slot.borrow_mut().take()?;
                let k = sent.clone();
                Some(Go::Then(Box::new(move |w| match said {
                    Err((_, why)) => w.change_failed("agent-change", why),
                    Ok(()) => w.keeps(k, |w, k| w.shows_change(&k, "agent-change", if k.seat == Seat::Seller { "done-shop" } else { "done" })),
                })))
            }))
        }))
    }

    fn saves_nets(&mut self, nets: Vec<u64>, pin: Secret) -> Option<Go> {
        let k = self.cur()?.clone();
        let sells = self.sells();
        let more: Vec<u64> = nets.into_iter().filter(|c| !k.chains.contains(c) && sells.contains(c)).collect();
        self.agents.draft.nets = more.clone();
        if more.is_empty() {
            return Some(Go::Done(self.go("agent-net", "none", How::Replace, Args::default()).failed()));
        }
        self.agents.added = more.clone();
        self.set("agent-net", "busy");
        Some(self.ask(pin, move |w, asked| {
            if !matches!(asked, Asked::Right(_)) {
                return w.wrong_pin("agent-net", asked);
            }
            if k.seat == Seat::Seller {
                let new = AgentKey { adding: more.clone(), ..k };
                return w.keeps(new, move |w, k| {
                    w.agents.draft.after = After::Net;
                    w.to_grant(&k, &more)
                });
            }
            let mut chains = [k.chains.clone(), more].concat();
            chains.sort_unstable();
            let new = AgentKey { chains, at: w.secs().max(k.at + 1), ..k };
            let (sent, slot) = (new.clone(), std::rc::Rc::new(std::cell::RefCell::new(None)));
            let put = slot.clone();
            w.posts_key(&new, false, move |_, said| *put.borrow_mut() = Some(said));
            Go::Wait(Box::new(move |_| {
                let said = slot.borrow_mut().take()?;
                let k = sent.clone();
                Some(Go::Then(Box::new(move |w| match said {
                    Err((_, why)) => w.change_failed("agent-net", why),
                    Ok(()) => w.keeps(k, |w, k| {
                        w.agents.read.clear();
                        w.sync(true);
                        w.shows_change(&k, "agent-net", "done")
                    }),
                })))
            }))
        }))
    }

    pub(crate) fn agenting(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        if !here.starts_with("agent-") {
            return None;
        }
        if here == "agent-wallet" {
            return self.wallet_steps(name, args);
        }
        let to_keys = |w: &mut Web, how| {
            let sub = w.keys_state();
            w.weighs_keys(false);
            Some(Go::Done(w.go("agent-keys", sub, how, Args::default())))
        };
        let pin = || Secret::new(str_of(args, "pin").unwrap_or_default());
        match (here, name) {
            ("agent-link", "agent-link-go") if self.link_state().is_empty() => {
                let seat = self.pair_ok()?.seat;
                self.draft_for(seat);
                let sub = self.make_state();
                return Some(Go::Done(self.go("agent-make", sub, How::Replace, Args::default())));
            }
            (_, "agent-to-grok") => {
                let line = self.agents.line.clone().filter(|_| ["agent-done", "agent-line", "agent-change", "agent-net"].contains(&here)).map(|(_, l)| l);
                if here == "agent-done" {
                    self.agents.sent = true;
                    let Some(Go::Done(r)) = self.grok_back(line.as_deref()) else { return None };
                    let to = self.go("agent-done", "sent", How::Replace, Args::default());
                    return Some(Go::Done(Reply { leave: r.leave, ..to }));
                }
                return self.grok_back(line.as_deref());
            }
            _ if self.standing() != Standing::Open || !self.has_market() => return None,
            _ => {}
        }
        match (here, name) {
            ("agent-link", "agent-have-go") => {
                let seat = self.pair_ok()?.seat;
                self.draft_for(seat);
                if str_of(args, "v").as_deref() == Some("same") {
                    self.agents.draft.after = After::Again;
                    return Some(Go::Done(self.go("agent-pass", "ask", How::Push, Args::default())));
                }
                self.agents.draft.rebuild = true;
                let sub = self.stop_sub();
                Some(Go::Done(self.go("agent-stop", sub, How::Push, Args::default())))
            }
            ("agent-make", "agent-addr") => {
                let a = str_of(args, "a").unwrap_or_default().trim().to_string();
                let ours = self.is_ours(&a);
                let d = &mut self.agents.draft;
                (d.have, d.limit_bad) = (None, false);
                d.why = if a.is_empty() { None } else if !ag::is_address(&a.to_ascii_lowercase()) { Some("bad") } else if ours { Some("own") } else { None };
                d.to = a.clone();
                let (shop, nets) = (d.seat == Some(Seat::Seller), d.nets.clone());
                let ok = d.why.is_none();
                let show = |w: &mut Web| {
                    let sub = w.make_state();
                    w.go("agent-make", sub, How::Replace, Args::default())
                };
                if !shop || !ok || a.is_empty() {
                    let r = show(self);
                    return Some(Go::Done(if ok { r } else { r.failed() }));
                }
                let on: Vec<_> = nets.iter().filter_map(|c| Some((self.on(*c)?, usdc_of(*c)?))).collect();
                let slot = self.read_into(move || on.iter().filter_map(|(on, u)| crate::agent_calls::allowance(on, u, &a)).find(|h| !h.is_zero()));
                Some(Go::Wait(Box::new(move |w| {
                    let got = slot.take()?;
                    w.agents.draft.have = got.flatten().map(|h| w.usdc_said(&h));
                    let sub = w.make_state();
                    Some(Go::Done(w.go("agent-make", sub, How::Replace, Args::default())))
                })))
            }
            ("agent-make", "agent-next") => {
                let sells = self.sells();
                let nets: Vec<u64> = arr_of(args, "nets").iter().filter_map(Raw::as_u64).filter(|c| sells.contains(c) && usdc_of(*c).is_some()).collect();
                let d = &mut self.agents.draft;
                if d.to.is_empty() || d.why.is_some() || nets.is_empty() {
                    return Some(Go::Done(Reply::stay().failed()));
                }
                d.nets = nets;
                if d.seat == Some(Seat::Seller) {
                    d.limit = str_of(args, "limit").unwrap_or_default();
                    d.fee = str_of(args, "fee").unwrap_or_default();
                    d.limit_bad = usdc_units(&d.limit).is_none();
                    if d.limit_bad || usdc_units(&d.fee).is_none() {
                        d.limit_bad = true;
                        return Some(Go::Done(self.go("agent-make", "shop-limit", How::Replace, Args::default()).failed()));
                    }
                }
                self.agents.left = None;
                Some(Go::Done(self.go("agent-pass", "ask", How::Push, Args::default())))
            }
            ("agent-pass", "agent-build") => {
                self.agents.busy = true;
                self.set("agent-pass", "busy");
                Some(self.ask(pin(), |w, asked| match asked {
                    Asked::Right(_) => w.builds(),
                    other => w.wrong_pin("agent-pass", other),
                }))
            }
            ("agent-grant", "agent-send" | "agent-switch") => {
                self.calls_go();
                let sub = self.grant_state();
                Some(Go::Done(self.go("agent-grant", sub, How::Replace, Args::default())))
            }
            ("agent-grant", "agent-seen") => {
                self.calls_look(None);
                let sub = self.grant_state();
                Some(Go::Done(self.go("agent-grant", sub, How::Replace, Args::default())))
            }
            ("agent-grant" | "agent-topup" | "agent-stopping", "agent-open-app") => {
                if here == "agent-topup" {
                    self.topup_calls(None);
                }
                self.agents.app_for = PAGES.into_iter().find(|p| *p == here)?;
                if self.errand_link().is_empty() {
                    return Some(Go::Done(Reply::stay().failed()));
                }
                Some(Go::Done(self.go("agent-app", "", How::Push, Args::default())))
            }
            ("agent-app", "agent-app-go") => {
                let app = str_of(args, "app")?;
                let (link, site) = (self.errand_link(), self.site_name());
                let leave = crate::agent_calls::deep(&app, &link, &site)?;
                let c = &mut self.agents.calls;
                (c.now, c.began, c.at_ms) = (Some("wait"), true, self.now_ms);
                let to = self.agents.app_for;
                let sub = self.agent_live(to).unwrap_or("");
                let r = self.go(to, sub, How::Replace, Args::default());
                Some(Go::Done(Reply { leave: Some(leave), ..r }))
            }
            ("agent-grant", "agent-granted") => {
                let k = self.cur().filter(|_| self.agents.calls.done())?.clone();
                let (after, first) = if k.adding.is_empty() { (After::Make, true) } else { (After::Net, false) };
                let mut sent = k.clone();
                if !sent.adding.is_empty() {
                    sent.chains.extend(sent.adding.clone());
                    sent.chains.sort_unstable();
                    sent.at = self.secs().max(k.at + 1);
                }
                Some(self.starts_register(sent, after, first))
            }
            ("agent-grant" | "agent-register", "agent-leave") => to_keys(self, How::Replace),
            ("agent-register", "agent-reg-again") => {
                self.registers();
                Some(Go::Done(self.go("agent-register", "", How::Replace, Args::default())))
            }
            ("agent-done", "agent-bind") => {
                let url = self.cur().and_then(|k| self.market_page(k))?;
                let r = self.go("agent-done", "shop-bound", How::Replace, Args::default());
                Some(Go::Done(Reply { leave: Some(url), ..r }))
            }
            ("agent-done", "agent-finish") => to_keys(self, How::Clear),
            ("agent-keys", "refresh") => {
                self.fetch_agents();
                self.weighs_keys(true);
                self.sync(false);
                Some(Go::Wait(Box::new(|w| {
                    if w.runs(w.agents.job) {
                        return None;
                    }
                    let sub = w.keys_state();
                    Some(Go::Done(w.go("agent-keys", sub, How::Replace, Args::default())))
                })))
            }
            ("agent-keys" | "agent-change" | "agent-stopping", "agent-relock") => {
                let k = self.agent_now(Seat::Seller).or_else(|| self.cur())?.clone();
                let url = self.market_page(&k)?;
                if k.relock {
                    self.agent_becomes(AgentKey { relock: false, ..k }, |_, _| {});
                }
                Some(Go::Done(Reply { leave: Some(url), ..Reply::stay() }))
            }
            ("agent-keys", "agent-grant-go") => {
                let k = self.agents.keys.iter().find(|k| k.stage == Stage::Made || (k.stage != Stage::Stopped && !k.adding.is_empty()))?.clone();
                self.draft_for(k.seat);
                if k.seat == Seat::Buyer {
                    return Some(self.starts_register(k, After::Make, true));
                }
                let chains = if k.adding.is_empty() { k.chains.clone() } else { k.adding.clone() };
                Some(self.to_grant(&k, &chains))
            }
            ("agent-keys", "agent-stop-on") => {
                let k = self.agents.keys.iter().find(|k| k.stage == Stage::Stopping)?.clone();
                self.draft_for(k.seat);
                Some(self.stop_resumes(k))
            }
            ("agent-keys", "agent-open") => {
                let seat = seat_word(&str_of(args, "seat")?)?;
                let what = str_of(args, "what")?;
                self.draft_for(seat);
                let k = self.cur()?.clone();
                let page = match what.as_str() {
                    "change" => "agent-change",
                    "net" => "agent-net",
                    "stop" => "agent-stop",
                    "line" => {
                        self.agents.line = self.line_of(&k).map(|l| (k.address.clone(), l));
                        if self.agents.line.is_none() {
                            return Some(Go::Done(Reply::stay().failed()));
                        }
                        return Some(Go::Done(self.go("agent-line", k.word(), How::Push, Args::default())));
                    }
                    "fee" | "limit" => {
                        let chain = k.chains.first().copied()?;
                        let asked = Topup { what: if what == "fee" { Top::Fee } else { Top::Limit }, chain, key: k.address.clone(), order: None };
                        self.topup_for(asked, "keys");
                        let sub = self.topup_sub();
                        return Some(Go::Done(self.go("agent-topup", sub, How::Push, Args::default())));
                    }
                    _ => return None,
                };
                self.settle_agents(page);
                let sub = self.arrive_agents(page)?.1;
                Some(Go::Done(self.go(page, sub, How::Push, Args::default())))
            }
            ("agent-change", "agent-save-to") => self.saves_to(str_of(args, "to").unwrap_or_default(), pin()),
            ("agent-net", "agent-net-save") => self.saves_nets(arr_of(args, "nets").iter().filter_map(Raw::as_u64).collect(), pin()),
            ("agent-topup", _) => self.topup_steps(name, args),
            ("agent-stop" | "agent-stopping" | "agent-stopped", _) => self.stop_steps(here, name, args),
            _ => None,
        }
    }

    pub(crate) fn site_name(&self) -> String {
        self.site.as_ref().and_then(|s| s.home.as_deref()).map(crate::checkout::host_of).unwrap_or_else(|| self.market_host().unwrap_or_default())
    }

    pub(crate) fn again_from_start(&mut self, seat: Seat) -> Go {
        self.draft_for(seat);
        let sub = self.make_state();
        Go::Done(self.go("agent-make", sub, How::Clear, Args::default()))
    }

    fn key_out(&self, k: &AgentKey) -> Out {
        let limit = (k.seat == Seat::Seller).then(|| self.sum_of(k, |p| p.limit)).flatten();
        let all = self.sells();
        obj(vec![
            ("address", text(k.address.clone())),
            ("fee", maybe(self.fee_said(k), text)),
            ("full", Out::B(all.iter().all(|c| k.chains.contains(c)))),
            ("limit", maybe(limit, |l| text(self.usdc_said(&l)))),
            ("low", Out::B(k.seat == Seat::Seller && self.limit_low(k))),
            ("nets", self.names_on(&k.chains)),
            ("orders", maybe(self.open_orders(k).filter(|_| !self.agents.unread), Out::N)),
            ("seat", text(k.word())),
            ("to", text(k.payout.clone())),
        ])
    }

    pub(crate) fn agent_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let d = &self.agents.draft;
        let seat = text(word_of(d.seat.unwrap_or(Seat::Buyer)));
        let line = || self.agents.line.as_ref().map(|(_, l)| l.clone());
        match screen {
            "agent-link" => {
                let pair = self.agents.pair.as_ref().and_then(|p| p.as_ref().ok());
                let key = pair.and_then(|p| self.agent_now(p.seat)).map(|k| obj(vec![("address", text(k.address.clone())), ("nets", self.names_on(&k.chains)), ("orders", Out::N(self.open_orders(k).unwrap_or(0))), ("to", text(k.payout.clone()))]));
                vec![("key", maybe(key, |k| k)), ("seat", text(word_of(pair.map_or(Seat::Buyer, |p| p.seat))))]
            }
            "agent-make" => vec![("make", obj(vec![
                ("fee", text(d.fee.clone())),
                ("have", maybe(d.have.clone(), text)),
                ("limit", text(d.limit.clone())),
                ("limitBad", Out::B(d.limit_bad)),
                ("nets", self.nets_out(&d.nets, &[])),
                ("seat", seat),
                ("to", text(d.to.clone())),
                ("why", maybe(d.why, text)),
            ]))],
            "agent-pass" => vec![("again", Out::B(d.after == After::Again))],
            "agent-grant" => {
                let c = &self.agents.calls;
                let link = self.errand_link();
                let stop = c.stop.map(|s| if s == "account" { "refused" } else { s });
                vec![("grant", obj(vec![
                    ("account", Out::B(c.stop == Some("account"))),
                    ("all", Out::B(c.all)),
                    ("cards", self.cards_out(c.wallet.as_deref())),
                    ("code", code(&link)),
                    ("count", Out::N(c.count() as u64)),
                    ("left", Out::N(c.left() as u64)),
                    ("link", text(link)),
                    ("mode", text(if self.once() { "once" } else { "each" })),
                    ("now", maybe(c.now, text)),
                    ("stop", maybe(stop, text)),
                    ("way", text(self.way_out())),
                ]))]
            }
            "agent-app" => vec![("link", text(self.errand_link()))],
            "agent-wallet" => self.wallet_fields(),
            "agent-register" => vec![("seat", text(word_of(self.agents.reg.as_ref().map_or(Seat::Buyer, |r| r.key.seat)))), ("why", maybe(self.agents.reg.as_ref().and_then(|r| r.why), text))],
            "agent-done" | "agent-line" => vec![("address", text(self.agents.line.as_ref().map(|(a, _)| a.clone()).unwrap_or_default())), ("line", text(line().unwrap_or_default())), ("seat", seat)],
            "agent-keys" => {
                let all: Vec<&AgentKey> = [Seat::Buyer, Seat::Seller].into_iter().filter_map(|s| self.agent_now(s)).collect();
                let bar = self.keys_bar();
                let still = all.iter().find(|k| k.stage == Stage::Stopping).map(|k| self.names_on(&k.chains.iter().copied().filter(|c| !k.moved.contains(c)).collect::<Vec<_>>()));
                let left = (bar == Some("unfinished")).then(|| match self.agents.calls.for_ {
                    For::Grant if self.agents.calls.count() > 0 => self.agents.calls.left() as u64,
                    _ => 1,
                });
                vec![("bar", maybe(bar, text)), ("keys", Out::A(all.iter().map(|k| self.key_out(k)).collect())), ("left", maybe(left, Out::N)), ("still", maybe(still, |s| s))]
            }
            "agent-change" => {
                let k = self.cur();
                let done = self.at("agent-change").starts_with("done");
                vec![("change", obj(vec![("line", maybe(line().filter(|_| done), text)), ("now", maybe(k.map(|k| k.payout.clone()).filter(|p| !p.is_empty()), text)), ("seat", seat), ("to", text(d.to.clone())), ("why", maybe(d.failed, text))]))]
            }
            "agent-net" => {
                let had = self.cur().map(|k| k.chains.clone()).unwrap_or_default();
                let done = self.at("agent-net") == "done";
                vec![("net", obj(vec![("added", if done { self.names_on(&self.agents.added) } else { Out::A(Vec::new()) }), ("line", maybe(line().filter(|_| done), text)), ("nets", self.nets_out(&d.nets, &had)), ("seat", seat), ("why", maybe(d.failed, text))]))]
            }
            "agent-topup" => vec![("top", self.topup_out())],
            _ => self.stop_fields(screen),
        }
    }

    pub(crate) fn topup_for(&mut self, asked: Topup, then: &'static str) {
        if let Some(j) = self.agents.top_job.take() {
            self.drop_job(j);
        }
        let limit = self.agent_by(&asked.key).map(|k| k.limit.clone()).filter(|l| usdc_units(l).is_some()).unwrap_or_else(|| LIMIT_DEFAULT.into());
        self.agents.top = Some(TopNow { asked, then, amount: U256::ZERO, state: "loading", due: None, order: None, limit, coin: None });
        self.agents.calls = Calls::default();
        self.topup_reads(true);
    }

    fn topup_sub(&self) -> &'static str {
        let Some(t) = &self.agents.top else {
            return match &self.agents.asked_top {
                Some(Err(())) => "unknown",
                Some(Ok(t)) if self.tops_up(t).is_none() => "unknown",
                _ => "loading",
            };
        };
        let c = &self.agents.calls;
        let what = t.asked.what.word();
        if t.state != "ask" {
            return t.state;
        }
        match (c.now, c.stop) {
            (Some("ask"), _) => "asking",
            (Some(_), _) => "waiting",
            (None, Some(_)) => "refused",
            _ => match what {
                "lf" => "lf",
                "fee" => "fee",
                _ => "limit",
            },
        }
    }

    pub(crate) fn topup_reads(&mut self, anew: bool) {
        if self.agents.top.is_none() {
            let Some(Ok(t)) = self.agents.asked_top.clone() else { return };
            if self.tops_up(&t).is_none() {
                return;
            }
            self.topup_for(t, "grok");
            return;
        }
        if self.runs(self.agents.top_job) || (!anew && self.agents.top.as_ref().is_some_and(|t| t.state != "loading" && t.state != "unread")) {
            return;
        }
        let Some(t) = self.agents.top.clone() else { return };
        let fund = self.tops_up(&t.asked).map(|k| k.fund.clone());
        let Some((fund, on)) = fund.zip(self.on(t.asked.chain)) else {
            if let Some(t) = self.agents.top.as_mut() {
                t.state = "unknown";
            }
            return;
        };
        let (asked, ours) = (t.asked.clone(), self.acts_for(t.asked.chain, &t.asked.key).unwrap_or_default());
        let of = asked.clone();
        let job = self.read(move || read_top(&on, &asked, &ours, fund.as_deref()), move |w, said| {
            w.agents.top_job = None;
            if w.agents.top.as_ref().is_none_or(|t| t.asked != of) {
                return;
            }
            w.topup_read(said.unwrap_or(Err("unread")));
            w.stir = true;
        });
        self.agents.top_job = Some(job);
    }

    fn topup_read(&mut self, said: Result<TopRead, &'static str>) {
        let Some(mut t) = self.agents.top.clone() else { return };
        match said {
            Err(s) => t.state = s,
            Ok(r) => {
                t.state = match t.asked.what {
                    Top::Lf if r.need.is_zero() => "enough",
                    Top::Lf if r.late => "passed",
                    _ => "ask",
                };
                (t.due, t.coin) = (r.due, r.coin);
                t.amount = match t.asked.what {
                    Top::Lf => r.need,
                    Top::Fee if swaps(t.asked.chain) => U256::from_u64(FEE_TOP),
                    Top::Fee => U256::from_u64(ETH_TOP),
                    Top::Limit => r.need,
                };
                t.order = r.order.as_ref().map(|i| {
                    let e = self.entries().into_iter().find(|e| e.instance().eq_ignore_ascii_case(i));
                    let token = e.as_ref().map(|e| e.token()).unwrap_or_default();
                    (i.clone(), e.as_ref().map(|e| self.title_of(e)).unwrap_or_else(|| crate::orders::title_said("", self.lang)), eravon_literals::constants::order_number(t.asked.chain, i), e.as_ref().map(|e| e.money(&token, self.lang).shown(&e.amount())).unwrap_or_default())
                });
            }
        }
        self.agents.top = Some(t);
        if self.agents.top.as_ref().is_some_and(|t| t.state == "ask") && self.agents.calls.cards.is_empty() {
            self.topup_calls(None);
        }
    }

    fn topup_calls(&mut self, limit: Option<U256>) {
        let Some(t) = self.agents.top.clone() else { return };
        if self.agents.calls.for_ == For::Top && !self.agents.calls.cards.is_empty() && limit.is_none() {
            return;
        }
        let Some(k) = self.tops_up(&t.asked).cloned() else { return };
        let wallet = Some(&k).map(|k| k.fund.clone().unwrap_or_else(|| k.payout.clone())).filter(|w| !w.is_empty());
        let all = match t.asked.what {
            Top::Lf => vec![Do::Lf { order: t.asked.order.clone().unwrap_or_default(), amount: t.amount }],
            Top::Fee if swaps(t.asked.chain) => vec![Do::Fee(t.amount)],
            Top::Fee => vec![Do::Eth(t.amount)],
            Top::Limit => {
                let l = limit.or_else(|| usdc_units(&t.limit)).unwrap_or(U256::from_u64(LOW_LIMIT * 10));
                if self.limit_now(&t).is_zero() { vec![Do::Limit(l)] } else { vec![Do::Zero, Do::Limit(l)] }
            }
        };
        let shop = k.seat == Seat::Seller;
        let mut card = Card::of(t.asked.chain, all);
        if let Some((token, decimals)) = t.coin {
            (card.token, card.decimals) = (token, decimals);
        }
        if let (Top::Fee, Some(base)) = (t.asked.what, self.topup_base(&t.asked)) {
            card.calls.iter_mut().for_each(|o| o.base = Some(base));
        }
        self.calls_begin(Calls::new(For::Top, &t.asked.key, shop, false, wallet, vec![card]));
    }

    fn limit_now(&self, t: &TopNow) -> U256 {
        let seen = self.agents.calls.cards.iter().flat_map(|c| &c.calls).find(|o| matches!(o.todo, Do::Limit(_))).and_then(|o| o.have);
        seen.filter(|_| t.state == "ask").unwrap_or(t.amount)
    }

    fn topup_limit(&mut self, typed: String) -> bool {
        let Some(n) = usdc_units(&typed) else { return false };
        let Some(t) = self.agents.top.as_mut().filter(|t| t.asked.what == Top::Limit && t.state == "ask") else { return false };
        t.limit = typed;
        self.topup_calls(Some(n));
        true
    }

    fn topup_base(&self, t: &Topup) -> Option<U256> {
        let name = topup_name(t.chain, &t.key);
        let v = read_raw(&crate::safe::opened(&self.open.as_ref()?.master, self.shelf.get(&name)?, &name)?).ok()?;
        let fresh = crate::say::num_of(&v, "at").is_some_and(|at| self.secs() < at + TOPUP_SECS);
        str_of(&v, "base").and_then(|b| U256::from_dec(&b)).filter(|_| fresh)
    }

    pub(crate) fn topup_keeps(&mut self) {
        let Some(t) = self.agents.top.as_ref().filter(|t| t.asked.what == Top::Fee).map(|t| t.asked.clone()) else { return };
        let Some(base) = self.agents.calls.cards.iter().flat_map(|c| &c.calls).find_map(|o| o.base) else { return };
        if self.agents.calls.for_ != For::Top || self.agents.calls.done() || self.topup_base(&t).is_some() {
            return;
        }
        let name = topup_name(t.chain, &t.key);
        let doc = eravon_literals::json::write(&obj(vec![("at", Out::N(self.secs())), ("base", text(base.to_dec()))]));
        let Some(master) = self.open.as_ref().map(|o| o.master.clone()) else { return };
        if let Ok(b) = crate::safe::sealed(&self.host, &master, &doc, &name) {
            self.later(vec![(name, Some(b))], |_, _| {});
        }
    }

    fn topup_steps(&mut self, name: &str, args: &Raw) -> Option<Go> {
        let show = |w: &mut Web| {
            let sub = w.topup_sub();
            Some(Go::Done(w.go("agent-topup", sub, How::Replace, Args::default())))
        };
        match name {
            "agent-pay" => {
                if self.agents.top.as_ref().is_some_and(|t| t.asked.what == Top::Limit) {
                    if !self.topup_limit(str_of(args, "limit").unwrap_or_default()) {
                        return Some(Go::Done(Reply::stay().failed()));
                    }
                    return Some(Go::Wait(Box::new(move |w| {
                        if w.runs(w.agents.calls.job) {
                            return None;
                        }
                        w.agents.calls.began = true;
                        w.calls_go();
                        w.agents_moved();
                        let sub = w.topup_sub();
                        Some(Go::Done(w.go("agent-topup", sub, How::Replace, Args::default())))
                    })));
                }
                self.topup_calls(None);
                self.calls_go();
                show(self)
            }
            "agent-top-limit" if ["limit", "refused", "waiting"].contains(&self.topup_sub()) => {
                let took = self.topup_limit(str_of(args, "limit").unwrap_or_default());
                Some(Go::Done(if took { Reply::stay() } else { Reply::stay().failed() }))
            }
            "agent-top-read" => {
                if self.agents.calls.began || self.way_out() != "plug" {
                    self.calls_look(None);
                }
                self.topup_reads(true);
                Some(Go::Wait(Box::new(|w| {
                    if w.runs(w.agents.top_job) || w.runs(w.agents.calls.job) {
                        return None;
                    }
                    let sub = w.topup_sub();
                    Some(Go::Done(w.go("agent-topup", sub, How::Replace, Args::default())))
                })))
            }
            "agent-top-done" => {
                let then = self.agents.top.as_ref()?.then;
                (self.agents.top, self.agents.asked_top) = (None, None);
                self.agents.calls = Calls::default();
                self.agents.read.clear();
                if then == "stop" {
                    self.stop_goes();
                    let sub = self.stopping_sub();
                    return Some(Go::Done(self.go("agent-stopping", sub, How::Clear, Args::default())));
                }
                self.weighs_keys(true);
                let sub = self.keys_state();
                Some(Go::Done(self.go("agent-keys", sub, How::Clear, Args::default())))
            }
            _ => None,
        }
    }

    fn topup_arrives(&mut self) {
        let limit = self.agents.calls.cards.iter().flat_map(|c| &c.calls).find_map(|o| if let Do::Limit(a) = &o.todo { Some(*a) } else { None });
        let began = self.agents.calls.began;
        let Some(t) = self.agents.top.as_mut().filter(|t| t.state == "ask" && (began || t.asked.what != Top::Limit)) else { return };
        t.state = "arrived";
        let name = topup_name(t.asked.chain, &t.asked.key);
        if let Some(l) = limit {
            t.amount = l;
            let (key, typed) = (t.asked.key.clone(), t.limit.clone());
            if let Some(k) = self.agents.keys.iter().find(|k| k.address.eq_ignore_ascii_case(&key)).cloned() {
                self.agent_becomes(AgentKey { limit: typed, ..k }, |_, _| {});
            }
        }
        if self.shelf.get(&name).is_some() {
            self.later(vec![(name, None)], |_, _| {});
        }
        if self.is_here("agent-topup") {
            let r = self.go("agent-topup", "arrived", How::Replace, Args::default());
            self.leads(r);
        }
    }

    fn topup_out(&self) -> Out {
        let Some(t) = self.agents.top.as_ref().filter(|t| !["loading", "unknown"].contains(&t.state)) else { return Out::Null };
        let chain = t.asked.chain;
        let (token, decimals) = t.coin.clone().unwrap_or_else(|| (usdc_of(chain).unwrap_or_default().to_string(), Some(6)));
        let coin = Coin { chain, token: &token, decimals, lang: self.lang };
        let amount = if t.asked.what == Top::Limit { self.limit_now(t) } else { t.amount };
        let eth = t.asked.what == Top::Fee && !swaps(chain);
        let link = self.errand_link();
        let shop = self.agents.keys.iter().any(|k| k.address.eq_ignore_ascii_case(&t.asked.key) && k.seat == Seat::Seller);
        let order = t.order.as_ref().filter(|_| t.then == "grok").map(|(_, title, number, amount)| obj(vec![("amount", obj(vec![("shown", text(amount.clone()))])), ("number", text(number.clone())), ("title", text(title.clone()))]));
        obj(vec![
            ("amt", text(if eth { native(&amount.to_dec(), chain, self.lang) } else { coin.shown(&amount.to_dec()) })),
            ("code", code(&link)),
            ("due", maybe(t.due, |(at, now)| crate::fmt::due(at, now))),
            ("limit", text(t.limit.clone())),
            ("link", text(link)),
            ("net", text(self.name_on(chain))),
            ("order", maybe(order, |o| o)),
            ("seat", text(if shop { "shop" } else { "buyer" })),
            ("swap", Out::B(swaps(chain))),
            ("stop", maybe(self.agents.calls.stop, text)),
            ("then", text(t.then)),
            ("to", text(if t.asked.what == Top::Lf { t.asked.order.clone().unwrap_or_default() } else { t.asked.key.clone() })),
            ("way", text(self.way_out())),
            ("what", text(t.asked.what.word())),
        ])
    }

    pub(crate) fn seeks_agents(&mut self) {
        if self.runs(self.agents.sought) || !self.has_market() {
            return;
        }
        let Some(seed) = self.seed_bytes() else { return };
        let on: Vec<_> = self.sells().into_iter().filter_map(|c| Some((c, self.on(c)?))).collect();
        if on.is_empty() {
            return;
        }
        let job = self.read(move || crate::agents::sought(&on, &seed), |w, said| {
            w.agents.sought = None;
            let Some(Ok(found)) = said else { return };
            let had: Vec<(Seat, u32)> = w.agents.keys.iter().map(|k| (k.seat, k.i)).collect();
            let new: Vec<AgentKey> = found.into_iter().filter(|k| !had.contains(&(k.seat, k.i)) && !w.agents.keys.iter().any(|x| x.to.as_ref().is_some_and(|(i, _)| *i == k.i && x.seat == k.seat))).collect();
            let buyers = new.iter().filter(|k| k.seat == Seat::Buyer).map(|k| k.address.to_ascii_lowercase()).collect();
            w.takes_found(new, buyers);
        });
        self.agents.sought = Some(job);
    }

    fn takes_found(&mut self, mut all: Vec<AgentKey>, buyers: Vec<String>) {
        let Some(k) = all.pop() else {
            self.sync(true);
            return self.fetch_more(buyers);
        };
        self.agent_becomes(k, move |w, _| w.takes_found(all, buyers));
    }
}

pub struct TopRead {
    pub need: U256,
    pub due: Option<(u64, u64)>,
    pub late: bool,
    pub order: Option<String>,
    pub coin: Option<(String, Option<u64>)>,
}

fn read_top(on: &eravon_buyer::page::check::On, t: &Topup, ours: &str, fund: Option<&str>) -> Result<TopRead, &'static str> {
    let w = on.wire();
    if t.what == Top::Limit {
        let (usdc, fund) = usdc_of(t.chain).zip(fund).ok_or("unknown")?;
        let have = crate::agent_calls::allowance(on, usdc, fund).ok_or("unread")?;
        return Ok(TopRead { need: have, due: None, late: false, order: None, coin: None });
    }
    let Some(order) = &t.order else { return Ok(TopRead { need: U256::ZERO, due: None, late: false, order: None, coin: None }) };
    eravon_standard::chain::code_matches(&w.t, &w.table, order, &w.logic, eravon_standard::chain::CaseOf::Itself).map_err(|f| if eravon_watch::act::unread(&f.name()) { "unread" } else { "unknown" })?;
    let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let (case_id, seller, _, _) = eravon_dispute::settle::opened(&dw, order).map_err(|_| "unread")?;
    let v = eravon_dispute::view::case(&dw, order, &case_id, 0).map_err(|_| "unread")?;
    let buyer = eravon_standard::chain::stage(&w.t, &w.table, order).map_err(|_| "unread")?.value.buyer_key;
    if ![&buyer, &seller].into_iter().any(|a| a.eq_ignore_ascii_case(&t.key) || a.eq_ignore_ascii_case(ours)) {
        return Err("unknown");
    }
    if t.what != Top::Lf {
        return Ok(TopRead { need: U256::ZERO, due: None, late: false, order: Some(order.clone()), coin: None });
    }
    let fee = eravon_buyer::after_company::fee_of(&w, order, &case_id).map_err(|_| "unread")?;
    let now = eravon_standard::precheck::chain_now(&w.t, &w.table).map_err(|_| "unread")?;
    let late = v.phase != 2 || (v.window_end != 0 && now > v.window_end);
    Ok(TopRead { need: fee.need, due: (v.window_end > 0).then_some((v.window_end, now)), late, order: Some(order.clone()), coin: Some((fee.token.clone(), eravon_standard::chain::side_decimals(&w.t, &w.table, &fee.token))) })
}
