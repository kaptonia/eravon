use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eravon::json::Value;
use eravon_chain::endpoints::Table;
use eravon_chain::seam::NodeAt;
use eravon_chain::transport::{Auto, LOG_READS_PER_NODE};
use eravon_chain::{action, patience};
use eravon_send::node::{endpoint_at, forget_serving, head_block, Endpoint, NodeAddr};

type Asked = Arc<Mutex<Vec<String>>>;

fn served(answer: impl Fn(&str) -> String + Send + Sync + 'static) -> (String, Asked) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let asked: Asked = Asked::default();
    let (kept, answer) = (asked.clone(), Arc::new(answer));
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let (kept, answer) = (kept.clone(), answer.clone());
            std::thread::spawn(move || {
                let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let text = String::from_utf8_lossy(&raw).to_string();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                    if body.len() >= len {
                        break body.to_string();
                    }
                };
                let one = |q: &Value| {
                    let method = q.member("method").and_then(|m| m.as_str()).unwrap_or_default().to_string();
                    let id = if let Some(Value::Int(n)) = q.member("id") { *n } else { 1 };
                    kept.lock().expect("kept").push(method.clone());
                    format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",{}}}", answer(&method))
                };
                let body = match eravon_chain::wire::parse(body.as_bytes()).and_then(|w| eravon_chain::wire::to_core(&w)) {
                    Some(Value::Arr(qs)) => format!("[{}]", qs.iter().map(one).collect::<Vec<_>>().join(",")),
                    Some(q) => one(&q),
                    None => return,
                };
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    (url, asked)
}

fn count(a: &Asked, method: &str) -> usize {
    a.lock().expect("asked").iter().filter(|m| *m == method).count()
}

fn node(answer: fn(&str, usize) -> String) -> (String, Asked) {
    served(move |m| answer(m, 0))
}

static TURN: Mutex<()> = Mutex::new(());

fn on_chain(chain: u64) -> impl Fn(&str) -> String + Send + Sync + 'static {
    move |m| match m {
        "eth_chainId" => format!("\"result\":\"0x{chain:x}\""),
        "eth_blockNumber" => "\"result\":\"0x40\"".into(),
        "eth_getBalance" => "\"result\":\"0x2a\"".into(),
        _ => "\"result\":null".into(),
    }
}

#[test]
fn heads_apart_are_judged_by_the_time_between_them_not_a_count_of_blocks() {
    fn low(_: &str, _: usize) -> String {
        r#""result":"0x1000""#.into()
    }
    fn high(_: &str, _: usize) -> String {
        r#""result":"0x1064""#.into()
    }
    let (a, _) = node(low);
    let (b, _) = node(high);
    for (chain, apart) in [(42_161u64, false), (8453, false), (1, true), (31_337, true)] {
        let eps = vec![Endpoint::at(chain, NodeAddr::new(a.clone())), Endpoint::at(chain, NodeAddr::new(b.clone()))];
        let _action = eravon_chain::action::open(None);
        let got = head_block(&eps, chain);
        assert_eq!(got.is_err(), apart, "chain {chain}: two heads 100 blocks apart: {got:?}; victim: one on a chain of short blocks whose every read is called nodes apart");
    }
}

#[test]
fn a_balance_whose_third_node_is_slow_to_name_its_chain_leaves_nothing_behind_for_the_other_reads() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    patience::set_waits(Some(Duration::ZERO));
    const CHAIN: u64 = 84_532;
    let (a, _) = served(on_chain(CHAIN));
    let (b, _) = served(on_chain(CHAIN));
    let slow = |m: &str| {
        if m == "eth_chainId" {
            std::thread::sleep(Duration::from_millis(700));
        }
        on_chain(31_337)(m)
    };
    let (late, asked) = served(slow);
    let eps: Vec<Endpoint> = [&a, &b, &late].iter().map(|u| Endpoint::at(CHAIN, NodeAddr::new(u.as_str()))).collect();
    forget_serving();
    let (wei, r) = {
        let _action = action::open(None);
        eravon_send::node::balance(&eps, CHAIN, &[0x22; 20]).expect("two nodes answer")
    };
    assert_eq!((wei, r.sources, r.single_source), (0x2a, 2, false));
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while count(&asked, "eth_chainId") == 0 && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(2));
    }
    let before = count(&asked, "eth_chainId");
    let t = Auto::web_roots().expect("a transport");
    let _action = action::open(None);
    let got = eravon_chain::ask::call_one(&t, &NodeAt::new(late.as_str()), "eth_getBalance", Vec::new());
    assert!(got.is_ok(), "victim: a buyer on a test bench whose node answers and is refused as one of another chain because the gas page asked it first: {got:?}");
    assert_eq!(count(&asked, "eth_chainId"), before, "and nothing is put in before the question");
}

