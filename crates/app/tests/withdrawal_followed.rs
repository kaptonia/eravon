mod common;

use common::{Home, PIN};
use eravon_literals::ethbridge as eb;
use eravon_literals::json::{read, In};
use std::io::Write;
use std::sync::{Arc, Mutex};

const NOW: u64 = 1_797_333_400;
const PROVEN_TX: &str = "0xa2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2a2";
const CLAIM_TX: &str = "0xa3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3a3";
const L1_HEAD: u64 = 0x1_80_00_00;

#[derive(Default)]
struct Mainnet {
    proven: bool,
    claimed: bool,
}

struct World {
    sample: In,
    hash: [u8; 32],
    l1: Mutex<Mainnet>,
}

fn text<'a>(v: &'a In, k: &str) -> &'a str {
    v.get(k).and_then(In::as_str).unwrap_or_else(|| panic!("{k} is not text in the sample"))
}

fn number(v: &In, k: &str) -> u64 {
    match v.get(k) {
        Some(In::Int(n)) => u64::try_from(*n).expect("a number"),
        _ => panic!("{k} is not a number in the sample"),
    }
}

fn bytes(s: &str) -> Vec<u8> {
    eravon::hexfmt::decode(s.trim()).expect("hex")
}

fn quoted(list: Option<&In>) -> String {
    list.and_then(In::as_arr).unwrap_or_default().iter().filter_map(In::as_str).map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(",")
}

fn word(n: u64) -> String {
    format!("{n:064x}")
}

fn selector(f: &str) -> [u8; 4] {
    eravon::cryptox::keccak256(f.as_bytes())[..4].try_into().expect("four bytes")
}

fn withdrawal_in(call: &[u8]) -> Vec<u8> {
    use common::board::at;
    let t = &call[4 + at(call, 4)..];
    let data = at(t, 5 * 32);
    t[..data + 32 + at(t, data).div_ceil(32) * 32].to_vec()
}

impl World {
    fn game(&self) -> String {
        "0xdd352fe84c825ce4e255273ee3903c506099af6d".to_string()
    }

    fn view(&self, to: &str, data: &[u8]) -> Option<String> {
        let l1 = self.l1.lock().unwrap();
        let is = |f: &str| data.get(..4) == Some(&selector(f)[..]);
        if is("finalizedWithdrawals(bytes32)") {
            return Some(word(u64::from(l1.claimed)));
        }
        if is("provenWithdrawals(bytes32,address)") {
            assert_eq!(data[4..36], self.hash, "asked about this withdrawal");
            return Some(if l1.proven { format!("{:0>64}{}", self.game().trim_start_matches("0x"), word(NOW - 900_000)) } else { word(0) + &word(0) });
        }
        if is("checkWithdrawal(bytes32,address)") {
            return l1.proven.then(String::new);
        }
        if is("gameCount()") {
            return Some(text(&self.sample, "l1_count").trim_start_matches("0x").to_string());
        }
        let asked = eravon::hexfmt::encode(data);
        self.sample.get("l1").and_then(In::as_arr).unwrap_or_default().iter().find(|c| text(c, "to").eq_ignore_ascii_case(to) && text(c, "data").eq_ignore_ascii_case(&asked)).and_then(|c| c.get("out").and_then(In::as_str)).map(|out| out.trim_start_matches("0x").to_string())
    }

    fn many(&self, b: &[u8]) -> String {
        use common::board::at;
        let arr = at(b, 0);
        let n = at(b, arr);
        let base = arr + 32;
        let (mut head, mut tail, mut off) = (format!("{:064x}{n:064x}", 0x20), String::new(), 32 * n);
        for i in 0..n {
            let t = base + at(b, base + 32 * i);
            let to = eravon::hexfmt::encode(&b[t + 12..t + 32]);
            let from = t + at(b, t + 64);
            let got = self.view(&to, &b[from + 32..from + 32 + at(b, from)]);
            let out = got.clone().unwrap_or_default();
            let one = format!("{}{}{}{out}{}", word(u64::from(got.is_some())), word(0x40), word(out.len() as u64 / 2), "0".repeat((64 - out.len() % 64) % 64));
            head.push_str(&word(off as u64));
            off += one.len() / 2;
            tail.push_str(&one);
        }
        head + &tail
    }

