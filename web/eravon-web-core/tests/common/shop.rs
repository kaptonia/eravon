#![allow(dead_code)]

use super::common::{Page, PIN, STRANGER};
use super::scenes::{self, Scene, Stand, What};
use super::world::{self, Say};
use eravon_literals::json::{self, In};
use eravon_web_core::{Host, Reply};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub const PAYOUT: &str = "0x00000000000000000000000000000000000000a5";
pub const RECEIPTS: &str = "https://shop.example/api/receipts";
const INDEX: &str = "https://logs.example/a";

pub type Shop = Rc<RefCell<dyn FnMut(&str, &In) -> (u16, String)>>;

type Extra = Arc<Mutex<BTreeMap<String, String>>>;

fn near(tape: &BTreeMap<String, String>, data: &str) -> Option<String> {
    let words = |d: &str| d.as_bytes()[10..].chunks(64).map(<[u8]>::to_vec).collect::<Vec<_>>();
    let mine = words(data);
    let off = |k: &str| -> Option<usize> {
        let d = k.rsplit(' ').next().filter(|d| d.len() == data.len() && d[..10] == data[..10])?;
        Some(words(d).iter().zip(&mine).filter(|(a, b)| a != b).count())
    };
    tape.iter().filter_map(|(k, v)| Some((off(k)?, v))).filter(|(n, _)| *n <= 2).min_by_key(|(n, _)| *n).map(|(_, v)| v.clone())
}

const A_STAGE: &str = "0xc040e6b8";
const IN_OFFICE: &str = "0x6e5ac882";
const FUNDS: &str = "0x9c28b199";
const ALLOWANCE: &str = "0xdd62ed3e";
const TRIES_TO_OPEN: &str = "0x8cb285bc";

fn loose(extra: &Extra) -> bool {
    extra.lock().unwrap().contains_key(ANY)
}

fn outcome_head() -> String {
    eravon_standard::order::hex_of(&eravon_standard::sol::OUTCOME_OF.selector())
}

fn outcome(rung: u64) -> Vec<u8> {
    use eravon_standard::abi::{encode, Val};
    use eravon_standard::sol::src_abi as c;
    let mut all: Vec<(usize, Val)> = vec![
        (c::I_GALEED_VENUE_T_OUTCOME_COL_STATE, Val::u64(0)),
        (c::I_GALEED_VENUE_T_OUTCOME_COL_SHARES, Val::Arr(vec![Val::u64(rung * 12_500_000_000_000_000_000), Val::u64(0)])),
        (c::I_GALEED_VENUE_T_OUTCOME_COL_RULING_FEE_FROM, Val::Arr(vec![Val::u64(0), Val::u64(0)])),
        (c::I_GALEED_VENUE_T_OUTCOME_COL_STANDBY_FEE, Val::u64(0)),
        (c::I_GALEED_VENUE_T_OUTCOME_COL_RULING_FEE, Val::u64(0)),
    ];
    all.sort_by_key(|(i, _)| *i);
    encode(&[Val::Tuple(all.into_iter().map(|(_, v)| v).collect())])
}

fn stage_of(extra: &Extra, params: &[In]) -> Option<String> {
    let to = params.first()?.get("to").and_then(In::as_str)?.to_ascii_lowercase();
    extra.lock().unwrap().get(&format!("stage {to}")).cloned()
}

