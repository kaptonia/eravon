use crate::blossom::Takes;
use crate::book::{Find, Pulled, Round, Sent};
use crate::event::Event;
use crate::host::{Fan, InTurn, Job};
use crate::json::Value;
use crate::key::Binding;
use crate::letter::Blob;
use crate::observe::Role;
use crate::post::{Landing, Reaching};
use crate::refuse::R;
use crate::relay::{Ear, Heard, Put, Talk};
use crate::wire::{now, Line, Reply, Stop, Wire, MESSAGE_LIMIT};
use crate::ws::{self, Client};
use crate::{file, http};
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub struct Desk<'a>(pub &'a dyn Fan);

const ALONE: &Desk<'static> = &Desk(&InTurn);

fn ran_ms() -> u64 {
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    u64::try_from(BEGAN.get_or_init(Instant::now).elapsed().as_millis()).unwrap_or(u64::MAX)
}

pub struct DeskLine(Client<eravon_net::Line>);

impl Line for DeskLine {
    fn now_ms(&self) -> u64 {
        ran_ms()
    }

    async fn send(&mut self, text: &str) -> Result<(), String> {
        self.0.send_text(text)
    }

    async fn recv(&mut self, wait: Duration) -> Result<Option<String>, Stop> {
        self.0.recv(wait)
    }

    fn close(self) {
        self.0.close();
    }
}

fn target(url: &str) -> Result<eravon_net::Target, String> {
    eravon_net::read_address(url).map_err(|e| format!("{e:?}"))
}

const LOCKING: &str = "the program is locking";

impl Wire for Desk<'_> {
    type Line = DeskLine;

    fn now_ms(&self) -> u64 {
        ran_ms()
    }

    async fn open(&self, url: &str, within: Duration) -> Result<DeskLine, Stop> {
        let t = file::ws_target(url).map_err(|r| Stop::Broke(r.detail))?;
        let t = target(&t.url()).map_err(Stop::Broke)?;
        let line = eravon_net::line(&t, &eravon_net::Limits { deadline: within, max_answer: MESSAGE_LIMIT }).map_err(|f| match f {
            eravon_net::Fail::Closed => Stop::Closed,
            f => Stop::Broke(format!("{f:?}")),
        })?;
        ws::handshake(line, &t.authority(), &t.path, within).map(DeskLine).map_err(Stop::Broke)
    }

    async fn put(&self, url: &str, auth: &str, x: &str, body: &[u8], within: Duration) -> Result<Reply, String> {
        let t = target(url)?;
        let head = format!(
            "PUT {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAuthorization: {auth}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nX-SHA-256: {x}\r\nConnection: close\r\n\r\n",
            t.path,
            t.authority(),
            eravon_net::USER_AGENT,
            body.len(),
        );
        crate::moving::report(0, Some(body.len() as u64));
        let raw = eravon_net::exchange_sent(&t, head.as_bytes(), body, &eravon_net::Limits { deadline: within, max_answer: 1 << 20 }, &mut |sent, total| crate::moving::report(sent, total)).map_err(|f| format!("{f:?}"))?;
        let a = http::read(&raw, true).ok_or("the answer is not HTTP")?;
        Ok(Reply { status: a.status, reason: a.header("x-reason").unwrap_or_default().to_string(), body: a.body })
    }

    async fn get(&self, url: &str, auth: Option<&str>, bytes: u64, idle: Duration) -> Result<Reply, String> {
        let t = target(url)?;
        if t.scheme == eravon_net::Scheme::Https {
            return pulled(url, auth, bytes, idle);
        }
        let limits = eravon_net::Limits { deadline: idle, max_answer: usize::try_from(bytes).unwrap_or(usize::MAX).saturating_add(64 * 1024) };
        let Some(auth) = auth else {
            let got = eravon_net::get(&t, &limits).map_err(|f| format!("{f:?}"))?;
            return Ok(Reply { status: got.status, reason: String::new(), body: got.body });
        };
        if crate::halt::on() {
            return Err(LOCKING.into());
        }
        let req = format!("GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAuthorization: {auth}\r\nConnection: close\r\n\r\n", t.path, t.authority(), eravon_net::USER_AGENT);
        let raw = eravon_net::exchange(&t, req.as_bytes(), &limits).map_err(|f| format!("{f:?}"))?;
        let a = http::read(&raw, true).ok_or("the answer is not HTTP")?;
        Ok(Reply { status: a.status, reason: String::new(), body: a.body })
    }

    async fn head(&self, url: &str, auth: &str, x: &str, bytes: u64, within: Duration) -> Result<Option<u16>, String> {
        headed(url, auth, x, bytes, within)
    }

    async fn landings(&self, all: Vec<Reaching>, each: &mut dyn FnMut(Landing)) {
        let jobs = all.into_iter().map(|r| Box::new(move || now(r.run(ALONE))) as Job).collect();
        self.0.all(jobs, each);
    }

    async fn kept(&self) -> bool {
        true
    }
}

