use crate::fmt::native;
use crate::reads::Heard;
use crate::say::{fill, list, maybe, num_of, obj, say, str_of, text, Lang, Word as W};
use crate::shelf::Change;
use crate::web::{unstored, Args, Go, How, Reply, Standing, Web};
use eravon_buyer::deskops::said::Said;
use eravon_buyer::page::orders::{purse, Purse};
use eravon_literals::constants as k7;
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_standard::tokens;
use std::collections::BTreeMap;

pub const NODES: &str = "nodes/";
const WITHIN_MS: u64 = 6_000;
const EVERY_MOST: u64 = 99_999;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Testing,
    Good { height: u64, ms: u64 },
    Behind { height: u64, ms: u64 },
    Other,
    Late,
    Down,
}

impl Test {
    fn word(self) -> &'static str {
        match self {
            Test::Testing => "testing",
            Test::Good { .. } => "ok",
            Test::Behind { .. } => "behind",
            Test::Other => "differ",
            Test::Late => "timeout",
            Test::Down => "unreachable",
        }
    }

    fn out(self) -> Out {
        let (height, ms) = match self {
            Test::Good { height, ms } | Test::Behind { height, ms } => (Some(height), Some(ms)),
            _ => (None, None),
        };
        obj(vec![("agreed", Out::Null), ("height", maybe(height, Out::N)), ("ms", maybe(ms, Out::N)), ("state", text(self.word()))])
    }

    fn fails(self) -> bool {
        matches!(self, Test::Behind { .. } | Test::Other | Test::Late | Test::Down)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Add {
    pub chain: u64,
    pub url: String,
    pub bad: Option<&'static str>,
}

#[derive(Default)]
pub struct Net {
    pub tests: BTreeMap<(u64, String), Test>,
    pub purse: BTreeMap<u64, Purse>,
    pub job: BTreeMap<u64, u64>,
    pub add: Add,
    pub every_bad: bool,
}

const PAGES: [&str; 6] = ["set-network", "set-node-add", "key-balance", "key-receive", "set-display", "set-data"];

fn host(url: &str) -> String {
    crate::checkout::host_of(url)
}

pub fn shaped(url: &str) -> Result<(), &'static str> {
    if url.chars().any(char::is_whitespace) {
        return Err("space");
    }
    let name = |rest: &str| {
        let at = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let (h, port) = at.split_once(':').unwrap_or((at, "1"));
        let named = !h.is_empty() && h.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b)) && port.parse::<u16>().is_ok_and(|p| p > 0);
        (h.to_string(), named)
    };
    let ok = if let Some(rest) = url.strip_prefix("https://") {
        let (h, named) = name(rest);
        named && h.contains('.') && !h.starts_with('.') && !h.ends_with('.')
    } else if let Some(rest) = url.strip_prefix("http://") {
        let (h, named) = name(rest);
        named && (h == "127.0.0.1" || h == "localhost")
    } else {
        false
    };
    if ok { Ok(()) } else { Err("bad-url") }
}

fn quantity(body: &[u8]) -> Option<u64> {
    let v = read_raw(body).ok()?;
    let s = v.get("result")?.as_str()?;
    u64::from_str_radix(s.strip_prefix("0x")?, 16).ok()
}

fn asks(method: &str) -> Vec<u8> {
    write(&obj(vec![("id", Out::N(1)), ("jsonrpc", text("2.0")), ("method", text(method)), ("params", Out::A(Vec::new()))]))
}

pub(crate) fn unread_word(s: &Said) -> W {
    match s.name.as_str() {
        "E_CHAIN_DISAGREE" => W::NetSaidDiffered,
        "E_CHAIN_WRONG" => W::NetSaidOtherChain,
        "E_CHAIN_TRANSPORT" => W::NetSaidUnreachable,
        _ => W::NetSaidNoAnswer,
    }
}

