use std::sync::Arc;
use std::time::{Duration, Instant};

use eravon::json::Value;
use zikaron_anchor::node as family;
use zikaron_anchor::rest;
use zikaron_anchor::rpc::{self, Endpoint as Way};

use crate::action::OpenNode;
use crate::judge::Missing;
use crate::oneread::{pass_over, passed_over, passes_over};
use crate::transport::Transport;
use crate::trouble::{with_left, Code, Trouble, Why};
use crate::wire::W;

pub use zikaron_anchor::node::{address_said, already_taken, head_lag, next_after, node_list, node_why, refusal_of, said, said_trouble, wei, AsHeld, Endpoint, FeeReading, IndexTable, Kind, Layer, Next, NodeAddr, OneRead, Open, Reading, Refusal, Said, Wire, MAX_HEAD_LAG, SEND_BACKOFF};

pub const TX_FACTS: [&str; 5] = crate::judge::TX_FACTS;
pub const FEE_FACTS: [&str; 3] = crate::judge::BLOCK_FACTS;
pub const TIP_FACTS: [&str; 1] = zikaron_anchor::node::TIP_FACTS;

type Opened = Box<dyn Way + Send>;

thread_local! {
    static CURRENT: std::cell::RefCell<Option<OpenNode>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn opening<X>(open: OpenNode, work: impl FnOnce() -> X) -> X {
    struct Back(Option<OpenNode>);
    impl Drop for Back {
        fn drop(&mut self) {
            let was = self.0.take();
            CURRENT.with(|c| *c.borrow_mut() = was);
        }
    }
    crate::here();
    let _back = Back(CURRENT.with(|c| c.borrow_mut().replace(open)));
    work()
}

pub(crate) fn through<T: Transport, X>(t: &T, work: impl FnOnce() -> X) -> X {
    let t = t.clone();
    opening(Arc::new(move |url: &str| Some(crate::ask::way(&t, url))), work)
}

pub(crate) fn register() -> bool {
    family::open_nodes_with(Arc::new(|url: &str| match CURRENT.with(|c| c.borrow().clone()) {
        Some(open) => open(url),
        None => unnamed(url),
    }))
}

fn unnamed(url: &str) -> Option<Opened> {
    if let Some((base, _)) = rest::of_lane(url) {
        let at = family::Https::new(base).map(|_| base.to_string())?;
        return rest::Rest::open(url, move |f| layered(&at, f)).map(|r| Box::new(r) as Opened);
    }
    let ep = match eravon_net::parse(url)?.scheme {
        eravon_net::Scheme::Http => Box::new(rpc::Http::new(url)?) as Opened,
        eravon_net::Scheme::Https => Box::new(family::Https::new(url)?) as Opened,
    };
    Some(Box::new(crate::transport::Gated::over(url, ep)?))
}

static LAYER_WORDS: std::sync::OnceLock<fn(Layer, &str, &str) -> String> = std::sync::OnceLock::new();

pub fn say_layers(words: fn(Layer, &str, &str) -> String) {
    let _ = LAYER_WORDS.set(words);
    family::say_layers(words);
}

fn layered(at: &str, f: eravon_net::Fail) -> rpc::Trouble {
    let (layer, detail) = match &f {
        eravon_net::Fail::Name(x) => (Layer::Name, x),
        eravon_net::Fail::Connect(x) => (Layer::Connect, x),
        eravon_net::Fail::Handshake(x) => (Layer::Handshake, x),
        eravon_net::Fail::Certificate(x) => (Layer::Certificate, x),
        _ => return rpc::transport_said(at, &f),
    };
    let node = eravon_net::sayable(at);
    let words = LAYER_WORDS.get().map_or_else(|| format!("{node}: {detail}"), |w| w(layer, &node, detail));
    rpc::Trouble::Transport(rpc::Broke::Said(format!("{} · {words}", layer.code())))
}

pub fn endpoint_at(url: &str) -> Option<Opened> {
    crate::here();
    family::endpoint_at(url)
}

pub fn index_at(url: &str) -> Option<Opened> {
    crate::here();
    family::index_at(url)
}

pub fn read_index_table(t: IndexTable) {
    crate::here();
    family::read_index_table(t);
}

pub fn read_index_table_by_default(t: IndexTable) {
    crate::here();
    family::read_index_table_by_default(t);
}

pub fn ask(eps: &[Endpoint], method: &str, params: &Value) -> Result<Reading, Trouble> {
    crate::here();
    family::ask(eps, method, params)
}

pub fn ask_call(eps: &[Endpoint], method: &str, params: &Value) -> Result<Reading, (Trouble, bool)> {
    crate::here();
    family::ask_call(eps, method, params)
}

pub fn ask_named(eps: &[Endpoint], method: &str, params: &Value, facts: &[&str]) -> Result<Reading, Trouble> {
    crate::here();
    family::ask_named(eps, method, params, facts)
}

pub fn tx_known(urls: &[NodeAddr], chain: u64, hash: &[u8; 32]) -> bool {
    crate::here();
    family::tx_known(urls, chain, hash)
}

pub fn tx_as_held(urls: &[NodeAddr], chain: u64, tx: &str) -> AsHeld {
    crate::here();
    family::tx_as_held(urls, chain, tx)
}

pub fn head_block(eps: &[Endpoint], chain: u64) -> Result<(u64, usize), Trouble> {
    crate::here();
    family::head_block(eps, chain)
}

pub fn head_time(eps: &[Endpoint], chain: u64) -> Result<(u64, u64, usize), Trouble> {
    crate::here();
    family::head_time(eps, chain)
}

static HEARD: std::sync::Mutex<std::collections::BTreeMap<String, u64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

const CHAIN_ID: &str = "eth_chainId";

type Gave = Result<W, rpc::Trouble>;

fn ask_chain_ids(rows: Vec<String>) -> Vec<(String, Option<Gave>)> {
    let none = Value::Arr(Vec::new());
    let ask = |rows: Vec<String>| {
        let nodes: Vec<(String, Opened)> = rows.into_iter().filter_map(|u| family::endpoint_at(&u).map(|e| (u, family::one_ask(e)))).collect();
        crate::endpoints::ask_each(nodes, CHAIN_ID, &none, family::enough_for(CHAIN_ID, &none))
    };
    let mut got = ask(rows);
    let view: Vec<(String, Option<&Gave>)> = got.iter().map(|(n, a)| (n.clone(), a.as_ref())).collect();
    if family::enough_for(CHAIN_ID, &none)(&view) {
        return got;
    }
    let again: Vec<String> = got.iter().filter(|(_, a)| matches!(a, Some(Err(t)) if crate::patience::asked_again(CHAIN_ID, t))).map(|(n, _)| n.clone()).collect();
    if !again.is_empty() {
        crate::action::step_aside(crate::patience::waited(crate::patience::AGAIN_AFTER));
        for (row, a) in ask(again) {
            got.iter_mut().filter(|(n, _)| *n == row).for_each(|(_, slot)| *slot = a.clone());
        }
    }
    got
}

fn held(place: &str) -> Option<u64> {
    HEARD.lock().unwrap_or_else(|e| e.into_inner()).get(place).copied()
}

fn hear(eps: &[Endpoint]) -> Vec<String> {
    let mut asked: Vec<(String, String)> = Vec::new();
    for e in eps {
        let (row, place) = (e.url.for_transport(), e.url.place());
        if held(&place).is_none() && crate::action::unnamed(&place).is_none() && passed_over(row).is_none() && !asked.iter().any(|(p, _)| *p == place) {
            asked.push((place, row.to_string()));
        }
    }
    let mut names_none = Vec::new();
    for (row, a) in ask_chain_ids(asked.into_iter().map(|(_, r)| r).collect()) {
        let place = crate::endpoints::place_of(&row);
        if let Some(said) = &a {
            crate::action::chain_asked(&place, said);
        }
        match a.map(|a| named(&place, &a).map_err(|t| t.clone())) {
            Some(Ok(true)) | None => {}
            Some(Ok(false)) => names_none.push(place),
            Some(Err(t)) if passes_over(CHAIN_ID, &t) => pass_over(&row, &Missing::Trouble(t)),
            Some(Err(_)) => {}
        }
    }
    names_none
}

fn named<'a>(place: &str, said: &'a Gave) -> Result<bool, &'a rpc::Trouble> {
    match said {
        Ok(w) => Ok(crate::scan::chain_served(w).map(|id| HEARD.lock().unwrap_or_else(|e| e.into_inner()).insert(place.to_string(), id)).is_some()),
        Err(t) if crate::patience::lacks_the_method(CHAIN_ID, t) => Ok(false),
        Err(t) => Err(t),
    }
}