fn pulled(url: &str, auth: Option<&str>, bytes: u64, idle: Duration) -> Result<Reply, String> {
    if crate::halt::on() {
        return Err(LOCKING.into());
    }
    let mut out = Vec::new();
    let p = eravon_net::Pull { idle, most: bytes.saturating_add(64 * 1024), stop: crate::halt::flag() };
    let head: Vec<(&str, &str)> = auth.map(|a| ("Authorization", a)).into_iter().collect();
    crate::moving::report(0, Some(bytes));
    let got = eravon_net::pull_headed(url, &p, &head, &mut out, &mut |seen, length| crate::moving::report(seen, length.or(Some(bytes)))).map_err(|f| format!("{f:?}"))?;
    Ok(Reply { status: got.status, reason: String::new(), body: out })
}

pub struct Relay {
    talk: Talk<DeskLine>,
}

impl std::ops::Deref for Relay {
    type Target = Talk<DeskLine>;
    fn deref(&self) -> &Talk<DeskLine> {
        &self.talk
    }
}

impl Relay {
    pub fn open(url: &str) -> R<Relay> {
        Relay::open_as(url, Role::Inbox)
    }

    pub fn open_as(url: &str, role: Role) -> R<Relay> {
        now(Talk::open(ALONE, url, role)).map(|talk| Relay { talk })
    }

    pub fn auth(&mut self, sk: &[u8; 32], at: u64) -> R<bool> {
        now(self.talk.auth(sk, at))
    }

    pub fn publish(&mut self, e: &Event, auth: Option<&[u8; 32]>, at: u64) -> R<Put> {
        now(self.talk.publish(e, auth, at))
    }

    pub fn query(&mut self, filter: Value, keys: &[[u8; 32]], at: u64, wait: Duration) -> R<(Vec<Event>, bool)> {
        now(self.talk.query(filter, keys, at, wait))
    }

    pub fn subscribe(&mut self, filter: &Value) -> R<String> {
        now(self.talk.subscribe(filter))
    }

    pub fn close(self) {
        self.talk.close();
    }
}

pub struct Live {
    ear: Ear<DeskLine>,
}

impl Live {
    pub fn open(url: &str, filter: Value, keys: Vec<[u8; 32]>, at: u64) -> R<Live> {
        now(Ear::open(ALONE, url, filter, keys, at)).map(|ear| Live { ear })
    }

    pub fn take(&mut self, wait: Duration) -> R<Vec<Heard>> {
        now(self.ear.take(wait))
    }

    pub fn close(self) {
        self.ear.close();
    }
}

pub struct Session {
    round: Round<'static, Desk<'static>>,
}

impl std::ops::Deref for Session {
    type Target = Round<'static, Desk<'static>>;
    fn deref(&self) -> &Self::Target {
        &self.round
    }
}

impl Session {
    pub fn new(urls: &[String], at: u64) -> Session {
        Session { round: Round::new(ALONE, urls, at) }
    }

    pub fn directory(urls: &[String], at: u64) -> Session {
        Session { round: Round::directory(ALONE, urls, at) }
    }

    pub fn query_one(&mut self, url: &str, filter: &Value, keys: &[[u8; 32]]) -> Option<(Vec<Event>, bool)> {
        now(self.round.query_one(url, filter, keys))
    }