impl Web {
    pub(crate) fn own_nodes(&self, chain: u64) -> Vec<String> {
        let Some(Raw::Arr(v)) = self.shelf.get(&format!("{NODES}{chain}")).and_then(|b| read_raw(b).ok()) else { return Vec::new() };
        v.iter().filter_map(|n| n.as_str().map(str::to_string)).filter(|u| shaped(u).is_ok()).collect()
    }

    fn own_change(chain: u64, all: &[String]) -> Change {
        let key = format!("{NODES}{chain}");
        if all.is_empty() { (key, None) } else { (key, Some(write(&list(all, text)))) }
    }

    fn chain_ids(&self) -> Vec<u64> {
        self.site.as_ref().map(|s| s.chains.iter().map(|c| c.id).collect()).unwrap_or_default()
    }

    fn weighs(&mut self, anew: bool) {
        let Some(me) = self.address() else { return };
        for chain in self.chain_ids() {
            if self.runs(self.net.job.get(&chain).copied()) || (!anew && self.net.purse.contains_key(&chain)) {
                continue;
            }
            let Some(on) = self.on(chain) else { continue };
            let who = me.clone();
            let job = self.read(move || purse(&on, &who), move |w, said| {
                w.net.job.remove(&chain);
                if let Some(p) = said {
                    w.net.purse.insert(chain, p);
                }
            });
            self.net.job.insert(chain, job);
        }
    }

    fn weighing(&self) -> bool {
        self.net.job.values().any(|j| self.runs(Some(*j)))
    }

    fn tests_node(&mut self, chain: u64, url: &str) {
        let key = (chain, url.to_string());
        if self.net.tests.get(&key) == Some(&Test::Testing) {
            return;
        }
        self.net.tests.insert(key.clone(), Test::Testing);
        let began = self.now_ms;
        let fell = |h: &Heard| match h {
            Heard::Late => Test::Late,
            _ => Test::Down,
        };
        let at = url.to_string();
        self.post(url, asks("eth_chainId"), WITHIN_MS, move |w, h| {
            let said = match &h {
                Heard::Said(200..=299, b) => quantity(b),
                _ => None,
            };
            match said {
                None => w.tested(key, fell(&h)),
                Some(c) if c != chain => w.tested(key, Test::Other),
                Some(_) => {
                    let asked = w.now_ms;
                    w.post(&at, asks("eth_blockNumber"), WITHIN_MS, move |w, h| {
                        let height = match &h {
                            Heard::Said(200..=299, b) => quantity(b),
                            _ => None,
                        };
                        let known = w.lists.on.get(&chain).and_then(|s| s.read.as_ref()).map_or(0, |r| r.block);
                        let ms = w.now_ms.saturating_sub(asked).max(1).min(w.now_ms.saturating_sub(began).max(1));
                        let t = match height {
                            None => fell(&h),
                            Some(height) if height + k7::HEAD_LAG_BLOCKS < known => Test::Behind { height, ms },
                            Some(height) => Test::Good { height, ms },
                        };
                        w.tested(key, t);
                    });
                }
            }
        });
    }

    fn tested(&mut self, key: (u64, String), t: Test) {
        if self.is_here("set-node-add") && key == (self.net.add.chain, self.net.add.url.clone()) {
            self.net.add.bad = match t {
                Test::Late => Some("timeout"),
                Test::Other => Some("other-chain"),
                Test::Down => Some("unreachable"),
                _ => None,
            };
        }
        self.net.tests.insert(key, t);
    }

    fn rows_on(&self, chain: u64) -> Vec<(String, bool)> {
        let site = self.site.as_ref().and_then(|s| s.chain(chain)).map(|c| c.nodes.clone()).unwrap_or_default();
        let own = self.own_nodes(chain);
        site.into_iter().map(|u| (u, false)).chain(own.into_iter().map(|u| (u, true))).collect()
    }

    fn hosts_on(&self, chain: u64, without: Option<&str>) -> usize {
        let mut hosts: Vec<String> = self.rows_on(chain).into_iter().filter(|(u, _)| Some(u.as_str()) != without && !self.net.tests.get(&(chain, u.clone())).is_some_and(|t| t.fails())).map(|(u, _)| host(&u)).collect();
        hosts.sort();
        hosts.dedup();
        hosts.len()
    }