#[test]
fn a_node_of_another_chain_is_left_out_of_a_balance_and_one_that_names_its_chain_later_is_taken_back_once_the_nodes_are_forgotten() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    patience::set_waits(Some(Duration::ZERO));
    const CHAIN: u64 = 11_155_420;
    let now = Arc::new(std::sync::atomic::AtomicU64::new(10));
    let is = now.clone();
    let (good, first) = served(on_chain(CHAIN));
    let (moved, _) = served(move |m| on_chain(is.load(Ordering::SeqCst))(m));
    let eps: Vec<Endpoint> = [&good, &moved].iter().map(|u| Endpoint::at(CHAIN, NodeAddr::new(u.as_str()))).collect();
    let read = || {
        let _action = action::open(None);
        eravon_send::node::balance(&eps, CHAIN, &[0x22; 20]).expect("a balance").1
    };
    let r = read();
    assert!(r.sources == 1 && matches!(r.unanswered.as_slice(), [eravon_send::Why::WrongChainNode { serves: 10, chain: CHAIN, .. }]), "{r:?}");
    now.store(CHAIN, Ordering::SeqCst);
    let asked = count(&first, "eth_chainId");
    assert_eq!((read().sources, count(&first, "eth_chainId")), (1, asked), "asked once in this process");
    for forget in [forget_serving as fn(), eravon_chain::read::forget_checked] {
        let table = Table::new(CHAIN, vec![good.clone()]).expect("a table");
        let t = Auto::web_roots().expect("a transport");
        let guard = || {
            let _action = action::open(None);
            eravon_chain::read::pinned_chain(&t, &table).expect("its chain").0
        };
        assert_eq!(guard(), CHAIN);
        assert!(eravon_chain::read::covered(&table));
        forget();
        assert!(!eravon_chain::read::covered(&table), "victim: one who moves the nodes in the settings and is read on the old ones by one of the two roads");
        let asked = count(&first, "eth_chainId");
        assert_eq!(read().sources, 2);
        assert_eq!(count(&first, "eth_chainId"), asked + 1, "both roads ask again");
    }
}

#[test]
fn a_node_slower_to_name_its_chain_than_two_of_another_is_still_read_and_one_that_names_another_is_not() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    patience::set_waits(Some(Duration::ZERO));
    const CHAIN: u64 = 59_144;
    let slow = |chain: u64| {
        move |m: &str| {
            if m == "eth_chainId" {
                std::thread::sleep(Duration::from_millis(700));
            }
            on_chain(chain)(m)
        }
    };
    let (a, _) = served(on_chain(10));
    let (b, _) = served(on_chain(10));
    let read = |third: &str| {
        forget_serving();
        let eps: Vec<Endpoint> = [a.as_str(), b.as_str(), third].iter().map(|u| Endpoint::at(CHAIN, NodeAddr::new(*u))).collect();
        let _action = action::open(None);
        eravon_send::node::balance(&eps, CHAIN, &[0x22; 20])
    };
    let (good, _) = served(slow(CHAIN));
    let (wei, r) = read(&good).expect("victim: one with two nodes typed for another chain, told the chain is wrong while the third has their balance");
    assert_eq!((wei, r.sources, r.unanswered.len()), (0x2a, 1, 2), "{r:?}");
    let (other, asked) = served(slow(137));
    let e = read(&other).expect_err("no node of this chain");
    assert!(count(&asked, "eth_getBalance") == 0 && format!("{e:?}").contains("137"), "asked no balance and named: {e:?}");
}

#[test]
fn a_node_opened_with_no_transport_named_holds_its_log_reads_to_the_same_two_at_once() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (n, m) = (now.clone(), most.clone());
    let (url, _) = served(move |method| {
        if method == "eth_getLogs" {
            m.fetch_max(n.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(120));
            n.fetch_sub(1, Ordering::SeqCst);
        }
        "\"result\":[]".into()
    });
    let asks: Vec<_> = (0..6)
        .map(|i| {
            let url = url.clone();
            std::thread::spawn(move || {
                let mut ep = endpoint_at(&url).expect("opens");
                let p = Value::Arr(vec![Value::Obj(vec![("fromBlock".into(), Value::Str(format!("0x{i:x}")))])]);
                if i % 2 == 0 { ep.call("eth_getLogs", &p).is_ok() } else { ep.call_batch(&[("eth_getLogs", p.clone()), ("eth_getLogs", p)]).is_some_and(|r| r.is_ok()) }
            })
        })
        .collect();
    assert!(asks.into_iter().all(|a| a.join().expect("joins")));
    let most = most.load(Ordering::SeqCst);
    assert!(most <= LOG_READS_PER_NODE, "victim: a buyer whose node times out under a dozen wide log reads at once: {most}");
}
