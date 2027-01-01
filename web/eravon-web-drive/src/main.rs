#![forbid(unsafe_code)]

use eravon_literals::json::{read, read_raw, write, In, Out, Raw};
use eravon_web_core::{Ask, Done, Host, Reply, Turn, Web, What};
use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LONGEST_MS: u64 = 120_000;
const NAP_MS: u64 = 50;

fn clock() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn here(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = host.strip_prefix("localhost:").map_or_else(|| host.to_string(), |port| format!("127.0.0.1:{port}"));
    let at: std::net::SocketAddr = host.parse().ok()?;
    at.ip().is_loopback().then(|| (host, if path.is_empty() { "/".into() } else { path.to_string() }))
}

fn asked(verb: &str, url: &str, body: &[u8], within_ms: u64) -> std::io::Result<(u16, Vec<u8>)> {
    let broke = || std::io::Error::other("no answer");
    let (host, path) = here(url).ok_or_else(broke)?;
    let mut s = std::net::TcpStream::connect(&host)?;
    s.set_read_timeout(Some(Duration::from_millis(within_ms.max(1))))?;
    s.write_all(format!("{verb} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes())?;
    s.write_all(body)?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw)?;
    let at = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(broke)?;
    let head = String::from_utf8_lossy(&raw[..at]).to_ascii_lowercase();
    let status = head.split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or_else(broke)?;
    let said = raw.split_off(at + 4);
    Ok((status, if head.contains("transfer-encoding: chunked") { joined(&said).ok_or_else(broke)? } else { said }))
}

fn joined(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let at = b.windows(2).position(|w| w == b"\r\n")?;
        let n = usize::from_str_radix(std::str::from_utf8(&b[..at]).ok()?.split(';').next()?.trim(), 16).ok()?;
        if n == 0 {
            return Some(out);
        }
        out.extend_from_slice(b.get(at + 2..at + 2 + n)?);
        b = b.get(at + 4 + n..)?;
    }
}

struct Page {
    web: Web,
    kept: BTreeMap<String, Vec<u8>>,
    files: Vec<(String, Vec<u8>)>,
    asks: VecDeque<Ask>,
    purses: Vec<(u64, u64, Vec<eravon_web_core::Move>, bool)>,
    ahead_ms: u64,
    here: String,
    args: String,
    judges: Vec<String>,
    began: String,
}

fn quoted(s: &str) -> String {
    String::from_utf8_lossy(&write(&Out::S(s.to_string()))).into_owned()
}

impl Page {
    fn now(&self) -> u64 {
        clock() + self.ahead_ms
    }

    fn took(&mut self, turn: Turn) -> Option<Reply> {
        let mut turns = VecDeque::from([turn]);
        let mut said = None;
        while let Some(t) = turns.pop_front() {
            self.asks.extend(t.ask);
            self.asks.retain(|a| !t.drop.contains(&a.ticket));
            if let Done::Said(r) = t.done {
                self.goes(&r);
                said = Some(r);
            }
            if let Some(s) = t.save {
                for (k, b) in s.changes {
                    match b {
                        Some(b) => self.kept.insert(k, b),
                        None => self.kept.remove(&k),
                    };
                }
                turns.push_back(self.web.saved(s.id, true, self.now()));
            }
            if let Some(g) = t.give {
                self.files.push((g.name, g.bytes));
                turns.push_back(self.web.given(g.id, true, self.now()));
            }
        }
        said
    }

    fn goes(&mut self, r: &Reply) {
        let Some(to) = &r.goto else { return };
        self.here = to.split('.').next().unwrap_or_default().to_string();
        let args = r.out(self.web.lang()).into_iter().find(|(k, _)| *k == "args").map(|(_, v)| v);
        self.args = args.map_or("{}".into(), |v| String::from_utf8_lossy(&write(&v)).into_owned());
    }