struct Told {
    id: u64,
    ep: Opened,
}

impl Way for Told {
    fn call(&mut self, method: &str, params: &Value) -> Gave {
        match method == CHAIN_ID {
            true => Ok(crate::wire::from_core(&Value::Str(format!("0x{:x}", self.id)))),
            false => self.ep.call(method, params),
        }
    }
    fn name(&self) -> String {
        self.ep.name()
    }
    fn place(&self) -> String {
        self.ep.place()
    }
}

fn tell(eps: &[Endpoint], chain: u64) {
    let told: OpenNode = Arc::new(move |url: &str| unnamed(url).map(|ep| Box::new(Told { id: chain, ep }) as Opened));
    crate::action::within(None, || {
        opening(told, || {
            for e in eps {
                let _ = family::serving(std::slice::from_ref(e), chain);
            }
        })
    });
}

struct Unheard {
    at: String,
    chain: u64,
    ep: Opened,
}

impl Unheard {
    fn heard(&mut self, within: Option<Duration>) -> Result<Duration, rpc::Trouble> {
        let (began, place) = (Instant::now(), self.ep.place());
        if held(&place).is_none() {
            let none = Value::Arr(Vec::new());
            let said = match within {
                Some(d) => self.ep.call_within(CHAIN_ID, &none, d),
                None => self.ep.call(CHAIN_ID, &none),
            };
            named(&place, &said).map_err(|t| t.clone())?;
        }
        match crate::scan::serves_another(held(&place), self.chain) {
            Some(serves) => Err(rpc::Trouble::Transport(rpc::Broke::OtherChain { node: eravon_net::sayable(&self.at), serves, chain: self.chain })),
            None => Ok(began.elapsed()),
        }
    }
}

