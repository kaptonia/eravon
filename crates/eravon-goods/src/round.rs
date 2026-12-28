use std::cell::RefCell;

use eravon_cands::fault::Absent;
use eravon_cands::guild::GuildView;
use eravon_cands::judge::JudgeView;
use eravon_cands::wire::Wire;
use eravon_roster::adapter::Logs;

#[derive(Default)]
struct Round {
    logs: Vec<(u64, Vec<String>, Logs)>,
    judges: Vec<((u64, String), JudgeView)>,
    guilds: Vec<((u64, String), GuildView)>,
}

thread_local! {
    static ROUND: RefCell<Option<Round>> = const { RefCell::new(None) };
}

pub fn one<T>(f: impl FnOnce() -> T) -> T {
    struct Over(bool);
    impl Drop for Over {
        fn drop(&mut self) {
            if self.0 {
                ROUND.with(|r| *r.borrow_mut() = None);
            }
        }
    }
    let first = ROUND.with(|r| {
        let mut r = r.borrow_mut();
        let first = r.is_none();
        r.get_or_insert_with(Round::default);
        first
    });
    let _over = Over(first);
    f()
}

fn held<T>(f: impl FnOnce(&Round) -> Option<T>) -> Option<T> {
    ROUND.with(|r| r.borrow().as_ref().and_then(f))
}

fn keep(f: impl FnOnce(&mut Round)) {
    ROUND.with(|r| {
        if let Some(r) = r.borrow_mut().as_mut() {
            f(r);
        }
    });
}

pub fn logs_of(w: &Wire, addrs: &[String]) -> Result<Logs, Absent> {
    let mut asked: Vec<String> = addrs.iter().map(|a| a.to_ascii_lowercase()).collect();
    asked.sort();
    asked.dedup();
    let chain = w.table.on;
    if let Some(l) = held(|r| r.logs.iter().find(|(c, had, _)| *c == chain && asked.iter().all(|a| had.contains(a))).map(|(.., l)| l.clone())) {
        return Ok(l);
    }
    let got = eravon_cands::registry::logs_of(w, addrs)?;
    keep(|r| r.logs.push((chain, asked, got.clone())));
    Ok(got)
}

fn each<T: Clone>(chain: u64, named: &[String], had: impl Fn(&(u64, String)) -> Option<T>, read: impl FnOnce(Vec<String>) -> Vec<Result<T, Absent>>, keep: impl Fn((u64, String), T)) -> Vec<Result<T, Absent>> {
    let at = |a: &String| (chain, a.to_ascii_lowercase());
    let mut out: Vec<Option<Result<T, Absent>>> = named.iter().map(|a| had(&at(a)).map(Ok)).collect();
    let mut left: Vec<String> = named.iter().zip(&out).filter(|(_, o)| o.is_none()).map(|(a, _)| a.clone()).collect();
    left.dedup();
    let got = if left.is_empty() { Vec::new() } else { read(left.clone()) };
    for (a, g) in left.iter().zip(got) {
        if let Ok(v) = &g {
            keep(at(a), v.clone());
        }
        for (o, _) in out.iter_mut().zip(named).filter(|(o, n)| o.is_none() && *n == a) {
            *o = Some(g.clone());
        }
    }
    out.into_iter().map(|o| o.unwrap_or(Err(Absent::NoDocument))).collect()
}

pub fn judges(w: &Wire, logs: &Logs, named: &[String]) -> Vec<Result<JudgeView, Absent>> {
    each(
        w.table.on,
        named,
        |k| held(|r| r.judges.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone())),
        |left| {
            let shared = std::sync::Arc::new((w.clone(), logs.clone()));
            eravon_chain::read::side_by_side(left, move |a| eravon_cands::judge::open(&shared.0, &shared.1, &a, ""))
        },
        |k, v| keep(|r| r.judges.push((k, v))),
    )
}

pub fn guild(w: &Wire, logs: &Logs, a: &str) -> Result<GuildView, Absent> {
    let mut got = each(
        w.table.on,
        &[a.to_string()],
        |k| held(|r| r.guilds.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone())),
        |left| left.iter().map(|a| eravon_cands::guild::open(w, logs, a)).collect(),
        |k, v| keep(|r| r.guilds.push((k, v))),
    );
    got.pop().unwrap_or(Err(Absent::NoDocument))
}