    pub fn query_all(&mut self, filter: &Value, keys: &[[u8; 32]]) -> (Vec<Event>, usize) {
        now(self.round.query_all(filter, keys))
    }

    pub fn publish_all(&mut self, e: &Event, auth: Option<&[u8; 32]>) -> Vec<(String, R<Put>)> {
        now(self.round.publish_all(e, auth))
    }

    pub fn bindings_for(&mut self, addresses: &[String]) -> (Vec<Binding>, usize) {
        now(self.round.bindings_for(addresses))
    }

    pub fn find(&mut self, address: &str) -> Find {
        now(self.round.find(address))
    }

    pub fn lists(&mut self, key: &[u8; 32]) -> (Vec<String>, Vec<String>) {
        now(self.round.lists(key))
    }

    pub fn senders(&mut self, pubkeys: &[[u8; 32]]) -> (BTreeMap<[u8; 32], Vec<String>>, usize) {
        now(self.round.senders(pubkeys))
    }

    pub fn close(self) {
        self.round.close();
    }
}

pub fn deliver(letter: &Event, keys: &[[u8; 32]], to: &[u8; 32], relays: &[String], auth: &[u8; 32], at: u64) -> R<Sent> {
    now(crate::book::deliver_over(ALONE, letter, keys, to, relays, auth, at))
}

pub fn pull(keys: &[[u8; 32]], relays: &[String], since_of: &dyn Fn(&str) -> u64, at: u64) -> Pulled {
    now(crate::book::pull_over(ALONE, keys, relays, since_of, at))
}

pub fn put_file(name: &str, plain: &[u8], servers: &[String], sk: &[u8; 32], at: u64) -> R<(Blob, [u8; 32])> {
    now(crate::book::put_file_over(ALONE, name, plain, servers, sk, at))
}

pub fn put_sealed(ct: &[u8], servers: &[String], sk: &[u8; 32], at: u64) -> R<String> {
    now(crate::book::put_sealed_over(ALONE, ct, servers, sk, at))
}

pub fn get_file(b: &Blob, key: &[u8; 32], also: &[String], sk: &[u8; 32], at: u64) -> R<Vec<u8>> {
    now(crate::book::get_file_over(ALONE, b, key, also, sk, at))
}

pub fn upload(server: &str, sk: &[u8; 32], ct: &[u8], at: u64) -> R<String> {
    now(crate::blossom::upload_over(ALONE, server, sk, ct, at))
}

pub fn fetch(url: &str, bytes: u64, retry_key: Option<(&[u8; 32], &[u8; 32], u64)>) -> R<Vec<u8>> {
    now(crate::blossom::fetch_over(ALONE, url, bytes, retry_key))
}

pub fn probe(server: &str, sk: &[u8; 32], at: u64) -> Takes {
    now(crate::blossom::probe_over(ALONE, server, sk, at))
}

fn headed(url: &str, auth: &str, x: &str, bytes: u64, within: Duration) -> Result<Option<u16>, String> {
    let t = target(url)?;
    let req = format!(
        "HEAD {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAuthorization: {auth}\r\nX-SHA-256: {x}\r\nX-Content-Length: {bytes}\r\nX-Content-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
        t.path,
        t.authority(),
        eravon_net::USER_AGENT,
    );
    let said = |f: eravon_net::Fail| format!("{f:?}");
    let mut line = eravon_net::line(&t, &eravon_net::Limits { deadline: within, max_answer: 64 * 1024 }).map_err(said)?;
    line.send(req.as_bytes(), within).map_err(said)?;
    let mut got = Vec::new();
    let mut buf = [0u8; 4096];
    let until = Instant::now() + within;
    while http::head_of(&got).is_none() && got.len() < 64 * 1024 {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        match line.read(&mut buf, left) {
            Ok(Some(n)) => got.extend_from_slice(&buf[..n]),
            Ok(None) => {}
            Err(_) => break,
        }
    }
    Ok(http::head_of(&got).map(|h| h.0))
}
