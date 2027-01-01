use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eravon::json::Value;
use eravon_chain::judge::{self, Missing, NoReading};
use eravon_chain::rpc::{Endpoint, Trouble};
use eravon_chain::scan::{self, LogFilter};
use eravon_chain::send::{self, NoGas};
use eravon_chain::wire::{self, W};

const CASE: &str = "ERAVON_CHAIN_CASE";

fn alone(test: &str, case: &str, env: &[(&str, &str)]) -> (bool, String) {
    let mut c = std::process::Command::new(std::env::current_exe().expect("this test"));
    c.args(["--exact", test, "--test-threads=1", "--nocapture"]).env(CASE, case).env_remove("ZIKARON_TRACE").envs(env.iter().copied());
    let o = c.output().expect("the child runs");
    (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn case() -> Option<String> {
    std::env::var(CASE).ok()
}

fn w(s: &str) -> W {
    wire::parse(s.as_bytes()).expect("a wire value")
}

fn hash() -> Value {
    Value::Arr(vec![Value::Str(format!("0x{}", "ab".repeat(32)))])
}

const RECEIPT: &str = "eth_getTransactionReceipt";

fn receipt(extra: &str) -> W {
    w(&format!(
        "{{\"blockNumber\":\"0x5\",\"status\":\"0x1\",\"gasUsed\":\"0x5208\",\"logs\":[{{\"address\":\"0x01\",\"blockNumber\":\"0x5\",\"data\":\"0x\",\"logIndex\":\"0x0\",\"topics\":[],\"transactionHash\":\"0xab\",\"transactionIndex\":\"0x0\"{extra}}}]}}"
    ))
}

#[test]
fn receipts_whose_logs_differ_only_past_the_seven_members_stand_at_every_door_of_the_judge() {
    let p = hash();
    let two = |a: W, b: W| vec![("http://a".to_string(), a), ("http://b".to_string(), b)];
    let plain = || two(receipt(""), receipt(",\"blockTimestamp\":\"0x64\",\"removed\":false"));
    let read = |v: Vec<(String, W)>| -> Vec<(String, Result<W, Missing>)> { v.into_iter().map(|(n, w)| (n, Ok(w))).collect() };
    let stood = |r: Result<judge::Judged, NoReading>, door: &str| {
        let j = r.unwrap_or_else(|e| panic!("{door}; victim: whoever paid or published on OP and is told the nodes disagree about a transaction on chain: {e:?}"));
        assert_eq!((j.sources.len(), j.single_source, j.differed.len()), (2, false, 0), "{door}");
        let text = String::from_utf8(eravon::json::canon_bytes(&j.value)).expect("text");
        assert!(text.contains("\"logIndex\"") && !text.contains("blockTimestamp") && !text.contains("removed"), "{door}: the seven members and no other: {text}");
    };
    let asked: Vec<(String, Result<W, Trouble>)> = plain().into_iter().map(|(n, w)| (n, Ok(w))).collect();
    stood(judge::judge(RECEIPT, &p, asked), "judge");
    stood(judge::judge_read(RECEIPT, &p, read(plain())), "judge_read");
    stood(judge::judge_settled(RECEIPT, &p, read(plain())), "judge_settled");
    assert!(judge::enough(RECEIPT, &p, &read(plain()), None), "enough; victim: whoever waits for a third node after two alike");
    let one = judge::read_as_decided(RECEIPT, &p, &receipt(",\"blockTimestamp\":\"0x64\"")).expect("read");
    assert_eq!(judge::read_as_decided(RECEIPT, &p, &receipt("")), Some(one), "read_as_decided");
    let other = read(two(receipt(""), w("{\"blockNumber\":\"0x5\",\"status\":\"0x1\",\"gasUsed\":\"0x5208\",\"logs\":[]}")));
    assert!(matches!(judge::judge_read(RECEIPT, &p, other), Err(NoReading::Differ(_))), "a log one node lacks is a difference");
}

#[test]
fn a_receipt_with_a_number_outside_the_value_domain_in_a_log_is_still_unread() {
    let p = hash();
    for odd in [",\"score\":0.5", ",\"score\":-1"] {
        let node = receipt(odd);
        assert_eq!(judge::read_as_decided(RECEIPT, &p, &node), None, "{odd}");
        assert_eq!(judge::unreadable(RECEIPT, &p, &node), Some(Missing::Unreadable(wire::write(&node))), "{odd}");
        let answers = || vec![("http://a".to_string(), Ok(receipt(odd))), ("http://b".to_string(), Ok(receipt("")))];
        let j = judge::judge_read(RECEIPT, &p, answers()).expect("the other node's answer");
        assert_eq!((j.sources, j.single_source), (vec!["http://b".to_string()], true), "{odd}");
        assert_eq!(j.missing, vec![("http://a".to_string(), Missing::Unreadable(wire::write(&node)))], "{odd}: said in the node's own bytes");
        assert!(!judge::enough(RECEIPT, &p, &answers(), None), "{odd}");
    }
}

#[test]
fn every_send_carries_one_and_a_half_times_the_chains_own_estimate_and_none_is_refused_here_for_its_size() {
    let estimate = |hex: &str| {
        let hex = hex.to_string();
        send::estimate_gas(|| Ok::<u64, Trouble>(0x40), move |_| Ok(Value::Str(hex)), Value::Null, |_| false)
    };
    for (what, gas) in [("opening a case", 412_345u64), ("a deployment", 5_400_000), ("what one transaction may take today", 16_777_216), ("a chain that prices new state higher", 16_777_217), ("and higher still", 40_000_000)] {
        assert_eq!(estimate(&format!("0x{gas:x}")), Ok(gas), "{what}; victim: whoever opens a case, deploys or swaps and is refused for a number written down once");
    }
    assert_eq!(estimate(&format!("0x{:x}", u64::MAX)), Err(NoGas::OverCap(u128::from(u64::MAX))));
    assert_eq!((send::limit_for(412_345), send::limit_for(11_184_810), send::limit_for(40_000_000), send::limit_for(u64::MAX)), (618_518, 16_777_215, 60_000_000, u64::MAX));
    assert_eq!((send::limit_for(11_184_811), send::limit_for(16_777_216)), (16_777_216, 16_777_216), "victim: a seller opening with a guild of three hundred, whose transaction the chain would take and whose margin alone is past what it takes");
    for fees in [send::fees_of(Some(100), Some(5)), send::fees_of(None, None)] {
        assert_eq!(fees.gas_limit, 16_777_216, "a place to put the estimate's limit");
    }
    assert_eq!(send::Fees { gas_limit: 0, ..send::fees_of(Some(100), Some(5)) }, send::Fees { gas_limit: 0, ..send::Fees::of(Some(100), Some(5)) }, "only the gas of the two differs");
}

#[test]
fn the_first_question_judged_in_a_process_is_judged_by_this_products_facts() {
    let p = hash();
    let pinned = Value::Arr(vec![Value::Str("0x5".into()), Value::Bool(false)]);
    if let Some(first) = case() {
        let tx = "{\"blockNumber\":\"0x5\",\"from\":\"0x01\",\"input\":\"0x\",\"to\":\"0x02\",\"value\":\"0x64\"}";
        let differ = |value: &str| vec![("http://a".to_string(), Ok(w(tx))), ("http://b".to_string(), Ok(w(&tx.replace("0x64", value))))];
        match first.as_str() {
            "facts_of" => assert_eq!(judge::facts_of("eth_getTransactionByHash", &p), Some(&judge::TX_FACTS[..])),
            "rule_of" => assert_eq!(judge::rule_of("eth_getBlockByNumber", &pinned), judge::Rule::Facts(&judge::BLOCK_FACTS)),
            "read" => assert!(judge::read_as_decided("eth_getTransactionByHash", &p, &w(tx)).is_some_and(|v| v.member("value").is_some())),
            "judge" => assert!(matches!(judge::judge("eth_getTransactionByHash", &p, differ("0x65")), Err(NoReading::Differ(_))), "two amounts for one transaction are a difference"),
            "judge_read" => assert!(matches!(judge::judge_read("eth_getTransactionByHash", &p, differ("0x65").into_iter().map(|(n, a)| (n, a.map_err(Missing::from))).collect()), Err(NoReading::Differ(_)))),
            _ => assert!(!judge::enough("eth_getTransactionByHash", &p, &differ("0x65").into_iter().map(|(n, a)| (n, a.map_err(Missing::from))).collect::<Vec<_>>(), None)),
        }
        return;
    }
    for first in ["facts_of", "rule_of", "read", "judge", "judge_read", "enough"] {
        let (ok, said) = alone("the_first_question_judged_in_a_process_is_judged_by_this_products_facts", first, &[]);
        assert!(ok, "{first}; victim: whoever is shown an amount two nodes gave differently: {said}");
    }
}

fn told(answer: impl Fn(&str) -> String + Send + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let at = l.local_addr().expect("addr").to_string();
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let (mut head, mut one) = (Vec::new(), [0u8; 1]);
            while !head.ends_with(b"\r\n\r\n") && s.read(&mut one).unwrap_or(0) == 1 {
                head.push(one[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0);
            let mut body = vec![0u8; length];
            let _ = s.read_exact(&mut body);
            kept.lock().expect("kept").push(head);
            let body = answer(&String::from_utf8_lossy(&body));
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
        }
    });
    (at, heads)
}

fn chain_id(asked: &str) -> String {
    let id = asked.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("0").to_string();
    format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":\"0x1\"}}")
}