#[cfg(test)]
pub(crate) fn told(chain: u64, judge: JudgeView) {
    keep(|r| {
        r.logs.push((chain, vec![judge.address.clone()], Logs::default()));
        r.judges.push(((chain, judge.address.clone()), judge));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn node() -> (Wire, Arc<AtomicUsize>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let at = format!("http://{}", l.local_addr().expect("addr"));
        let asked: Arc<AtomicUsize> = Arc::default();
        let count = asked.clone();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let count = count.clone();
                std::thread::spawn(move || {
                    let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
                    let body = loop {
                        match s.read(&mut buf) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => raw.extend_from_slice(&buf[..n]),
                        }
                        let text = String::from_utf8_lossy(&raw).to_string();
                        if let Some(i) = text.find("\r\n\r\n") {
                            let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                            if raw.len() >= i + 4 + len {
                                break text[i + 4..].to_string();
                            }
                        }
                    };
                    count.fetch_add(1, Ordering::SeqCst);
                    let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                    let method = body.split("\"method\":\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
                    let said = match method.as_str() {
                        "eth_chainId" => "\"0x1\"",
                        "eth_blockNumber" => "\"0x1500000\"",
                        "eth_getLogs" => "[]",
                        "eth_getCode" | "eth_call" => "\"0x\"",
                        "eth_getBlockByNumber" => "{\"number\":\"0x1500000\",\"timestamp\":\"0x68cf4980\"}",
                        _ => "null",
                    };
                    let out = format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{said}}}");
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
                });
            }
        });
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport").with_timeout(std::time::Duration::from_secs(5));
        (Wire { t, table: eravon_chain::endpoints::Table::new(1, vec![at]).expect("a table"), registries: vec!["0x00000000000000000000000000000000000000e1".into()], now: 1_758_412_800 }, asked)
    }

    #[test]
    fn twenty_products_with_one_judge_read_that_judges_records_once_in_a_round() {
        let (w, asked) = node();
        let judge = vec!["0x00000000000000000000000000000000000000B1".to_string()];
        let both = vec![judge[0].clone(), "0x00000000000000000000000000000000000000b2".to_string()];
        let read = |n: usize, whom: &[String]| {
            asked.store(0, Ordering::SeqCst);
            one(|| (0..n).for_each(|_| assert!(logs_of(&w, whom).is_ok())));
            asked.load(Ordering::SeqCst)
        };
        let _first_meeting = read(1, &judge);
        let once = read(1, &judge);
        assert!(once > 0);
        assert_eq!(read(20, &judge), once, "victim: a seller of twenty products whose judge publishes anew and whose window is busy for minutes");
        assert_eq!(read(1, &judge), once, "the next round reads afresh");
        asked.store(0, Ordering::SeqCst);
        one(|| {
            assert!(logs_of(&w, &both).is_ok());
            let had = asked.load(Ordering::SeqCst);
            assert!(logs_of(&w, &judge).is_ok() && asked.load(Ordering::SeqCst) == had, "what was read for more covers less");
        });
        asked.store(0, Ordering::SeqCst);
        assert!(logs_of(&w, &judge).is_ok() && logs_of(&w, &judge).is_ok());
        assert_eq!(asked.load(Ordering::SeqCst), 2 * once, "outside a round nothing is kept");
    }

    #[test]
    fn what_was_read_is_shared_and_what_failed_is_asked_again() {
        let kept: RefCell<Vec<((u64, String), u8)>> = RefCell::default();
        let calls = Cell::new(0);
        let ask = |named: &[&str], fails: bool| {
            let named: Vec<String> = named.iter().map(|x| x.to_string()).collect();
            each(
                1,
                &named,
                |k| kept.borrow().iter().find(|(x, _)| x == k).map(|(_, v)| *v),
                |left| {
                    calls.set(calls.get() + left.len());
                    left.iter().map(|_| if fails { Err(Absent::Unreachable("x".into())) } else { Ok(7) }).collect()
                },
                |k, v| kept.borrow_mut().push((k, v)),
            )
        };
        assert!(ask(&["0xa"], true)[0].is_err());
        assert_eq!((ask(&["0xA"], false)[0].as_ref().ok(), calls.get()), (Some(&7), 2), "victim: a product left out for the whole round by one slow answer");
        assert_eq!((ask(&["0xa", "0xb"], false).len(), calls.get()), (2, 3));
        assert_eq!((ask(&["0xb", "0xa"], true).iter().filter(|x| x.is_ok()).count(), calls.get()), (2, 3));
    }
}