fn beyond(extra: &Extra, worlds: &scenes::Worlds) -> scenes::Miss {
    let extra = extra.clone();
    let tape: BTreeMap<String, String> = worlds.values().flat_map(|(w, _)| w.tape.clone()).collect();
    let worlds_end = worlds.get("orders").map(|(w, _)| (w.head, w.now)).expect("a world of orders");
    Arc::new(move |method, params| {
        let data = params.first().and_then(|c| c.get("data")).and_then(In::as_str).unwrap_or_default().to_ascii_lowercase();
        match (method, data.strip_prefix("0x70a08231")) {
            ("eth_call", Some(of)) => Ok(format!("\"0x{}\"", extra.lock().unwrap().get(&format!("0x{}", &of[24..])).cloned().unwrap_or_else(|| "0".repeat(64)))),
            ("eth_call", None) if loose(&extra) && data.starts_with(&outcome_head()) => match u64::from_str_radix(&data[10 + 176..10 + 192], 16) {
                Ok(rung) if rung < 2 => Ok(format!("\"{}\"", eravon_standard::order::hex_of(&outcome(rung)))),
                _ => Err("{\"code\":3,\"message\":\"execution reverted\",\"data\":\"0x\"}".into()),
            },
            ("eth_call", None) if data == A_STAGE && stage_of(&extra, params).is_some() => Ok(format!("\"0x{}\"", stage_of(&extra, params).unwrap_or_default())),
            ("eth_call", None) if data == A_STAGE && !loose(&extra) => Err("{\"code\":3,\"message\":\"execution reverted\",\"data\":\"0x\"}".into()),
            ("eth_call", None) if data.starts_with(FUNDS) => Ok(format!("\"0x{:064x}\"", u8::from(extra.lock().unwrap().contains_key(&data)))),
            ("eth_call", None) if data.starts_with(ALLOWANCE) => Ok(format!("\"0x{}\"", extra.lock().unwrap().get(&data[..74]).cloned().unwrap_or_else(|| "0".repeat(64)))),
            ("eth_call", None) if (data.starts_with(IN_OFFICE) || data.starts_with(CURRENT)) => Ok(format!("\"0x{}\"", &data[10..])),
            ("eth_call", None) if data.starts_with(PENDING) => Ok(format!("\"0x{}\"", "0".repeat(64))),
            ("eth_call", None) if data.starts_with(TRIES_TO_OPEN) => match near(&tape, &data) {
                Some(v) => v.strip_prefix('!').map_or_else(|| Ok(v.clone()), |e| Err(e.to_string())),
                None if loose(&extra) => Ok(format!("\"0x{}\"", "0".repeat(512))),
                None => world::never(method, params),
            },
            ("eth_call", None) if !tape.keys().any(|k| params[0].get("to").and_then(In::as_str).is_some_and(|to| k.contains(&format!(" {} ", to.to_ascii_lowercase())))) => Ok("\"0x\"".into()),
            ("eth_getBlockByNumber", _) => {
                let n = params[0].as_str().and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).expect("a block");
                let (head, now) = worlds_end;
                Ok(format!(r#"{{"hash":"0x{n:064x}","number":"0x{n:x}","parentHash":"0x{:064x}","timestamp":"0x{:x}"}}"#, n - 1, now - (head - n) * 12))
            }
            ("eth_getCode" | "eth_getBalance", _) => Ok("\"0x\"".replace("0x", if method == "eth_getCode" { "0x" } else { "0x0" })),
            ("eth_call", None) if loose(&extra) => Ok(format!("\"0x{}\"", "0".repeat(512))),
            _ => world::never(method, params),
        }
    })
}

const ANY: &str = "any";
const CURRENT: &str = "0xdc9d067b";
const PENDING: &str = "0x5eebea20";

pub struct Market {
    extra: Extra,
    pub stand: Rc<RefCell<Arc<Stand>>>,
    pub shop: Rc<RefCell<Option<Shop>>>,
    pub asked: Rc<RefCell<Vec<(String, String)>>>,
    pub worlds: Rc<scenes::Worlds>,
}

pub fn scene(name: &str) -> Scene {
    scenes::all().into_iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no scene {name}"))
}

fn answered(stand: &Stand, url: &str, body: &[u8]) -> (u32, u32, Vec<u8>) {
    let index = url == INDEX;
    let node = if index { 0 } else { url.strip_prefix("https://n").and_then(|u| u.split('.').next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("no node {url}")) };
    let q = json::read(body).expect("a question in json");
    if matches!(q, In::Arr(_)) {
        return (0, 400, b"one at a time".to_vec());
    }
    let id = q.get("id").map_or("null".into(), world::text);
    let params = q.get("params").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
    match stand.says(node, index, q.get("method").and_then(In::as_str).unwrap_or_default(), &params).1 {
        Say::Ok(v) => (0, 200, format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{v}}}").into_bytes()),
        Say::Err(e) => (0, 200, format!("{{\"error\":{e},\"id\":{id},\"jsonrpc\":\"2.0\"}}").into_bytes()),
        Say::Http(s) => (0, s.into(), b"no".to_vec()),
        Say::Late => (1, 0, Vec::new()),
    }
}