#[test]
fn a_node_asked_first_thing_hears_this_products_name_within_its_own_limit_and_through_the_phones_proxy() {
    let ask = |url: &str| {
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
        eravon_chain::ask::call_one(&t, &eravon_chain::seam::NodeAt::new(url), "eth_chainId", Vec::new())
    };
    if let Some(c) = case() {
        let (how, at) = c.split_once(' ').expect("how and where");
        eravon_chain::patience::set_waits(Some(Duration::ZERO));
        match how {
            "name" => assert!(ask(&format!("http://{at}/")).is_ok()),
            "late" => {
                let began = std::time::Instant::now();
                assert!(ask(&format!("http://{at}/")).is_err());
                assert!(began.elapsed() < Duration::from_secs(4), "held to the 200 ms given: {:?}", began.elapsed());
            }
            _ => {
                let (host, port) = at.split_once(':').expect("a port");
                let place = eravon_os::ProxyPlace { scheme: "http".into(), host: host.into(), port: port.parse().expect("a port"), user: None, pass: None };
                eravon_os::set_system_proxies(eravon_os::Proxies { https: Some(place.clone()), http: Some(place), socks: None, exceptions: Vec::new(), pac_url: None });
                let _ = ask("http://node.invalid/");
            }
        }
        return;
    }
    let test = "a_node_asked_first_thing_hears_this_products_name_within_its_own_limit_and_through_the_phones_proxy";
    let (at, heads) = told(chain_id);
    let (ok, said) = alone(test, &format!("name {at}"), &[]);
    assert!(ok, "{said}");
    let heads = heads.lock().expect("heads").clone();
    assert!(!heads.is_empty() && heads.iter().all(|h| h.contains("\r\nUser-Agent: ERAVON\r\n")), "{heads:?}");
    let (at, _) = told(|q| {
        std::thread::sleep(Duration::from_secs(6));
        chain_id(q)
    });
    let (ok, said) = alone(test, &format!("late {at}"), &[("ERAVON_TIMEOUT_MS", "200")]);
    assert!(ok, "{said}");
    let (at, heads) = told(chain_id);
    let (ok, said) = alone(test, &format!("proxy {at}"), &[]);
    assert!(ok, "{said}");
    let heads = heads.lock().expect("heads").clone();
    assert!(heads.iter().any(|h| h.starts_with("CONNECT node.invalid:80 ")), "victim: a buyer whose phone reaches the internet only through the system's proxy: {heads:?}");
}