    fn one(&mut self) -> Option<Reply> {
        if let Some(a) = self.asks.pop_front() {
            let (came, status, body) = match &a.what {
                What::Say { .. } => return None,
                What::Purse { chain, moves, whole, .. } => {
                    self.purses.push((a.ticket, *chain, moves.clone(), *whole));
                    return None;
                }
                What::Post { url, body, within_ms, .. } => asked("POST", url, body, *within_ms).map_or((2, 0, Vec::new()), |(s, b)| (0, u32::from(s), b)),
                What::Get { url, idle_ms, .. } => asked("GET", url, b"", *idle_ms).map_or((2, 0, Vec::new()), |(s, b)| (0, u32::from(s), b)),
                _ => (2, 0, Vec::new()),
            };
            let t = self.web.answer(a.ticket, came, status, body, self.now());
            return self.took(t);
        }
        let t = self.web.tick(self.now());
        let waits = t.wake_ms.is_none_or(|w| w > self.now()) && t.ask.is_empty() && t.save.is_none() && t.give.is_none();
        let said = self.took(t);
        if waits {
            std::thread::sleep(Duration::from_millis(NAP_MS));
        }
        said
    }

    fn step(&mut self, name: &str, args: &str) -> Result<Reply, String> {
        let asked = format!(r#"{{"args":{args},"at":{{"screen":{},"state":"","args":{}}}}}"#, quoted(&self.here), self.args);
        let now = self.now();
        let s = self.web.step(name, asked.as_bytes(), now);
        if !s.more {
            self.goes(&s.reply);
            return Ok(s.reply);
        }
        let end = clock() + LONGEST_MS;
        while clock() < end {
            if let Some(r) = self.one() {
                return Ok(r);
            }
        }
        Err(format!("{name} does not end"))
    }

    fn open(&mut self, screen: &str, args: &str) -> Result<Reply, String> {
        let r = self.step("Open", &format!(r#"{{"screen":{},"state":null,"args":{args},"by":"go"}}"#, quoted(screen)))?;
        if r.goto.is_none() {
            (self.here, self.args) = (screen.to_string(), args.to_string());
        }
        Ok(r)
    }

    fn state(&self) -> String {
        let page = self.web.page(&self.here).map(|p| write(&p)).and_then(|b| read(&b).ok());
        page.as_ref().and_then(|p| p.get("state")).and_then(In::as_str).unwrap_or(&self.here).to_string()
    }

    fn until(&mut self, states: &[String]) -> Result<(), String> {
        let end = clock() + LONGEST_MS;
        while clock() < end {
            if states.contains(&self.state()) {
                return Ok(());
            }
            self.one();
        }
        Err(format!("still {}", self.state()))
    }
}

fn text(v: &Raw, k: &str) -> String {
    v.get(k).and_then(Raw::as_str).unwrap_or_default().to_string()
}

fn inner(line: &str, k: &str) -> String {
    let v = read(line.as_bytes()).ok().and_then(|v| v.get(k).cloned());
    v.map_or("{}".into(), |v| String::from_utf8_lossy(&write(&out_of(&v))).into_owned())
}

fn out_of(v: &In) -> Out {
    match v {
        In::Null => Out::Null,
        In::Bool(b) => Out::B(*b),
        In::Int(n) => Out::N(u64::try_from(*n).unwrap_or(0)),
        In::Str(s) => Out::S(s.clone()),
        In::Arr(a) => Out::A(a.iter().map(out_of).collect()),
        In::Obj(m) => Out::O(m.iter().map(|(k, v)| (&*Box::leak(k.clone().into_boxed_str()), out_of(v))).collect()),
    }
}

fn does(p: &mut Page, line: &str) -> Result<Vec<(&'static str, Out)>, String> {
    let v = read_raw(line.as_bytes()).map_err(|_| "not json".to_string())?;
    let said = |p: &Page, r: Reply| vec![("reply", Out::O(r.out(p.web.lang()))), ("state", Out::S(p.state()))];
    match text(&v, "do").as_str() {
        "start" => {
            p.judges = vec![text(&v, "judges")];
            p.web.reads_judges_at(p.judges.clone());
            p.ahead_ms = text(&v, "now").parse::<u64>().map_or(0, |n| (n * 1_000).saturating_sub(clock()));
            p.began = inner(line, "args");
            let r = p.step("Start", &p.began.clone())?;
            Ok(said(p, r))
        }
        "reload" => {
            p.web = Web::new(p.kept.clone(), env!("CARGO_PKG_VERSION"), Host::real());
            p.web.reads_judges_at(p.judges.clone());
            p.asks.clear();
            p.purses.clear();
            (p.here, p.args) = (String::new(), "{}".into());
            let r = p.step("Start", &p.began.clone())?;
            Ok(said(p, r))
        }
        "open" => {
            let r = p.open(&text(&v, "screen"), &inner(line, "args"))?;
            Ok(said(p, r))
        }
        "step" => {
            let r = p.step(&text(&v, "name"), &inner(line, "args"))?;
            Ok(said(p, r))
        }
        "until" => {
            let states: Vec<String> = text(&v, "state").split('|').map(str::to_string).collect();
            p.until(&states)?;
            Ok(vec![("state", Out::S(p.state()))])
        }
        "pass" => {
            let end = clock() + text(&v, "ms").parse::<u64>().unwrap_or(0);
            while clock() < end {
                p.one();
            }
            Ok(vec![("state", Out::S(p.state()))])
        }
        "now" => {
            p.ahead_ms = (text(&v, "now").parse::<u64>().unwrap_or(0) * 1_000).saturating_sub(clock());
            Ok(Vec::new())
        }
        "bring" => {
            let bytes = std::fs::read(text(&v, "file")).map_err(|e| e.to_string())?;
            p.web.bring_order(bytes);
            let end = clock() + LONGEST_MS;
            while clock() < end {
                if let Some(r) = p.one() {
                    return Ok(said(p, r));
                }
            }
            Err("the order file is not taken".into())
        }
        "page" => Ok(vec![("page", p.web.page(&text(&v, "name")).unwrap_or(Out::Null))]),
        "picks" => {
            let hex = text(&v, "hex");
            let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
            let (name, size) = (text(&v, "name"), bytes.len());
            let id = p.web.file(&name, bytes);
            let r = p.step("ev-pick", &format!(r#"{{"files":[{{"name":{},"size":{size},"file":{id}}}]}}"#, quoted(&name)))?;
            Ok(said(p, r))
        }
        "given" => {
            let (name, bytes) = p.files.last().ok_or("no file was given")?;
            std::fs::write(text(&v, "to"), bytes).map_err(|e| e.to_string())?;
            Ok(vec![("name", Out::S(name.clone()))])
        }
        "purses" => {
            let all = p.purses.iter().map(|(_, chain, moves, whole)| Out::O(vec![("chain", Out::N(*chain)), ("moves", Out::A(moves.iter().map(|m| Out::O(vec![("data", Out::S(m.data.clone())), ("to", Out::S(m.to.clone())), ("value", Out::S(m.value.clone()))])).collect())), ("whole", Out::B(*whole))])).collect();
            Ok(vec![("purses", Out::A(all))])
        }
        "purse-said" => {
            if p.purses.is_empty() {
                return Err("no wallet was asked".into());
            }
            let (ticket, ..) = p.purses.remove(0);
            let came = text(&v, "came").parse().unwrap_or(0);
            let t = p.web.answer(ticket, came, 200, inner(line, "args").into_bytes(), p.now());
            p.took(t);
            Ok(vec![("state", Out::S(p.state()))])
        }
        "orders" => {
            let one = |o: &eravon_web_core::book::Order| Out::O(vec![("id", Out::S(o.id.clone())), ("instance", Out::S(o.pack.instance.clone())), ("pack", Out::S(o.bytes.to_string()))]);
            Ok(vec![("orders", Out::A(p.web.orders_here().iter().map(one).collect()))])
        }
        other => Err(format!("no {other}")),
    }
}

fn main() {
    let mut p = Page { web: Web::new([], env!("CARGO_PKG_VERSION"), Host::real()), kept: BTreeMap::new(), files: Vec::new(), asks: VecDeque::new(), purses: Vec::new(), ahead_ms: 0, here: String::new(), args: "{}".into(), judges: Vec::new(), began: "{}".into() };
    for line in std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
        let mut said = match does(&mut p, &line) {
            Ok(m) => m,
            Err(e) => vec![("error", Out::S(e))],
        };
        said.sort_by_key(|(k, _)| *k);
        println!("{}", String::from_utf8_lossy(&write(&Out::O(said))));
        let _ = std::io::stdout().flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_this_machine_and_no_other() {
        for (url, yes) in [("http://127.0.0.1:8545", true), ("http://127.0.0.1:8545/a", true), ("http://[::1]:80/x", true), ("http://1.1.1.1:80", false), ("https://127.0.0.1:1", false), ("http://localhost:1", true), ("http://localhost.a.example:1", false), ("http://a.example", false)] {
            assert_eq!(here(url).is_some(), yes, "victim: a node on the open net asked by a test: {url}");
        }
    }
}