    fn header(&self, chain: u64, asked: &str) -> String {
        if chain == 1 {
            return format!(r#"{{"baseFeePerGas":"0x3b9aca00","hash":"0x{L1_HEAD:064x}","number":"0x{L1_HEAD:x}","parentHash":"0x{:064x}","timestamp":"0x{:x}"}}"#, L1_HEAD - 1, number(&self.sample, "l1_now"));
        }
        let started = self.sample.get("withdrawal").expect("the withdrawal");
        let head = number(&self.sample, "l2_head");
        let n = u64::from_str_radix(asked.trim_start_matches("0x"), 16).unwrap_or(head);
        let headers = self.sample.get("headers").expect("headers");
        let at = |n: u64| headers.get(&n.to_string());
        let fields = |h: &In| match h.get("fields") {
            Some(In::Obj(m)) => m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        let (hash, mut all) = match at(n) {
            Some(h) => (text(h, "hash").to_string(), fields(h)),
            None => {
                let mut f = fields(at(head).expect("the head"));
                f.retain(|(k, _)| k != "number" && k != "timestamp");
                f.extend([("number".to_string(), format!("0x{n:x}")), ("timestamp".to_string(), format!("0x{:x}", number(started, "time")))]);
                (format!("0x{n:064x}"), f)
            }
        };
        all.push(("hash".to_string(), hash));
        format!("{{{}}}", all.iter().map(|(k, v)| format!("\"{k}\":\"{v}\"")).collect::<Vec<_>>().join(","))
    }

    fn receipt(&self, chain: u64, tx: &str) -> Option<String> {
        let started = self.sample.get("withdrawal").expect("the withdrawal");
        let (block, logs) = match (chain, tx) {
            (10, tx) if tx == text(started, "tx") => {
                let block = number(started, "block");
                let logs = started.get("logs").and_then(In::as_arr).unwrap_or_default().iter().enumerate();
                (block, logs.map(|(i, l)| (text(l, "address").to_string(), quoted(l.get("topics")), text(l, "data").to_string(), i)).collect::<Vec<_>>())
            }
            (1, PROVEN_TX | CLAIM_TX) => (L1_HEAD - 1, vec![(eb::OP_WITHDRAW.portal.to_ascii_lowercase(), format!("\"{}\",\"{}\"", eravon::hexfmt::encode(&[7; 32]), eravon::hexfmt::encode(&self.hash)), "0x".to_string(), 3)]),
            _ => return None,
        };
        let logs: Vec<String> = logs.into_iter().map(|(at, topics, data, i)| format!(r#"{{"address":"{at}","blockHash":"0x{block:064x}","blockNumber":"0x{block:x}","data":"{data}","logIndex":"0x{i:x}","removed":false,"topics":[{topics}],"transactionHash":"{tx}","transactionIndex":"0x1"}}"#)).collect();
        Some(format!(r#"{{"blockHash":"0x{block:064x}","blockNumber":"0x{block:x}","contractAddress":null,"effectiveGasPrice":"0x7","gasUsed":"0x5208","logs":[{}],"status":"0x1","transactionHash":"{tx}","transactionIndex":"0x1"}}"#, logs.join(",")))
    }

    fn answer(&self, chain: u64, req: &eravon::json::Value) -> String {
        let id = req.member("id").map(|v| String::from_utf8_lossy(&eravon::json::canon_bytes(v)).into_owned()).unwrap_or_else(|| "1".into());
        let method = req.member("method").and_then(|m| m.as_str()).unwrap_or_default();
        let params = req.member("params").and_then(|x| x.as_arr()).cloned().unwrap_or_default();
        let first = params.first().and_then(|x| x.as_str()).unwrap_or_default().to_ascii_lowercase();
        let head = if chain == 1 { L1_HEAD } else { number(&self.sample, "l2_head") };
        let result = match method {
            "eth_chainId" => format!("\"0x{chain:x}\""),
            "eth_blockNumber" => format!("\"0x{head:x}\""),
            "eth_getBlockByNumber" => self.header(chain, &first),
            "eth_feeHistory" => "{\"oldestBlock\":\"0x2d\",\"reward\":[[\"0x5f5e100\"]]}".to_string(),
            "eth_getCode" => "\"0x\"".to_string(),
            "eth_getBalance" => "\"0xde0b6b3a7640000\"".to_string(),
            "eth_getTransactionCount" => "\"0x0\"".to_string(),
            "eth_estimateGas" => "\"0x186a0\"".to_string(),
            "eth_getTransactionReceipt" => self.receipt(chain, &first).unwrap_or_else(|| "null".into()),
            "eth_getProof" => {
                let p = self.sample.get("proof").expect("a proof");
                format!(r#"{{"accountProof":[{}],"storageProof":[{{"proof":[{}]}}]}}"#, quoted(p.get("account")), quoted(p.get("storage")))
            }
            "eth_call" => {
                let call = params.first();
                let field = |k: &str| call.and_then(|x| x.member(k)).and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let data = bytes(&if field("data").is_empty() { field("input") } else { field("data") });
                match data.get(..4) {
                    Some([0x82, 0xad, 0x56, 0xcb]) => format!("\"0x{}\"", self.many(&data[4..])),
                    _ => match self.view(&field("to"), &data) {
                        Some(out) => format!("\"0x{out}\""),
                        None => return format!(r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":3,"message":"execution reverted"}}}}"#),
                    },
                }
            }
            _ => "null".to_string(),
        };
        format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#)
    }
}

fn node(world: &Arc<World>, chain: u64) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let world = world.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let world = world.clone();
            std::thread::spawn(move || {
                let Some(body) = common::board::body_of(&mut s) else { return };
                let out = match eravon::json::parse(body.as_bytes()) {
                    Ok(eravon::json::Value::Arr(each)) => format!("[{}]", each.iter().map(|r| world.answer(chain, r)).collect::<Vec<_>>().join(",")),
                    Ok(one) => world.answer(chain, &one),
                    Err(_) => return,
                };
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    url
}

#[test]
fn a_withdrawal_is_remembered_from_its_start_and_then_proven_and_claimed() {
    let sample = read(&std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../eravon-ethbridge/tests/samples/op-withdraw.json")).expect("the sample")).expect("reads");
    let input = bytes(text(&sample, "prove_input"));
    let withdrawal = withdrawal_in(&input);
    let start = text(sample.get("withdrawal").expect("the start"), "tx").to_string();
    let world = Arc::new(World { sample, hash: eravon::cryptox::keccak256(&withdrawal), l1: Mutex::new(Mainnet::default()) });
    let urls = |chain| vec![node(&world, chain), node(&world, chain)];

    let mut h = Home::bare("withdrawal-followed");
    let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    // SAFETY: this test is the only one in its process; every read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let me = h.address.clone();
    eravon_vault::store::change_home(h.data_s(), &me, |s| {
        let on = |net, nodes| eravon_seal::ground::Chain { nodes, ..eravon_vault::chains::factory(net) };
        eravon_vault::chains::only(s, on(&eravon_literals::constants::NETWORK_MAINNET, urls(1)));
        eravon_vault::chains::put(s, on(&eravon_literals::constants::NETWORK_OP, urls(10)), eravon_vault::chains::Measured::default());
    })
    .expect("the chains");
    eravon_vault::store::change_identity(h.data_s(), &me, |t| {
        let mut f = eb::withdraw("wd-1", eravon_literals::constants::FLOW_ETH_WITHDRAW, 10, 1, &me, eravon_literals::constants::FLOW_COIN_NATIVE, "5", NOW - 600_000);
        eb::step_sent(&mut f, eb::STEP_INITIATE, &start);
        t.flows.push(f);
    })
    .expect("the withdrawal, sent");
    let sent = |step: &str, tx: &str| {
        eravon_wallet::flows::change(h.data_s(), &me, "wd-1", |f| eb::step_sent(f, step, tx)).expect("the step, sent");
        eravon_store::writer::let_go(h.data_s());
    };
    eravon_store::writer::let_go(h.data_s());

    let now = NOW.to_string();
    let run = |verb: &str, more: &[&str]| {
        let mut a = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", now.as_str(), "--passcode", PIN];
        a.extend_from_slice(more);
        h.run(&a, |_| {})
    };
    let state = || {
        let r = run("buyer-wallet-flows", &[]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        let flows = r.out.member("flows").and_then(|f| f.as_arr()).cloned().unwrap_or_default();
        (flows.first().and_then(|f| f.member("state")).and_then(|s| s.as_str()).unwrap_or("gone").to_string(), r.text)
    };
    let next = || {
        let r = run("buyer-wallet-bridge-next", &["--flow", "wd-1"]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        let data = r.out.member("tx").and_then(|t| t.member("data")).and_then(|d| d.as_str()).unwrap_or_default().to_string();
        (r.get("step"), data)
    };

    let (at, all) = state();
    assert_eq!(at, "provable", "victim: a person whose withdrawal left the other chain, whose start is never taken down, and who can neither prove nor claim it here: {all}");
    assert_eq!(next(), ("prove".to_string(), eravon::hexfmt::encode(&input)), "the proof is the one mainnet took for this withdrawal");

    sent(eb::STEP_PROVE, PROVEN_TX);
    world.l1.lock().unwrap().proven = true;
    let (at, all) = state();
    assert_eq!(at, "finalizable", "proven, and the wait is over: {all}");
    let claim = [&selector("finalizeWithdrawalTransaction((uint256,address,address,uint256,uint256,bytes))")[..], &bytes(&format!("0x{}", word(32))), &withdrawal].concat();
    assert_eq!(next(), ("finalize".to_string(), eravon::hexfmt::encode(&claim)), "the claim is for the withdrawal that started");

    sent(eb::STEP_FINALIZE, CLAIM_TX);
    world.l1.lock().unwrap().claimed = true;
    let (at, all) = state();
    assert_eq!(at, "gone", "claimed: nothing is left under way: {all}");
}