struct Logs {
    place: String,
    asked: Arc<Mutex<Vec<u64>>>,
}

impl Endpoint for Logs {
    fn call(&mut self, method: &str, params: &Value) -> Result<W, Trouble> {
        if method != "eth_getLogs" {
            return Ok(w("null"));
        }
        let from = match params {
            Value::Arr(a) => a.first().and_then(|f| f.member("fromBlock")).and_then(|x| x.as_str()).and_then(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok()),
            _ => None,
        };
        self.asked.lock().expect("asked").extend(from);
        Ok(w("[]"))
    }
    fn another(&self) -> Option<Box<dyn Endpoint + Send>> {
        Some(Box::new(Logs { place: self.place.clone(), asked: self.asked.clone() }))
    }
    fn name(&self) -> String {
        self.place.clone()
    }
    fn place(&self) -> String {
        self.place.clone()
    }
}

fn logs(place: &str) -> (Logs, Arc<Mutex<Vec<u64>>>) {
    let asked: Arc<Mutex<Vec<u64>>> = Arc::default();
    (Logs { place: place.into(), asked: asked.clone() }, asked)
}

#[test]
fn the_logs_of_the_judges_registry_are_asked_from_the_block_it_was_deployed_at() {
    for (i, r) in eravon_chain::deploy::ROWS.into_iter().enumerate() {
        let at: [u8; 20] = eravon::hexfmt::decode(r.registry).and_then(|b| b.try_into().ok()).expect("an address");
        let f = LogFilter { addresses: vec![at], topics: Vec::new() };
        let head = r.from_block + 64;
        let (a, first) = logs(&format!("http://agreed-a-{i}"));
        let (b, _) = logs(&format!("http://agreed-b-{i}"));
        assert!(scan::logs_agreed(vec![Box::new(a), Box::new(b)], r.chain_id, &f, 0, head).agreed);
        assert_eq!(first.lock().expect("asked").first(), Some(&r.from_block), "chain {}", r.chain_id);
        let (mut a, first) = logs(&format!("http://judged-{i}"));
        assert!(scan::logs_judged_over(&mut a, r.chain_id, &f, 0, head, "http://judged").is_ok());
        assert_eq!(*first.lock().expect("asked"), [r.from_block], "chain {}", r.chain_id);
        let (mut a, later) = logs(&format!("http://later-{i}"));
        assert!(scan::logs_judged_over(&mut a, r.chain_id, &f, r.from_block + 9, head, "http://later").is_ok());
        assert_eq!(*later.lock().expect("asked"), [r.from_block + 9], "chain {}: a later start is kept", r.chain_id);
    }
}

