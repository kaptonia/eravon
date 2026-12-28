use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use eravon::json::Value;
use eravon_chain::rpc;

fn read_request(s: &mut TcpStream) -> Option<Vec<u8>> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
            let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
            if raw.len() >= i + 4 + len {
                return Some(raw[i + 4..i + 4 + len].to_vec());
            }
        }
        match s.read(&mut buf) {
            Ok(0) | Err(_) => return None,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
    }
}

enum Reply {
    Say(u16, String),
    Drop,
}

fn node(rule: impl Fn(&str, usize) -> Reply + Send + Sync + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/", l.local_addr().expect("addr"));
    let asked: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let (a, rule) = (asked.clone(), Arc::new(rule));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (a, rule) = (a.clone(), rule.clone());
            std::thread::spawn(move || {
                let mut s = s;
                while let Some(body) = read_request(&mut s) {
                    let v = eravon::json::parse(&body).unwrap_or(Value::Null);
                    let member = |k: &str| match &v {
                        Value::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, x)| x.clone()),
                        _ => None,
                    };
                    let id = member("id").map(|i| String::from_utf8_lossy(&eravon::json::canon_bytes(&i)).to_string()).unwrap_or_default();
                    let method = match member("method") {
                        Some(Value::Str(m)) => m,
                        _ => String::new(),
                    };
                    let n = {
                        let mut g = a.lock().unwrap_or_else(|e| e.into_inner());
                        g.push(method.clone());
                        g.len() - 1
                    };
                    match rule(&method, n) {
                        Reply::Drop => return,
                        Reply::Say(status, body) => {
                            let body = body.replace("{id}", &id);
                            let head = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                            let _ = s.write_all(head.as_bytes());
                            let _ = s.write_all(body.as_bytes());
                            return;
                        }
                    }
                }
            });
        }
    });
    (url, asked)
}

#[test]
fn an_estimate_is_refused_by_the_one_table_and_a_broadcast_goes_once() {
    eravon_chain::patience::set_waits(Some(Duration::ZERO));
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let who = "0x0000000000000000000000000000000000000001";
    let estimate_says = |reply: fn() -> Reply| {
        let (url, asked) = node(move |m, _| match m {
            "eth_chainId" => Reply::Say(200, "{\"id\":{id},\"result\":\"0x7a69\"}".into()),
            "eth_estimateGas" => reply(),
            _ => Reply::Drop,
        });
        let table = eravon_chain::table::Table::new(1, vec![url]).expect("a table");
        let got = eravon_chain::gas::estimate_pinned(&t, &table, 0x10, Some(who), who, Some("0x0"), Some("0x")).err().map(|f| f.name());
        assert_eq!(asked.lock().expect("asked").iter().filter(|m| *m == rpc::BROADCAST).count(), 0, "nothing sent");
        got
    };
    for (form, reply) in [
        ("429", (|| Reply::Say(429, "Too Many Requests".into())) as fn() -> Reply),
        ("rate", || Reply::Say(200, "{\"id\":{id},\"error\":{\"code\":-32005,\"message\":\"daily request limit exceeded\"}}".into())),
        ("auth", || Reply::Say(200, "{\"id\":{id},\"error\":{\"code\":-32000,\"message\":\"unauthorized: bad api key\"}}".into())),
        ("method", || Reply::Say(200, "{\"id\":{id},\"error\":{\"code\":-32601,\"message\":\"the method does not exist/is not available\"}}".into())),
        ("chain", || Reply::Say(200, "{\"id\":{id},\"error\":{\"code\":-32000,\"message\":\"invalid chain id\"}}".into())),
        ("uncoded", || Reply::Say(200, "{\"id\":{id},\"error\":{\"message\":\"node says no\"}}".into())),
    ] {
        let e = estimate_says(reply);
        assert!(matches!(e, Some("E_CHAIN_ENDPOINT" | "E_CHAIN_TRANSPORT")), "{form}: the endpoint's: {e:?}");
    }
    for (form, reply) in [
        ("revert", (|| Reply::Say(200, "{\"id\":{id},\"error\":{\"code\":3,\"message\":\"execution reverted\"}}".into())) as fn() -> Reply),
        ("coded", || Reply::Say(200, "{\"id\":{id},\"error\":{\"code\":-32000,\"message\":\"node says no\"}}".into())),
        ("internal", || Reply::Say(200, "{\"id\":{id},\"error\":{\"code\":-32603,\"message\":\"internal error\"}}".into())),
    ] {
        assert_eq!(estimate_says(reply), Some("E_CHAIN_EXECUTION"), "{form}: the call's");
    }
    let (url, asked) = node(|m, _| match m {
        "eth_chainId" => Reply::Say(200, "{\"id\":{id},\"result\":\"0x7a69\"}".into()),
        "eth_getTransactionByHash" => Reply::Say(200, "{\"id\":{id},\"result\":null}".into()),
        _ => Reply::Drop,
    });
    let table = eravon_chain::table::Table::new(1, vec![url]).expect("a table");
    let got = eravon_chain::sending::send_everywhere(&t, &table, &[0x02], &format!("0x{}", "ab".repeat(32)));
    assert!(got.is_err(), "no node took it: {got:?}");
    assert_eq!(asked.lock().expect("asked").iter().filter(|m| *m == rpc::BROADCAST).count(), 1, "the broadcast is asked exactly once");
}