    fn needed(&self, chain: u64, url: &str) -> bool {
        self.hosts_on(chain, None) >= 2 && self.hosts_on(chain, Some(url)) < 2
    }

    fn down_on(&self, chain: u64) -> bool {
        self.lists.on.get(&chain).and_then(|s| s.said.as_ref()).is_some_and(|x| x.name != "E_CHAIN_DISAGREE" && x.name != "E_CHAIN_UNREAD")
    }

    fn network_state(&self) -> &'static str {
        let chains = self.chain_ids();
        let mine: Vec<Test> = chains.iter().flat_map(|c| self.rows_on(*c).into_iter().map(move |(u, _)| (*c, u))).filter_map(|k| self.net.tests.get(&k).copied()).collect();
        let any = |f: &dyn Fn(Test) -> bool| mine.iter().any(|t| f(*t));
        if any(&|t| t == Test::Testing) {
            "testing"
        } else if self.weighing() {
            "loading"
        } else if chains.iter().any(|c| self.hosts_on(*c, None) == 0 || self.down_on(*c)) {
            "offline"
        } else if chains.iter().any(|c| self.hosts_on(*c, None) < 2) {
            "under-two"
        } else if any(&Test::fails) && chains.iter().any(|c| self.own_nodes(*c).iter().any(|u| self.needed(*c, u))) {
            "one-left"
        } else if any(&|t| matches!(t, Test::Behind { .. })) {
            "behind"
        } else if any(&|t| t == Test::Other) {
            "differ"
        } else if any(&Test::fails) {
            "node-bad"
        } else if self.net.purse.values().any(|p| p.native.is_err()) {
            "gas-unread"
        } else if self.every_secs() == 0 {
            "manual"
        } else if !mine.is_empty() {
            "node-ok"
        } else {
            "normal"
        }
    }

    fn balance_state(&self) -> &'static str {
        let all: Vec<&Purse> = self.net.purse.values().collect();
        if self.weighing() || all.is_empty() {
            return "loading";
        }
        let bad = |p: &Purse| p.native.as_ref().err().or_else(|| p.coins.iter().find_map(|(_, c)| c.as_ref().err())).map(|s| s.name.clone());
        let bads: Vec<String> = all.iter().filter_map(|p| bad(p)).collect();
        if bads.iter().any(|n| n == "E_CHAIN_DISAGREE") {
            "differ"
        } else if bads.len() == all.len() {
            "unread-all"
        } else if !bads.is_empty() {
            "unread-chain"
        } else if all.iter().all(|p| p.native.as_deref().is_ok_and(|n| n == "0") && p.coins.iter().all(|(_, c)| c.as_deref().is_ok_and(|n| n == "0"))) {
            "empty"
        } else {
            "ok"
        }
    }

    pub(crate) fn net_sub(&self, screen: &str) -> &'static str {
        match screen {
            "set-network" => self.network_state(),
            "set-node-add" => {
                let a = &self.net.add;
                match (a.bad, self.net.tests.get(&(a.chain, a.url.clone()))) {
                    (Some(b), _) => b,
                    (None, Some(Test::Testing)) => "testing",
                    (None, Some(Test::Good { .. } | Test::Behind { .. })) => "ok",
                    _ => "idle",
                }
            }
            "key-balance" => self.balance_state(),
            "set-display" => if self.prefs.utc { "utc" } else { "normal" },
            "set-data" => if self.handed.is_none() { "never" } else { "normal" },
            _ => "normal",
        }
    }

    pub(crate) fn arrive_net(&self, screen: &str) -> Option<(&'static str, &'static str)> {
        PAGES.into_iter().find(|s| *s == screen).map(|s| (s, self.net_sub(s)))
    }

    pub(crate) fn settle_net(&mut self, screen: &str, with: &Args) {
        match screen {
            "set-network" => {
                self.net.every_bad = false;
                self.weighs(false);
            }
            "set-node-add" => self.net.add = Add { chain: with.chain.or_else(|| self.chain_ids().first().copied()).unwrap_or(0), ..Add::default() },
            "key-balance" => self.weighs(true),
            _ => {}
        }
    }

    pub(crate) fn networking(&mut self, here: &str, name: &str, args: &Raw, with: &Args) -> Option<Go> {
        if self.standing() != Standing::Open {
            return None;
        }
        let stay = |w: &mut Web, screen: &'static str| {
            let sub = w.net_sub(screen);
            Some(Go::Done(w.go(screen, sub, How::Replace, with.carried())))
        };
        match (here, name) {
            ("set-network", "ReadChainGas") | ("key-balance", "refresh") => {
                self.weighs(true);
                stay(self, if here == "set-network" { "set-network" } else { "key-balance" })
            }
            ("set-network", "refresh") => {
                self.weighs(true);
                self.sync(true);
                stay(self, "set-network")
            }
            ("set-network", "node-test") => {
                let (chain, url) = (num_of(args, "chainId")?, str_of(args, "url")?);
                self.rows_on(chain).iter().find(|(u, _)| *u == url)?;
                self.tests_node(chain, &url);
                stay(self, "set-network")
            }
            ("set-network", "SetRefreshEvery") => {
                let typed = str_of(args, "secs").unwrap_or_default().trim().to_string();
                let secs = Some(&typed).filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())).and_then(|t| t.parse::<u64>().ok()).filter(|n| *n <= EVERY_MOST);
                self.net.every_bad = secs.is_none();
                let Some(secs) = secs else {
                    let sub = self.net_sub("set-network");
                    return Some(Go::Done(self.go("set-network", sub, How::Replace, with.carried()).failed()));
                };
                Some(Go::Save(vec![(crate::orders::EVERY.to_string(), Some(secs.to_string().into_bytes()))], self.kept_net("set-network", How::Replace)))
            }
            ("set-network", "SetEndpoints") => {
                let (chain, url) = (num_of(args, "chainId")?, str_of(args, "remove")?);
                let mut own = self.own_nodes(chain);
                if self.needed(chain, &url) || !own.contains(&url) {
                    return Some(Go::Done(Reply::stay().failed()));
                }
                own.retain(|u| *u != url);
                self.net.tests.remove(&(chain, url));
                Some(Go::Save(vec![Web::own_change(chain, &own)], self.kept_net("set-network", How::Replace)))
            }
            ("set-node-add", "node-test") => {
                let (chain, url) = (num_of(args, "chainId").unwrap_or(self.net.add.chain), str_of(args, "url").unwrap_or_default().trim().to_string());
                let here = |w: &Web, c: u64| w.rows_on(c).iter().any(|(u, _)| *u == url);
                let bad = match shaped(&url) {
                    Err(b) => Some(b),
                    Ok(()) if here(self, chain) => Some("dup"),
                    Ok(()) if self.chain_ids().into_iter().any(|c| c != chain && here(self, c)) => Some("other-chain"),
                    Ok(()) => None,
                };
                self.net.add = Add { chain, url: url.clone(), bad };
                if bad.is_none() {
                    self.net.tests.remove(&(chain, url.clone()));
                    self.tests_node(chain, &url);
                }
                let r = stay(self, "set-node-add");
                if bad.is_some() { r.map(|g| if let Go::Done(r) = g { Go::Done(r.failed()) } else { g }) } else { r }
            }
            ("set-node-add", "SetEndpoints") => {
                let (chain, url) = (num_of(args, "chainId")?, str_of(args, "add")?.trim().to_string());
                if self.net_sub("set-node-add") != "ok" || (chain, &url) != (self.net.add.chain, &self.net.add.url) {
                    return Some(Go::Done(Reply::stay().failed()));
                }
                let mut own = self.own_nodes(chain);
                own.push(url);
                Some(Go::Save(vec![Web::own_change(chain, &own)], self.kept_net("set-network", How::Back)))
            }
            ("set-display", "SetZone") => {
                let utc = str_of(args, "zone").as_deref() == Some("utc");
                let next = crate::web::Prefs { utc, ..self.prefs };
                Some(Go::Save(vec![next.change()], Box::new(move |w, took| {
                    if took {
                        w.prefs = next;
                        w.zoned();
                    }
                    let sub = w.net_sub("set-display");
                    let r = w.go("set-display", sub, How::Replace, Args::default());
                    Go::Done(if took { r } else { r.trouble(unstored()) })
                })))
            }
            _ => None,
        }
    }

    fn kept_net(&self, to: &'static str, how: How) -> Box<dyn FnOnce(&mut Web, bool) -> Go> {
        Box::new(move |w, took| {
            let sub = w.net_sub(to);
            Go::Done(if took { w.go(to, sub, how, Args::default()) } else { Reply::default().trouble(unstored()) })
        })
    }

    pub(crate) fn zoned(&self) {
        crate::when::shift(if self.prefs.utc { None } else { self.zone });
    }

    fn gas_said(&self, chain: u64, l: Lang) -> (String, bool) {
        match self.net.purse.get(&chain).map(|p| &p.native) {
            Some(Ok(n)) => (native(n, chain, l), false),
            Some(Err(e)) => (fill(W::SetReadFailedNow, l, &[say(unread_word(e), l)]), true),
            None => (say(W::SetNotRead, l).to_string(), false),
        }
    }

    pub(crate) fn chains_out(&self, whole: bool) -> Out {
        let l = self.lang;
        list(self.site.iter().flat_map(|s| s.chains.iter()), |c| {
            let (gas, bad) = self.gas_said(c.id, l);
            if !whole {
                return obj(vec![("gasSay", text(gas))]);
            }
            let rows = list(self.rows_on(c.id), |(u, own)| obj(vec![
                ("from", text(if own { "own" } else { "site" })),
                ("host", text(host(&u))),
                ("needed", if own { Out::B(self.needed(c.id, &u)) } else { Out::Null }),
                ("test", maybe(self.net.tests.get(&(c.id, u.clone())).copied(), Test::out)),
                ("url", text(u)),
            ]));
            obj(vec![("chainId", Out::N(c.id)), ("gasBad", Out::B(bad)), ("gasSay", text(gas)), ("hosts", Out::N(self.hosts_on(c.id, None) as u64)), ("name", text(c.name.clone())), ("nodeRows", rows)])
        })
    }

    pub(crate) fn lines_out(&self, whole: bool) -> Out {
        let l = self.lang;
        list(self.site.iter().flat_map(|s| s.chains.iter()), |c| {
            let s = self.lists.on.get(&c.id);
            let running = s.is_some_and(|s| self.runs(s.job));
            let (w, shade) = if self.hosts_on(c.id, None) == 0 || self.down_on(c.id) {
                (W::PhoneNetOffline, "bad")
            } else if s.is_some_and(|s| s.read.is_some()) || self.net.purse.get(&c.id).is_some_and(|p| p.native.is_ok()) {
                (W::PhoneNetOnline, "ok")
            } else if running {
                (W::SyncSyncing, "grey")
            } else {
                (W::SetNotRead, "grey")
            };
            if !whole {
                return obj(vec![("shade", text(shade))]);
            }
            let test = k7::network_of(c.id).is_some_and(|n| n.kind == k7::PresetKind::Test);
            obj(vec![("say", text(say(w, l))), ("shade", text(shade)), ("test", Out::B(test))])
        })
    }

    pub(crate) fn net_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let me = self.address().unwrap_or_default();
        match screen {
            "set-network" => {
                let index = self.site.as_ref().and_then(|s| s.chains.iter().find_map(|c| c.logs.as_deref().map(host)));
                vec![
                    ("everyErr", Out::B(self.net.every_bad)),
                    ("homeChains", self.chains_out(true)),
                    ("settings", obj(vec![("refreshEvery", Out::N(self.every_secs()))])),
                    ("shown", obj(vec![("logIndex", maybe(index, text)), ("net", self.lines_out(true))])),
                ]
            }
            "set-node-add" => {
                let a = &self.net.add;
                let t = self.net.tests.get(&(a.chain, a.url.clone())).filter(|_| a.bad.is_none());
                let tested = t.and_then(|t| if let Test::Good { height, ms } | Test::Behind { height, ms } = t { Some(obj(vec![("height", Out::N(*height)), ("ms", Out::N(*ms))])) } else { None });
                vec![("add", obj(vec![("chainId", Out::N(a.chain)), ("tested", maybe(tested, |t| t)), ("url", text(a.url.clone()))]))]
            }
            "key-balance" => {
                let rows = tokens::current();
                let w = crate::fmt::words(l);
                let one = |raw: &str, d: Option<u8>| tokens::pair(raw, d, None, &w).0;
                let chains = list(self.site.iter().flat_map(|s| s.chains.iter()).filter_map(|c| Some((c, self.net.purse.get(&c.id)?))), |(c, p)| {
                    let bad = p.native.as_ref().err().or_else(|| p.coins.iter().find_map(|(_, x)| x.as_ref().err()));
                    obj(vec![
                        ("coins", list(p.coins.iter().filter_map(|(t, x)| Some((t, x.as_ref().ok()?))), |(t, x)| obj(vec![("have", text(one(x, tokens::decimals_of(&rows, c.id, t, None)))), ("name", text(crate::fmt::coin(c.id, t, l)))]))),
                        ("differ", Out::B(bad.is_some_and(|s| s.name == "E_CHAIN_DISAGREE"))),
                        ("name", text(c.name.clone())),
                        ("native", obj(vec![("have", text(p.native.as_deref().map_or(String::new(), |n| one(n, Some(k7::NATIVE_DECIMALS)))))])),
                        ("nativeName", text(crate::gate::native_name(c.id))),
                        ("unread", maybe(bad, |s| text(say(unread_word(s), l)))),
                    ])
                });
                vec![("shown", obj(vec![("chains", chains), ("receive", obj(vec![("address", text(me))])), ("state", text(if self.balance_state() == "loading" { "loading" } else { "ok" }))]))]
            }
            "key-receive" => vec![("shown", obj(vec![("receive", obj(vec![("address", text(me.clone())), ("chains", Out::N(self.chain_ids().len() as u64)), ("code", crate::fmt::code(&format!("ethereum:{me}")))]))]))],
            "set-display" => vec![("settings", obj(vec![("zone", text(if self.prefs.utc { "utc" } else { "system" }))])), ("shown", obj(vec![("now", text(crate::when::minute(self.secs()))), ("nowSecs", crate::when::secs(self.secs()))]))],
            _ => {
                let bytes: usize = self.shelf.keys().map(|k| k.len() + self.shelf.get(k).map_or(0, <[u8]>::len)).sum();
                let usage = if bytes < 1 << 20 { format!("{:.1} KB", bytes as f64 / 1024.0) } else { format!("{:.1} MB", bytes as f64 / 1_048_576.0) };
                vec![("shown", obj(vec![("backup", obj(vec![("fileAt", maybe(self.handed.as_ref(), |h| text(crate::when::minute(h.at)))), ("fileAtSecs", maybe(self.handed.as_ref(), |h| crate::when::secs(h.at)))])), ("data", obj(vec![("usage", text(usage))]))]))]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shaped;

    #[test]
    fn a_node_is_taken_over_https_or_on_this_device() {
        for u in ["https://a.example", "https://a.example:8443/key?x=1", "http://127.0.0.1:8545", "http://localhost:8545"] {
            assert_eq!(shaped(u), Ok(()), "{u}");
        }
        for u in ["", "a.example", "http://a.example", "https://", "https://a", "https://a.example:0", "https://a.example:x", "https://a@b.example", "wss://a.example", "http://127.0.0.1.evil.example"] {
            assert_eq!(shaped(u), Err("bad-url"), "victim: a buyer whose balances and payments are read over a line anyone can change: {u}");
        }
        assert_eq!(shaped("https://a .example"), Err("space"));
    }
}
