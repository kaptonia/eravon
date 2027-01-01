use crate::fmt::{native, Coin};
use crate::purse::{Move, Said};
use crate::say::{maybe, obj, text};
use crate::web::{Args, Go, How, Reply, Web};
use eravon_buyer::agent::{Do, Errand};
use eravon_buyer::page::check::On;
use eravon_literals::constants as k7;
use eravon_literals::json::Out;
use eravon_literals::literals as lit;
use eravon_standard as a1;
use eravon_store::vault::Seat;
use eravon_terms::u256::U256;

pub const LOOK_MS: u64 = 5_000;
const ASK_AGAIN_MS: u64 = 60_000;
pub const E_NOT_THIS_WALLET: &str = "account";
pub const APPS: [&str; 7] = ["metamask", "okx", "trust", "bitget", "base", "tokenpocket", "imtoken"];

pub fn usdc_of(chain: u64) -> Option<&'static str> {
    k7::network_of(chain)?.tokens.iter().find(|t| t.symbol == "USDC").map(|t| t.address)
}

pub fn swaps(chain: u64) -> bool {
    eravon_wallet::gasless::usdc_on(chain).is_some()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum For {
    #[default]
    Grant,
    Zero,
    Top,
    Wallet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct One {
    pub todo: Do,
    pub done: bool,
    pub base: Option<U256>,
    pub have: Option<U256>,
    pub asked_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub chain: u64,
    pub token: String,
    pub decimals: Option<u64>,
    pub calls: Vec<One>,
}

#[derive(Clone, Debug, Default)]
pub struct Calls {
    pub for_: For,
    pub key: String,
    pub shop: bool,
    pub first: bool,
    pub wallet: Option<String>,
    pub cards: Vec<Card>,
    pub now: Option<&'static str>,
    pub all: bool,
    pub stop: Option<&'static str>,
    pub job: Option<u64>,
    pub at_ms: u64,
    pub began: bool,
    pub strange: Option<&'static str>,
    pub checked: bool,
    pub refund: Option<String>,
    pub guard: Option<String>,
}

impl Card {
    pub fn of(chain: u64, all: Vec<Do>) -> Card {
        Card { chain, token: usdc_of(chain).unwrap_or_default().to_string(), decimals: Some(6), calls: all.into_iter().map(|todo| One { todo, done: false, base: None, have: None, asked_ms: 0 }).collect() }
    }
}

impl Calls {
    pub fn new(for_: For, key: &str, shop: bool, first: bool, wallet: Option<String>, cards: Vec<Card>) -> Calls {
        Calls { for_, key: key.to_ascii_lowercase(), shop, first, wallet, cards, ..Calls::default() }
    }

    pub fn count(&self) -> usize {
        self.cards.iter().map(|c| c.calls.len()).sum()
    }

    pub fn left(&self) -> usize {
        self.cards.iter().flat_map(|c| &c.calls).filter(|o| !o.done).count()
    }

    pub fn done(&self) -> bool {
        !self.cards.is_empty() && self.left() == 0
    }

    pub fn had(&self) -> bool {
        self.cards.iter().any(|c| c.calls.iter().any(|o| o.todo == Do::Zero) && c.calls.len() > 1)
    }

    fn next(&self) -> Option<usize> {
        self.cards.iter().position(|c| c.calls.iter().any(|o| !o.done))
    }

    pub fn errand(&self) -> Errand {
        let on = self.cards.iter().map(|c| (c.chain, c.calls.iter().map(|o| o.todo.clone()).collect())).collect();
        Errand { key: self.key.clone(), seat: if self.shop { Seat::Seller } else { Seat::Buyer }, made: !self.first, on }
    }
}

fn std_logic() -> String {
    k7::STANDARD_TABLE.logic.to_ascii_lowercase()
}

fn move_of(c: &Card, key: &str, d: &Do) -> Option<Move> {
    let call = |c: a1::call::Call| Move { to: c.to.clone(), value: "0".into(), data: c.hex() };
    let logic = std_logic();
    match d {
        Do::Register => a1::call::accept_funding(&logic, key).ok().map(call),
        Do::Fee(a) => a1::call::erc20_transfer(&c.token, key, &a.to_be()).ok().map(call),
        Do::Eth(a) => Some(Move { to: key.to_string(), value: a.to_dec(), data: String::new() }),
        Do::Zero => a1::call::erc20_approve(&c.token, &logic, &[0u8; 32]).ok().map(call),
        Do::Limit(a) => a1::call::erc20_approve(&c.token, &logic, &a.to_be()).ok().map(call),
        Do::Lf { order, amount } => a1::call::erc20_transfer(&c.token, order, &amount.to_be()).ok().map(call),
    }
}

fn guarded(card: &Card, key: &str, picks: &[usize]) -> Option<crate::asked::Want> {
    let [k] = picks else { return None };
    let (name, to, amount) = match &card.calls.get(*k)?.todo {
        Do::Lf { order, amount } => (format!("lf-{}-{}", card.chain, order.to_ascii_lowercase()), order.clone(), *amount),
        Do::Fee(a) => (format!("fee-{}-{key}", card.chain), key.to_string(), *a),
        _ => return None,
    };
    Some(crate::asked::Want { name, token: card.token.clone(), to, amount })
}

#[derive(Clone, Debug, Default)]
pub struct Found {
    pub calls: Vec<Option<(bool, Option<U256>)>>,
    pub gas: Option<U256>,
    pub stranger: Option<&'static str>,
    pub refund: Option<String>,
    pub token: Option<(String, Option<u64>)>,
    pub need: Option<U256>,
}

fn same(a: &U256, b: &U256) -> bool {
    a.cmp_u(b) == std::cmp::Ordering::Equal
}

fn reaches(have: &U256, want: &U256) -> bool {
    have.cmp_u(want) != std::cmp::Ordering::Less
}

pub fn allowance(on: &On, token: &str, wallet: &str) -> Option<U256> {
    let w = on.wire();
    a1::chain::erc20_allowance(&w.t, &w.table, token, wallet, &std_logic()).ok().map(|r| U256::from_be(&r.value))
}

pub fn registered(on: &On, key: &str, wallet: &str) -> Option<bool> {
    let w = on.wire();
    a1::chain::funds(&w.t, &w.table, &std_logic(), key, wallet).ok().map(|r| r.value)
}

fn handed_on(on: &On, key: &str) -> Option<bool> {
    let w = on.wire();
    a1::chain::current(&w.t, &w.table, key).ok().map(|r| !r.value.eq_ignore_ascii_case(key))
}

fn holds(on: &On, token: &str, who: &str) -> Option<U256> {
    let w = on.wire();
    a1::chain::erc20_balance(&w.t, &w.table, token, who).ok().map(|r| U256::from_be(&r.value))
}

fn gas_of(on: &On, who: &str) -> Option<U256> {
    eravon_buyer::page::orders::native(on, who).ok().and_then(|n| U256::from_dec(&n))
}

fn order_read(on: &On, order: &str) -> Result<(String, String, U256), &'static str> {
    let w = on.wire();
    a1::chain::code_matches(&w.t, &w.table, order, &w.logic, a1::chain::CaseOf::Itself).map_err(|f| if eravon_watch::act::unread(&f.name()) { "unread" } else { "order" })?;
    let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let (case_id, _, _, _) = eravon_dispute::settle::opened(&dw, order).map_err(|_| "unread")?;
    let fee = eravon_buyer::after_company::fee_of(&w, order, &case_id).map_err(|_| "unread")?;
    let v = eravon_dispute::view::case(&dw, order, &case_id, 0).map_err(|_| "unread")?;
    Ok((fee.token, v.buyer_payout.to_ascii_lowercase(), fee.need))
}

pub fn found(on: &On, c: &Card, key: &str, shop: bool, wallet: Option<&str>, first: bool) -> Found {
    let mut f = Found { gas: wallet.and_then(|w| gas_of(on, w)), ..Found::default() };
    let limit = c.calls.iter().find_map(|o| if let Do::Limit(a) = &o.todo { Some(*a) } else { None });
    let given = wallet.filter(|_| c.calls.iter().any(|o| matches!(o.todo, Do::Zero | Do::Limit(_)))).map(|w| allowance(on, &c.token, w));
    let bound = c.calls.iter().any(|o| match o.todo {
        Do::Zero | Do::Limit(_) => true,
        Do::Fee(_) | Do::Eth(_) => shop,
        _ => false,
    });
    if let Some(w) = wallet.filter(|_| !first && bound) {
        f.stranger = match registered(on, key, w) {
            Some(true) => None,
            Some(false) => Some("wallet"),
            None => Some("unread"),
        };
    }
    if f.stranger.is_none() && !first && c.calls.iter().any(|o| matches!(o.todo, Do::Fee(_) | Do::Eth(_) | Do::Limit(_))) {
        f.stranger = match handed_on(on, key) {
            Some(false) => None,
            Some(true) => Some("wallet"),
            None => Some("unread"),
        };
    }
    for o in &c.calls {
        let got = match &o.todo {
            Do::Register => wallet.and_then(|w| registered(on, key, w)).map(|b| (b, None)),
            Do::Fee(a) => holds(on, &c.token, key).map(|h| (o.base.map_or(reaches(&h, a), |b| reaches(&h, &b.overflowing_add(a).0)), Some(h))),
            Do::Eth(a) => gas_of(on, key).map(|h| (o.base.map_or(reaches(&h, a), |b| reaches(&h, &b.overflowing_add(a).0)), Some(h))),
            Do::Zero => given.flatten().map(|g| (g.is_zero() || limit.is_some_and(|l| same(&l, &g)), Some(g))),
            Do::Limit(a) => given.flatten().map(|g| (same(&g, a), Some(g))),
            Do::Lf { order, .. } => match order_read(on, order) {
                Ok((token, refund, need)) => {
                    (f.token, f.refund, f.need) = (Some((token.clone(), eravon_standard::chain::side_decimals(&on.wire().t, &on.wire().table, &token))), Some(refund), Some(need));
                    Some((need.is_zero(), None))
                }
                Err(why) => {
                    f.stranger = Some(why);
                    None
                }
            },
        };
        f.calls.push(got);
    }
    f
}

pub fn deep(app: &str, url: &str, site: &str) -> Option<String> {
    let enc = crate::agent_pages::encoded(url);
    Some(match app {
        "metamask" => format!("{}{}", lit::WALLET_METAMASK, url.split_once("://").map_or(url, |x| x.1)),
        "okx" => format!("{}{}", lit::WALLET_OKX, crate::agent_pages::encoded(&format!("{}{enc}", lit::WALLET_OKX_INNER))),
        "trust" => format!("{}{enc}", lit::WALLET_TRUST),
        "bitget" => format!("{}{enc}", lit::WALLET_BITGET),
        "base" => format!("{}{enc}", lit::WALLET_BASE),
        "tokenpocket" => {
            let doc = obj(vec![("chain", text("ETH")), ("source", text(site)), ("url", text(url))]);
            format!("{}{}", lit::WALLET_TOKENPOCKET, crate::agent_pages::encoded(&String::from_utf8_lossy(&eravon_literals::json::write(&doc))))
        }
        "imtoken" => format!("{}{enc}", lit::WALLET_IMTOKEN),
        _ => return None,
    })
}

impl Web {
    pub(crate) fn way_out(&self) -> &'static str {
        if self.purse_here() {
            "plug"
        } else if self.phone {
            "phone"
        } else {
            "scan"
        }
    }

    pub(crate) fn errand_link(&self) -> String {
        let c = &self.agents.calls;
        if c.cards.is_empty() || self.agents.origin.is_empty() { String::new() } else { c.errand().link(&self.agents.origin) }
    }

    pub(crate) fn once(&self) -> bool {
        self.agents.calls.cards.iter().all(|c| self.purse_whole(c.chain) || c.calls.len() == 1)
    }

    pub(crate) fn calls_begin(&mut self, c: Calls) {
        if let Some(j) = self.agents.calls.job {
            self.drop_job(j);
        }
        self.agents.calls = c;
        self.calls_look(None);
    }

    pub(crate) fn calls_look(&mut self, then: Option<Box<dyn FnOnce(&mut Web)>>) {
        if self.runs(self.agents.calls.job) {
            return;
        }
        let c = self.agents.calls.clone();
        let all: Option<Vec<(On, Card)>> = c.cards.iter().map(|x| Some((self.on(x.chain)?, x.clone()))).collect();
        let Some(all) = all.filter(|a| !a.is_empty()) else {
            let now = self.now_ms;
            let c = &mut self.agents.calls;
            (c.strange, c.checked, c.at_ms) = (Some("unread"), false, now);
            return;
        };
        let (key, shop, wallet, first) = (c.key.clone(), c.shop, c.wallet.clone(), c.first);
        let asked = wallet.clone();
        let job = self.read(move || all.iter().map(|(on, x)| found(on, x, &key, shop, wallet.as_deref(), first)).collect::<Vec<_>>(), move |w, said| {
            if w.agents.calls.wallet != asked {
                w.agents.calls.job = None;
                return w.calls_look(then);
            }
            w.calls_found(said.unwrap_or_default());
            if let Some(f) = then {
                f(w);
            }
            w.calls_settle();
        });
        self.agents.calls.job = Some(job);
    }

    fn calls_found(&mut self, all: Vec<Found>) {
        let now = self.now_ms;
        let out = self.way_out() != "plug";
        let c = &mut self.agents.calls;
        (c.job, c.at_ms) = (None, now);
        let unread = all.is_empty() || all.iter().any(|f| f.calls.iter().any(Option::is_none)) && c.wallet.is_some();
        c.strange = if all.is_empty() { Some("unread") } else { all.iter().find_map(|f| f.stranger) };
        c.checked = c.strange.is_none() && c.wallet.is_some();
        for (card, f) in c.cards.iter_mut().zip(&all) {
            if let Some(t) = &f.token {
                (card.token, card.decimals) = t.clone();
            }
            for (o, got) in card.calls.iter_mut().zip(&f.calls) {
                if let (Do::Lf { amount, .. }, Some(n)) = (&mut o.todo, f.need.filter(|n| !n.is_zero())) {
                    *amount = n;
                }
                let Some((done, have)) = got else { continue };
                let adds = !c.first && matches!(o.todo, Do::Fee(_) | Do::Eth(_)) && o.base.is_none();
                o.done = *done && !adds;
                o.have = have.or(o.have);
                if o.base.is_none() && !o.done {
                    o.base = *have;
                }
            }
        }
        c.refund = all.iter().find_map(|f| f.refund.clone()).or(c.refund.take());
        if unread {
            c.stop = Some("unread");
        } else if c.stop == Some("unread") {
            c.stop = None;
        }
        if c.stop == Some("eth") && all.iter().any(|f| f.gas.is_some_and(|g| !g.is_zero())) {
            c.stop = None;
        }
        if c.now.is_some() && c.next().is_some_and(|i| all.get(i).and_then(|f| f.gas).is_some_and(|g| g.is_zero())) && self.purse.here && self.agents.calls.now == Some("ask") {
            self.agents.calls.stop = Some("eth");
        }
        if self.agents.calls.done() {
            (self.agents.calls.now, self.agents.calls.stop) = (None, None);
        } else if out && self.agents.calls.for_ == For::Top {
            self.agents.calls.began = true;
        }
        self.topup_keeps();
        self.stir = true;
    }

    pub(crate) fn calls_waiting(&self) -> bool {
        let c = &self.agents.calls;
        let here = ["agent-grant", "agent-wallet", "agent-topup", "agent-stopping"].into_iter().any(|p| self.is_here(p));
        here && !c.cards.is_empty() && !c.done() && c.now != Some("ask") && (c.began || c.strange == Some("unread") || self.way_out() != "plug")
    }

    pub(crate) fn calls_next(&self) -> Option<u64> {
        (self.calls_waiting() && !self.runs(self.agents.calls.job)).then(|| self.agents.calls.at_ms + LOOK_MS)
    }

    pub(crate) fn calls_looks(&mut self) {
        self.calls_guarded();
        if self.calls_next().is_some_and(|t| t <= self.now_ms) {
            self.calls_look(None);
        }
    }

    pub(crate) fn calls_go(&mut self) {
        let now = self.now_ms;
        let (whole, here, c) = (self.once(), self.purse_here(), &mut self.agents.calls);
        (c.stop, c.guard) = (None, None);
        if !here {
            c.began = true;
            return;
        }
        let Some(i) = c.next() else { return };
        let card = c.cards[i].clone();
        let (chain, key) = (card.chain, c.key.clone());
        let waiting = card.calls.iter().any(|o| !o.done && o.asked_ms > 0 && now < o.asked_ms + ASK_AGAIN_MS && matches!(o.todo, Do::Fee(_) | Do::Eth(_) | Do::Lf { .. }));
        if waiting {
            (c.now, c.began) = (Some("chain"), true);
            return;
        }
        let picks: Vec<usize> = card.calls.iter().enumerate().filter(|(_, o)| !o.done).map(|(k, _)| k).take(if whole { usize::MAX } else { 1 }).collect();
        let Some(moves) = picks.iter().map(|k| move_of(&card, &key, &card.calls[*k].todo)).collect::<Option<Vec<Move>>>() else { return };
        (c.now, c.all, c.began) = (Some("ask"), whole, true);
        for k in &picks {
            c.cards[i].calls[*k].asked_ms = now;
        }
        let from = c.wallet.clone();
        if let (Some(want), Some(on)) = (guarded(&card, &key, &picks).filter(|_| self.open.is_some()), self.on(chain)) {
            self.agents.calls.guard = Some(want.name.clone());
            self.asks_for(on, vec![want], move |w, r| {
                if r.is_err() {
                    w.agents.calls.now = Some("chain");
                }
                w.calls_guarded();
            });
            return;
        }
        self.asks_purse_from(chain, moves, from, move |w, said| {
            let c = &mut w.agents.calls;
            let fresh = |c: &mut Calls| {
                if let Some(card) = c.cards.get_mut(i) {
                    picks.iter().for_each(|k| card.calls[*k].asked_ms = 0);
                }
            };
            match said {
                Said::Sent(_) | Said::Silent => c.now = Some("chain"),
                Said::Refused => {
                    c.now = None;
                    c.stop = Some(if c.left() < c.count() { "half" } else { "refused" });
                    fresh(c);
                }
                Said::WrongChain => {
                    (c.now, c.stop) = (None, Some("chain"));
                    fresh(c);
                }
                Said::Account => {
                    (c.now, c.stop) = (None, Some(E_NOT_THIS_WALLET));
                    fresh(c);
                }
            }
            c.at_ms = w.now_ms;
            w.calls_settle();
            w.stir = true;
        });
    }

    fn calls_guarded(&mut self) {
        let Some(name) = self.agents.calls.guard.clone() else { return };
        let (now, stop) = match self.asked_word(&name) {
            "asking" => (Some("ask"), None),
            "refused" => (None, Some("refused")),
            "chain" => (None, Some("chain")),
            "account" => (None, Some(E_NOT_THIS_WALLET)),
            _ => (Some("chain"), None),
        };
        let c = &mut self.agents.calls;
        if c.done() {
            c.guard = None;
            return;
        }
        if (c.now, c.stop) != (now, stop) && c.stop != Some("unread") {
            (c.now, c.stop) = (now, stop);
            if stop.is_some() {
                c.guard = None;
                c.cards.iter_mut().flat_map(|x| &mut x.calls).for_each(|o| o.asked_ms = 0);
            }
            self.stir = true;
            self.agents_moved();
        }
    }

    fn calls_settle(&mut self) {
        let c = &self.agents.calls;
        let more = c.began && c.now == Some("chain") && c.stop.is_none() && !c.done() && self.purse_here();
        if more && c.next().is_some_and(|i| c.cards[i].calls.iter().filter(|o| !o.done).all(|o| o.asked_ms == 0)) {
            self.calls_go();
        } else if more && !self.once() && c.next().is_some_and(|i| c.cards[i].calls.iter().find(|o| !o.done).is_some_and(|o| o.asked_ms == 0)) {
            self.calls_go();
        }
        self.agents_moved();
    }

    pub(crate) fn cards_out(&self, whom: Option<&str>) -> Out {
        let c = &self.agents.calls;
        let (now, stop, all) = (c.now, c.stop, c.all);
        let first = c.cards.iter().flat_map(|x| &x.calls).position(|o| !o.done);
        let mut at = 0usize;
        Out::A(c.cards.iter().map(|card| {
            let coin = Coin { chain: card.chain, token: &card.token, decimals: card.decimals, lang: self.lang };
            let pair = card.calls.iter().any(|o| matches!(o.todo, Do::Limit(_)));
            let calls = card.calls.iter().map(|o| {
                let here = Some(at) == first;
                at += 1;
                let state = match (o.done, now, stop) {
                    (true, ..) => "done",
                    (_, Some(n), None) if all && o.asked_ms > 0 || here => if n == "ask" { "ask" } else if n == "chain" { "chain" } else { "wait" },
                    (_, _, Some(s)) if here && s != "unread" => "fail",
                    _ => "wait",
                };
                let (id, amt, addr) = match &o.todo {
                    Do::Register => ("reg", None, std_logic()),
                    Do::Fee(a) => ("fee", Some(coin.shown(&a.to_dec())), c.key.clone()),
                    Do::Eth(a) => ("fee", Some(native(&a.to_dec(), card.chain, self.lang)), c.key.clone()),
                    Do::Zero => (if pair { "zero" } else { "off" }, None, std_logic()),
                    Do::Limit(a) => ("limit", Some(coin.shown(&a.to_dec())), std_logic()),
                    Do::Lf { order, amount } => ("lf", Some(coin.shown(&amount.to_dec())), order.clone()),
                };
                let have = o.have.filter(|_| id == "zero").map(|h| coin.shown(&h.to_dec()));
                obj(vec![("addr", text(addr)), ("amt", maybe(amt, text)), ("have", maybe(have, text)), ("id", text(id)), ("state", text(state)), ("whom", maybe(whom.filter(|_| id == "reg"), |w| text(crate::fmt::short(w))))])
            }).collect();
            obj(vec![("calls", Out::A(calls)), ("chainId", Out::N(card.chain)), ("name", text(self.name_on(card.chain)))])
        }).collect())
    }

    pub(crate) fn each_sub(&self, names: [&'static str; 3]) -> &'static str {
        let c = &self.agents.calls;
        names[(c.count() - c.left()).min(2)]
    }

    pub(crate) fn wallet_sub(&self) -> &'static str {
        let c = &self.agents.calls;
        if c.cards.is_empty() {
            return "bad";
        }
        if c.done() {
            return "done";
        }
        match (c.wallet.is_some(), c.strange, c.now, c.stop) {
            (_, Some("order"), ..) => "stranger",
            (false, ..) if self.purse_here() => "connect",
            (false, ..) => "no-wallet",
            (_, Some(_), ..) => "stranger",
            (_, _, _, Some("refused")) => "refused",
            (_, _, _, Some("half")) => "half",
            (_, _, _, Some("chain")) => "wrong-chain",
            (_, _, _, Some("eth")) => "no-eth",
            (_, _, _, Some(E_NOT_THIS_WALLET)) => "connect",
            (_, _, Some("ask"), _) if c.all => "asking",
            (_, _, Some(_), _) if c.all => "sending",
            (_, _, Some(_), _) => "each-2",
            _ if c.had() => "have",
            _ if c.cards.len() > 1 => "nets",
            _ if self.once() => "ready",
            _ => "ready-each",
        }
    }

    pub(crate) fn wallet_fields(&self) -> Vec<(&'static str, Out)> {
        let c = &self.agents.calls;
        let have = c.cards.iter().filter(|_| c.had()).find_map(|card| card.calls.iter().find(|o| o.todo == Do::Zero).and_then(|o| o.have).map(|h| Coin { chain: card.chain, token: &card.token, decimals: card.decimals, lang: self.lang }.shown(&h.to_dec())));
        let now = c.now.filter(|n| *n != "wait");
        let stop = c.stop.filter(|s| *s != E_NOT_THIS_WALLET);
        vec![("wp", obj(vec![
            ("all", Out::B(c.all)),
            ("cards", self.cards_out(None)),
            ("count", Out::N(c.count() as u64)),
            ("first", Out::B(c.first)),
            ("have", maybe(have, text)),
            ("key", text(c.key.clone())),
            ("left", Out::N(c.left() as u64)),
            ("link", text(self.errand_link())),
            ("mode", text(if self.once() { "once" } else { "each" })),
            ("now", maybe(now, text)),
            ("refund", maybe(c.refund.clone(), text)),
            ("refundOther", Out::B(c.refund.as_ref().zip(c.wallet.as_ref()).is_some_and(|(r, w)| !r.eq_ignore_ascii_case(w)))),
            ("stop", maybe(stop, text)),
            ("strange", maybe(c.strange, text)),
            ("wallet", maybe(c.wallet.clone(), text)),
        ]))]
    }

    pub(crate) fn wallet_steps(&mut self, name: &str, args: &eravon_literals::json::Raw) -> Option<Go> {
        let refresh = |w: &mut Web| {
            let sub = w.wallet_sub();
            Some(Go::Done(w.go("agent-wallet", sub, How::Replace, Args::default())))
        };
        match name {
            "agent-wp-connect" => {
                let who = crate::say::str_of(args, "a").or_else(|| self.purse.who.clone()).map(|a| a.trim().to_ascii_lowercase()).filter(|a| eravon_buyer::agent::is_address(a));
                let Some(who) = who else {
                    let sub = self.wallet_sub();
                    return Some(Go::Done(self.go("agent-wallet", sub, How::Replace, Args::default()).failed()));
                };
                let c = &mut self.agents.calls;
                (c.wallet, c.stop, c.checked) = (Some(who), None, false);
                if let Some(j) = self.agents.calls.job.take() {
                    self.drop_job(j);
                }
                self.calls_look(None);
                Some(Go::Wait(Box::new(move |w| {
                    if w.runs(w.agents.calls.job) {
                        return None;
                    }
                    let sub = w.wallet_sub();
                    Some(Go::Done(w.go("agent-wallet", sub, How::Replace, Args::default())))
                })))
            }
            "agent-wp-go" | "agent-switch" => {
                if !self.agents.calls.checked {
                    return Some(Go::Done(Reply::stay().failed()));
                }
                self.calls_go();
                refresh(self)
            }
            _ => None,
        }
    }
}