#[test]
fn the_familys_own_table_of_chains_times_blocks_and_tells_presets_as_this_products_does() {
    use eravon_chain::deploy as own;
    use zikaron_anchor::deploy as family;
    let mut chains: Vec<u64> = eravon_literals::constants::PRESETS.iter().map(|n| n.chain_id).chain(family::ROWS.iter().map(|r| r.chain_id)).chain([31_337, 0, u64::MAX, 137, 100]).collect();
    chains.sort_unstable();
    chains.dedup();
    let tables = ["", "https://own.example", "http://127.0.0.1:8545", "https://own.example http://127.0.0.1:8545", "http://10.0.0.3:8545 http://node.local:8545", "rest-service://api.etherscan.io", "not an address", "https://mainnet.gateway.tenderly.co"];
    assert_eq!(own::BLOCK_MS_UNLISTED, family::BLOCK_MS_UNLISTED);
    for c in chains {
        assert_eq!(own::block_ms(c), family::block_ms(c), "chain {c}; victim: whoever waits for a log index longer or shorter than that chain's blocks take");
        for ms in [0, 1, 12_000, 128_000, 768_000, u64::MAX] {
            assert_eq!(own::blocks_in(c, ms), family::blocks_in(c, ms), "chain {c}, {ms} ms; victim: whoever's kept logs settle at another depth");
        }
        for t in tables {
            assert_eq!(own::preset_in(c, t), family::preset_in(c, t), "chain {c}, nodes {t:?}; victim: one on a local fork whose logs would come from the real chain");
        }
        let place = eravon_chain::endpoints::place_of(&eravon_chain::rest::lane("https://api.etherscan.io/v2/api", c));
        assert_eq!(own::preset_in(c, &place), family::preset_in(c, &place), "chain {c}: a REST service");
    }
}