impl Way for Unheard {
    fn call(&mut self, method: &str, params: &Value) -> Gave {
        if method != CHAIN_ID {
            self.heard(None)?;
        }
        self.ep.call(method, params)
    }
    fn call_within(&mut self, method: &str, params: &Value, within: Duration) -> Gave {
        let took = if method == CHAIN_ID { Duration::ZERO } else { self.heard(Some(within))? };
        self.ep.call_within(method, params, within.saturating_sub(took))
    }
    fn waits_out_limits(&self, method: &str) -> bool {
        self.ep.waits_out_limits(method)
    }
    fn asks_a_node(&self) -> bool {
        self.ep.asks_a_node()
    }
    fn call_batch(&mut self, asks: &[rpc::Ask<'_>]) -> Option<Result<rpc::Batched, rpc::Trouble>> {
        if let Err(t) = self.heard(None) {
            return Some(Err(t));
        }
        self.ep.call_batch(asks)
    }
    fn another(&self) -> Option<Opened> {
        Some(Box::new(Unheard { at: self.at.clone(), chain: self.chain, ep: self.ep.another()? }))
    }
    fn name(&self) -> String {
        self.ep.name()
    }
    fn place(&self) -> String {
        self.ep.place()
    }
}

pub fn balance(eps: &[Endpoint], chain: u64, who: &[u8; 20]) -> Result<(u128, Reading), Trouble> {
    crate::here();
    let mine: Vec<Endpoint> = eps.iter().filter(|e| e.chain == chain).cloned().collect();
    tell(&mine, chain);
    let _read = OneRead::open();
    let names_none = hear(&mine);
    let (mut kept, mut left, mut late) = (Vec::new(), Vec::new(), Vec::new());
    for e in mine {
        let place = e.url.place();
        let serves = held(&place);
        if let Some(serves) = crate::scan::serves_another(serves, chain) {
            left.push(Why::WrongChainNode { node: e.url.said(), serves, chain });
            continue;
        }
        if serves.is_none() && !names_none.contains(&place) {
            late.push(e.url.for_transport().to_string());
        }
        kept.push(e);
    }
    if kept.is_empty() && !left.is_empty() {
        return Err(Trouble::new(Code::WrongChain, Why::Each(left)));
    }
    let open: OpenNode = Arc::new(move |url: &str| match late.iter().any(|u| u == url) {
        true => unnamed(url).map(|ep| Box::new(Unheard { at: url.to_string(), chain, ep }) as Opened),
        false => unnamed(url),
    });
    match opening(open, || family::balance(&kept, chain, who)) {
        Ok((n, mut r)) => {
            r.unanswered.splice(0..0, left);
            Ok((n, r))
        }
        Err(t) if matches!(t.why, Why::BalanceNotText(_) | Why::BalanceNotQty(_)) => Err(t),
        Err(t) => Err(with_left(t, &left)),
    }
}

pub fn serving(eps: &[Endpoint], chain: u64) -> Result<(Vec<Endpoint>, Vec<Why>), Trouble> {
    crate::here();
    family::serving(eps, chain)
}

pub fn fee_reading(eps: &[Endpoint], chain: u64) -> FeeReading {
    crate::here();
    let r = family::fee_reading(eps, chain);
    FeeReading { fees: crate::send::Fees { gas_limit: crate::send::GAS_LIMIT, ..r.fees }, ..r }
}

pub fn forget_serving() {
    crate::read::forget_checked();
}

pub(crate) fn forget() {
    HEARD.lock().unwrap_or_else(|e| e.into_inner()).clear();
    family::forget_serving();
}