fn site(chain: u64, trading: bool, receipts: bool, index: bool) -> String {
    let nodes: Vec<String> = (0..3).map(|i| format!("\"https://n{i}.example/a\"")).collect();
    let logs = if index { format!(r#","logs":"{INDEX}""#) } else { String::new() };
    let api = if receipts { format!(r#","api":{{"receipts":"{RECEIPTS}","orders":"{RECEIPTS}"}}"#) } else { String::new() };
    format!(r#"{{"v":"eravon.web.site/1","chains":{{"{chain}":{{"name":"Ethereum","rpc":[{}]{logs}}}}},"back":["https://shop.example/"],"trading":{trading}{api}}}"#, nodes.join(","))
}

pub fn twisted(name: &str) -> Scene {
    let s = scene(name);
    Scene { what: What::Rows, ..s }
}

impl Market {
    pub fn link(&self, which: &str) -> String {
        let l = self.stand.borrow().facts.get(&format!("{which}.link"));
        let v = json::read(&eravon_link::transport::decode_link(l.as_bytes()).expect("a link").0).expect("reads");
        world::text(&v)
    }

    pub fn now_is(&self, name: &str) {
        self.sets(twisted(name));
    }

    pub fn sets(&self, s: Scene) {
        *self.stand.borrow_mut() = Arc::new(Stand::of(&s, &self.worlds, beyond(&self.extra, &self.worlds)));
    }

    pub fn holds(&self, at: &str, n: u128) {
        self.extra.lock().unwrap().insert(at.to_ascii_lowercase(), format!("{n:064x}"));
        let s = self.stand.borrow().scene.clone();
        self.sets(s);
    }

    pub fn stands(&self, p: &eravon_link::pack::Pack) {
        let word = |x: &str| format!("{:0>64}", x.trim_start_matches("0x").to_ascii_lowercase());
        let six = [p.listing.order.seller_key.clone(), p.receipt.buyer_key.clone(), "0".into(), "0".into(), p.listing.order.seller_key.clone(), p.case_id.clone()];
        self.extra.lock().unwrap().insert(format!("stage {}", p.instance.to_ascii_lowercase()), six.iter().map(|x| word(x)).collect());
    }

    pub fn answers_any_call(&self) {
        self.extra.lock().unwrap().insert(ANY.into(), String::new());
        let s = self.stand.borrow().scene.clone();
        self.sets(s);
    }

    pub fn fact(&self, k: &str) -> String {
        self.stand.borrow().facts.get(k)
    }

    pub fn registers(&self, key: &str, wallet: &str) {
        self.extra.lock().unwrap().insert(format!("{FUNDS}{:0>64}{:0>64}", key.trim_start_matches("0x"), wallet.trim_start_matches("0x")), String::new());
        self.again();
    }

    pub fn allows(&self, wallet: &str, units: u64) {
        self.extra.lock().unwrap().insert(format!("{ALLOWANCE}{:0>64}", wallet.trim_start_matches("0x").to_ascii_lowercase()), format!("{units:064x}"));
        self.again();
    }

    fn again(&self) {
        let s = self.stand.borrow().scene.clone();
        self.sets(s);
    }

    pub fn answers(&self, shop: impl FnMut(&str, &In) -> (u16, String) + 'static) {
        *self.shop.borrow_mut() = Some(Rc::new(RefCell::new(shop)));
    }

    pub fn told(&self, state: &'static str, kept: bool) {
        self.answers(move |_, q| {
            let r = q.get("receipt").and_then(In::as_str).expect("a receipt").to_string();
            (200, format!(r#"{{"orders":[{{"order":"{}","state":"{state}","got":"0","kept":{kept}}}]}}"#, instance_of(&r)))
        });
    }

    pub fn asks_of(&self, method: &str) -> usize {
        self.asked.borrow().iter().filter(|(_, b)| b.contains(method)).count()
    }
}

thread_local! {
    static ORDERS: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
}

pub fn instance_of(receipt: &str) -> String {
    ORDERS.with_borrow(|o| o.get(receipt).cloned()).unwrap_or_else(|| format!("0x{}", "9".repeat(40)))
}

pub fn knows(receipt: &str, instance: &str) {
    ORDERS.with_borrow_mut(|o| o.insert(receipt.to_string(), instance.to_ascii_lowercase()));
}

pub struct Set {
    pub scene: Scene,
    pub trading: bool,
    pub receipts: bool,
    pub backed: bool,
    pub link: &'static str,
    pub entry: &'static str,
}

impl Default for Set {
    fn default() -> Set {
        Set { scene: twisted("a_judges_link_passes"), trading: true, receipts: true, backed: true, link: "plain", entry: r#""ship":null,"back":null,"backRefused":false"# }
    }
}

pub fn market(set: Set) -> (Page, Market) {
    let worlds = Rc::new(scenes::worlds(include_bytes!("../../../../crates/eravon-buyer/tests/fixtures/worlds.json")));
    let extra = Extra::default();
    let stand = Arc::new(Stand::of(&set.scene, &worlds, beyond(&extra, &worlds)));
    let m = Market { extra, stand: Rc::new(RefCell::new(stand.clone())), shop: Rc::default(), asked: Rc::default(), worlds };
    let mut p = Page::cold(Default::default(), Host::real());
    p.now_ms = stand.now() * 1_000;
    p.site = site(stand.chain(), set.trading, set.receipts, set.scene.index);
    p.web.reads_judges_at(vec![stand.facts.get("registry").to_ascii_lowercase()]);
    let (at, shop, asked) = (m.stand.clone(), m.shop.clone(), m.asked.clone());
    p.net = Some(Box::new(move |url, body| {
        asked.borrow_mut().push((url.to_string(), String::from_utf8_lossy(body).into_owned()));
        if url.starts_with("https://shop.example/") {
            let Some(f) = shop.borrow().clone() else { return (2, 0, Vec::new()) };
            let (status, said) = (f.borrow_mut())(url, &json::read(body).expect("json"));
            return (0, status.into(), said.into_bytes());
        }
        answered(&at.borrow().clone(), url, body)
    }));
    let has = stand.facts.0.contains_key(&format!("{}.link", set.link));
    let entry = if has { format!(r#"{{"state":"ok","pointer":{},"count":1,"countBad":false,"max":1,{}}}"#, m.link(set.link), set.entry) } else { r#"{"state":"none","pointer":null}"#.into() };
    p.start(&entry);
    assert_eq!(p.from_words(STRANGER, "words").goto.as_deref(), Some("passcode-set"));
    assert_eq!(p.pin("RecoverWords", PIN, PIN).goto.as_deref(), Some("restore-scan.scanning"));
    p.open("backup-file");
    if set.backed {
        p.export();
    }
    (p, m)
}

pub fn opens(p: &mut Page) -> String {
    p.open("entry");
    let r = p.step("pl-open", "{}");
    if r.goto.as_deref().is_some_and(|g| g.starts_with("pay")) {
        p.until("the checks end", |p| !matches!(p.state().as_str(), "pay.verifying" | "pay.seeking"));
    }
    p.state()
}

pub fn fills(p: &mut Page) -> Reply {
    p.step("pl-payout", &format!(r#"{{"a":"{PAYOUT}"}}"#))
}

pub fn signs(p: &mut Page) -> String {
    p.open("pay-confirm");
    p.step("pl-sign", "{}").goto.unwrap_or_default()
}

pub fn order(p: &Page) -> eravon_web_core::book::Order {
    p.web.orders_here().first().cloned().expect("an order")
}

pub fn saves(p: &mut Page) -> String {
    assert!(p.step("pl-signed-next", "{}").ok);
    let o = order(p);
    knows(&eravon_link::transport::encode_receipt(&o.pack.receipt.bytes), &o.pack.instance);
    assert_eq!(p.step("pack-save", "{}").goto.as_deref(), Some("order-save.saved"));
    p.step("pack-kept", r#"{"ticked":true}"#).goto.unwrap_or_default()
}