#[test]
fn what_the_product_asks_of_the_shells_leaves_its_marks_in_this_products_trace() {
    if let Some(door) = case() {
        let p = Value::Arr(Vec::new());
        let one = || vec![("http://a".to_string(), Ok(w("\"0x1\"")))];
        let f = LogFilter { addresses: vec![[0x11; 20]], topics: Vec::new() };
        match door.as_str() {
            "judge" => drop(judge::judge("eth_call", &p, one().into_iter().map(|(n, a): (String, Result<W, Missing>)| (n, a.map_err(|_| Trouble::Node(String::new())))).collect())),
            "judge_read" => drop(judge::judge_read("eth_call", &p, one())),
            "judge_settled" => drop(judge::judge_settled("eth_call", &p, one())),
            "judge_named" => drop(judge::judge_named(&["a"], one())),
            "logs_agreed" => drop(scan::logs_agreed(vec![Box::new(logs("http://a").0)], 1, &f, 1, 2)),
            "logs_judged_over" => drop(scan::logs_judged_over(&mut logs("http://a").0, 1, &f, 1, 2, "http://a")),
            "logs_ahead" => scan::logs_ahead(&mut [], 1, &[], None),
            "estimate_gas" => drop(send::estimate_gas(|| Ok::<u64, Trouble>(1), |_| Ok(Value::Str("0x1".into())), Value::Null, |_| false)),
            "submit" => drop(send::submit(&mut logs("http://a").0, &[2, 0xc0], &[0; 32])),
            "assemble" => drop(eravon_chain::input::assemble(&Value::Null, "", &[])),
            "json parse" => drop(eravon::json::parse(b"1")),
            "json canon_bytes" => drop(eravon::json::canon_bytes(&Value::Null)),
            "json parse_tests_1_3" => drop(eravon::json::parse_tests_1_3(b"1")),
            "json parse_tests_1_5" => drop(eravon::json::parse_tests_1_5(b"1")),
            _ => drop(eravon::json::accept(b"1")),
        }
        return;
    }
    let dir = std::env::temp_dir().join(format!("eravon-shell-trace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let marked = |door: &str, mark: &str| {
        let file = dir.join(door);
        let (ok, said) = alone("what_the_product_asks_of_the_shells_leaves_its_marks_in_this_products_trace", door, &[("ERAVON_TRACE", &file.to_string_lossy())]);
        assert!(ok, "{door}: {said}");
        let marks = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(marks.lines().any(|l| l == mark), "{door}; victim: whoever reads back which parts of the product a run went through: no {mark} in {marks:?}");
    };
    for door in ["judge", "judge_read", "judge_settled", "judge_named", "logs_agreed", "logs_judged_over", "logs_ahead", "estimate_gas", "submit", "assemble"] {
        marked(door, "A2");
    }
    for door in ["json parse", "json canon_bytes", "json parse_tests_1_3", "json parse_tests_1_5", "json accept"] {
        marked(door, "K1");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn shipped(text: &str) -> &str {
    text.split("\n#[cfg(test)]\nmod ").next().unwrap_or(text)
}

fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.split(move |c| !word(c)).filter(|w| !w.is_empty()).map(|w| (w.as_ptr() as usize - text.as_ptr() as usize, w))
}

struct Openers {
    nodes: Vec<String>,
    asks: Vec<String>,
}

impl Openers {
    fn of_the_snapshot() -> Openers {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/zikaron-crates/crates/zikaron-anchor/src");
        let own = |f: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(f)).expect("the wrapper");
        let wrapper = [own("node.rs"), own("transport.rs")].concat();
        let (mut nodes, mut asks) = (Vec::new(), vec!["rest_node".to_string(), "open_nodes_with".to_string()]);
        for f in ["rpc.rs", "rest.rs", "node.rs"] {
            let text = std::fs::read_to_string(src.join(f)).expect("the snapshot's source");
            let text = shipped(&text);
            let implemented = text.split("Endpoint for ").skip(1).filter_map(|x| words(x).next().map(|(_, w)| w));
            nodes.extend(implemented.filter(|t| text.contains(&format!("pub struct {t} ")) && wrapper.contains(&format!("{t}::"))).map(str::to_string));
            for f in text.split("\npub fn ").skip(1) {
                let (name, rest) = f.split_once('(').unwrap_or_default();
                if rest.split(") ->").next().unwrap_or_default().contains("Target") {
                    asks.push(name.to_string());
                }
            }
        }
        Openers { nodes, asks }
    }

    fn past_the_door(&self, text: &str) -> Vec<String> {
        const FROM: [&str; 5] = ["rpc", "rest", "node", "chainx", "family"];
        let mut off: Vec<String> = words(text).filter(|(_, w)| self.asks.iter().any(|a| a == w)).map(|(_, w)| w.to_string()).collect();
        let of_this_file = |t: &str| text.contains(&format!("struct {t} ")) || text.contains(&format!("type {t} "));
        for (at, w) in words(text).filter(|(_, w)| self.nodes.iter().any(|n| n == w)) {
            let made = text[at + w.len()..].starts_with("::");
            let named = match text[..at].strip_suffix("::") {
                Some(before) => words(&before[before.rfind(|c: char| !c.is_ascii_alphanumeric() && c != '_').map_or(0, |i| i + 1)..]).last().is_some_and(|(_, m)| FROM.contains(&m)),
                None => made && !of_this_file(w),
            };
            if named {
                off.push(w.to_string());
            }
        }
        for u in text.split("use ").skip(1).filter_map(|u| u.split_once(';').map(|(u, _)| u)).filter(|u| !u.contains('\"')) {
            let from = words(u).any(|(_, w)| FROM.contains(&w)) && ["eravon_chain", "eravon_send", "eravon_vault", "crate", "chainx"].iter().any(|c| u.contains(c));
            if from && (words(u).any(|(_, w)| self.nodes.iter().any(|n| n == w)) || FROM.iter().any(|m| u.contains(&format!("{m}::*")) || u.contains(&format!("{m} as ")))) {
                off.push(format!("use {u}"));
            }
        }
        const BY_HAND: [&str; 4] = ["post_json", "post", "exchange", "exchange_sent"];
        let own = shipped(text);
        let called = words(own).any(|(at, w)| BY_HAND.contains(&w) && own[..at].ends_with("net::") && own[at + w.len()..].starts_with('('));
        let brought = own.split("use eravon_net").skip(1).filter_map(|u| u.split_once(';')).any(|(u, _)| words(u).any(|(_, w)| BY_HAND.contains(&w)));
        if own.contains("eth_") && (called || brought) {
            off.push("a question to a node posted by hand".into());
        }
        off
    }
}

#[test]
fn the_snapshots_reading_crates_are_named_only_where_this_product_wraps_them() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (mut dirs, mut seen, mut off) = (Vec::new(), 0, Vec::new());
    for c in std::fs::read_dir(&crates).expect("the crates").flatten() {
        dirs.push(c.path().join("src"));
    }
    let phone = crates.join("../mobile/eravon-mobile/src");
    assert!(phone.is_dir(), "the phone library's sources are where this looks: {}", phone.display());
    dirs.push(phone);
    let shells = ["eravon-net/src/lib.rs", "eravon-together/src/lib.rs", "eravon-chain/src/lib.rs", "eravon-chain/src/judge.rs", "eravon-chain/src/node.rs", "eravon-chain/src/scan.rs", "eravon-chain/src/send.rs", "eravon-chain/src/settled.rs"];
    let own_doors = ["zikaron_net::", "zikaron_anchor::", "zikaron_together::", "zikaron_os::"];
    let around = ["Limits::from_env(", "Limits::from_vars(", "host_is(", "compare_by("];
    let way = ["eravon-chain/src/transport.rs", "eravon-chain/src/ask.rs"];
    let openers = Openers::of_the_snapshot();
    assert!(["Http", "Https", "Rest"].iter().all(|n| openers.nodes.iter().any(|x| x == n)) && ["ask_node", "ask_batch"].iter().all(|n| openers.asks.iter().any(|x| x == n)), "read from the snapshot: {:?} {:?}", openers.nodes, openers.asks);
    let mut plain = String::new();
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
                continue;
            }
            let rel = p.strip_prefix(&crates).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            if p.extension().is_none_or(|x| x != "rs") || shells.contains(&rel.as_str()) {
                continue;
            }
            seen += 1;
            let text = std::fs::read_to_string(&p).expect("a source file");
            off.extend(own_doors.iter().chain(&around).filter(|n| text.contains(**n)).map(|n| format!("{rel}: {n}")));
            if !way.contains(&rel.as_str()) {
                off.extend(openers.past_the_door(&text).into_iter().map(|n| format!("{rel}: {n}")));
            }
            if rel == "eravon-wallet/src/tx.rs" {
                plain = text;
            }
        }
    }
    assert!(seen > 300 && off.is_empty(), "victim: whoever's request goes out under another product's name, or whose time limit is not read, because a file reached past the wrapper: {seen} {off:#?}");
    for line in [
        "use eravon_chain::rpc::Http;\nfn open(u: &str) { let _ = Http::new(u); }",
        "use eravon_chain::rpc::{Endpoint, Http as Plain};\nfn open(u: &str) { let _ = Plain::new(u); }",
        "use eravon_chain::rpc as wire;\nfn open(u: &str) { let _ = wire::Http::new(u); }",
        "use eravon_chain::rpc::*;\nfn open(u: &str) { let _ = Http::new(u); }",
        "fn open(u: &str) { let _ = eravon_chain::rpc::Http::new(u); }",
        "fn open(u: &str) { let _ = eravon_send::node::Https::new(u); }",
        "fn ask() { let _ = eravon_chain::rpc::ask_node(u, None, &t, &l, 1, m, &p, &f); }",
        "use eravon_chain::rpc::ask_batch;",
        "fn open(u: &str) { let _ = eravon_chain::rest::Rest::open(u, f); }",
        "use eravon_chain::rest::Rest;",
        "fn open(t: &Auto) { let _ = t.rest_node(lane, f); }",
        "fn open() { eravon_chain::node::open_nodes_with(f); }",
        "fn ask() { let _ = eravon_net::post_json(&t, br#\"{\"method\":\"eth_call\"}\"#, &l, h); }",
        "fn ask() { let _ = eravon_net::post(&t, \"application/json\", br#\"{\"method\":\"eth_call\"}\"#, &l, h); }",
        "use eravon_net::{post_json as say, Limits};\nfn ask() { let _ = say(&t, br#\"{\"method\":\"eth_call\"}\"#, &l, h); }",
        "fn ask() { let _ = eravon_net::exchange(&t, br#\"{\"method\":\"eth_call\"}\"#, &l); }",
    ] {
        assert!(!openers.past_the_door(&format!("{line}\n{plain}")).is_empty(), "victim: one whose node is asked by a road that skips the way they set, written so: {line}");
    }
}
