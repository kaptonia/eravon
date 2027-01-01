use eravon_casepost::json::{self, Value};
use eravon_casepost::post::{Landing, Reaching};
use eravon_casepost::wire::{Line, Reply, Stop, Wire, MESSAGE_LIMIT, PING_EVERY, PONG_WITHIN};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};
use std::time::Duration;

pub const TOGETHER: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub to: String,
    pub value: String,
    pub data: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Purse { chain: u64, moves: Vec<Move>, whole: bool, from: Option<String> },
    Open { url: String, within_ms: u64 },
    Say { line: u64, text: String },
    Put { url: String, headers: Vec<(&'static str, String)>, body: Vec<u8>, within_ms: u64 },
    Get { url: String, headers: Vec<(&'static str, String)>, most: u64, idle_ms: u64 },
    Head { url: String, headers: Vec<(&'static str, String)>, within_ms: u64 },
    Post { url: String, headers: Vec<(&'static str, String)>, body: Vec<u8>, most: u64, within_ms: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub ticket: u64,
    pub what: What,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    Whole,
    Late,
    Broke,
}

impl Came {
    pub fn of(n: u32) -> Came {
        match n {
            0 => Came::Whole,
            1 => Came::Late,
            _ => Came::Broke,
        }
    }

    fn why(self) -> &'static str {
        match self {
            Came::Late => "no answer in time",
            _ => "the connection broke",
        }
    }
}

#[derive(Debug)]
struct Answer {
    came: Came,
    status: u16,
    body: Vec<u8>,
}

#[derive(Debug)]
struct Open {
    heard: VecDeque<String>,
    down: Option<String>,
    last_ms: u64,
    probed_ms: Option<u64>,
}

#[derive(Debug, Default)]
struct Wait {
    opens: bool,
    got: Option<Answer>,
}

#[derive(Debug, Default)]
struct Sky {
    now_ms: u64,
    next: u64,
    asks: Vec<Ask>,
    drops: Vec<u64>,
    waits: BTreeMap<u64, Wait>,
    lines: BTreeMap<u64, Open>,
    wake_ms: Option<u64>,
}

impl Sky {
    fn asked(&mut self, what: What) -> u64 {
        self.next += 1;
        self.waits.insert(self.next, Wait { opens: matches!(what, What::Open { .. }), got: None });
        self.asks.push(Ask { ticket: self.next, what });
        self.next
    }

    fn wake(&mut self, at: u64) {
        self.wake_ms = Some(self.wake_ms.map_or(at, |w| w.min(at)));
    }
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

pub trait Stored {
    fn mark(&self) -> u64;
    fn settled(&self, mark: u64) -> Option<bool>;
}

#[derive(Clone)]
pub struct Air {
    sky: Rc<RefCell<Sky>>,
    kept: Rc<dyn Stored>,
    together: usize,
}

const ALIVE: &str = "alive";

impl Air {
    pub fn new(kept: Rc<dyn Stored>, first: u64) -> Air {
        Air { sky: Rc::new(RefCell::new(Sky { next: first, ..Sky::default() })), kept, together: TOGETHER }
    }

    pub fn one_at_a_time(self) -> Air {
        Air { together: 1, ..self }
    }

    pub fn at(&self, now_ms: u64) {
        let mut s = self.sky.borrow_mut();
        s.now_ms = s.now_ms.max(now_ms);
        s.wake_ms = None;
    }

    pub fn wake_ms(&self) -> Option<u64> {
        self.sky.borrow().wake_ms
    }

    pub fn last(&self) -> u64 {
        self.sky.borrow().next
    }

    pub fn asked(&self) -> Vec<Ask> {
        std::mem::take(&mut self.sky.borrow_mut().asks)
    }

    pub fn dropped(&self) -> Vec<u64> {
        std::mem::take(&mut self.sky.borrow_mut().drops)
    }

    pub fn answer(&self, ticket: u64, came: Came, status: u16, body: Vec<u8>) {
        let mut s = self.sky.borrow_mut();
        let now = s.now_ms;
        let Some(w) = s.waits.get_mut(&ticket).filter(|w| w.got.is_none()) else { return };
        w.got = Some(Answer { came, status, body });
        if w.opens && came == Came::Whole {
            s.lines.insert(ticket, Open { heard: VecDeque::new(), down: None, last_ms: now, probed_ms: None });
        }
    }

    pub fn heard(&self, line: u64, text: Vec<u8>) {
        let mut s = self.sky.borrow_mut();
        let now = s.now_ms;
        let Some(l) = s.lines.get_mut(&line).filter(|l| l.down.is_none()) else { return };
        l.last_ms = now;
        l.probed_ms = None;
        match String::from_utf8(text) {
            Ok(t) if t.len() <= MESSAGE_LIMIT => {
                if !of_the_probe(&t) {
                    l.heard.push_back(t);
                }
            }
            Ok(_) => l.down = Some("a message past the bound".into()),
            Err(_) => l.down = Some("a message that is not text".into()),
        }
    }

    pub fn hung_up(&self, line: u64) {
        if let Some(l) = self.sky.borrow_mut().lines.get_mut(&line) {
            l.down.get_or_insert_with(|| "the relay closed the connection".into());
        }
    }

    pub async fn until(&self, at_ms: u64) {
        poll_fn(|_| {
            let mut s = self.sky.borrow_mut();
            if s.now_ms >= at_ms {
                return Poll::Ready(());
            }
            s.wake(at_ms);
            Poll::Pending
        })
        .await
    }

    async fn answered(&self, what: What, within: Option<Duration>) -> (u64, Answer) {
        let (ticket, until) = {
            let mut s = self.sky.borrow_mut();
            let until = within.map(|d| s.now_ms.saturating_add(millis(d)));
            (s.asked(what), until)
        };
        let _held = Held { sky: self.sky.clone(), ticket };
        poll_fn(|_| {
            let mut s = self.sky.borrow_mut();
            if let Some(a) = s.waits.get_mut(&ticket).and_then(|w| w.got.take()) {
                s.waits.remove(&ticket);
                return Poll::Ready((ticket, a));
            }
            match until {
                Some(at) if s.now_ms >= at => return Poll::Ready((ticket, Answer { came: Came::Late, status: 0, body: Vec::new() })),
                Some(at) => s.wake(at),
                None => {}
            }
            Poll::Pending
        })
        .await
    }
}

fn of_the_probe(text: &str) -> bool {
    let v = json::parse(text.as_bytes());
    v.as_ref().and_then(Value::arr).and_then(|a| a.get(1)).and_then(Value::str) == Some(ALIVE)
}

fn probe() -> String {
    let nothing = Value::Obj(vec![("ids".into(), Value::Arr(vec![Value::Str("0".repeat(64))])), ("limit".into(), Value::n(1))]);
    json::wire(&Value::Arr(vec![Value::s("REQ"), Value::s(ALIVE), nothing]))
}

struct Held {
    sky: Rc<RefCell<Sky>>,
    ticket: u64,
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut s = self.sky.borrow_mut();
        if s.waits.remove(&self.ticket).is_some() {
            s.lines.remove(&self.ticket);
            s.drops.push(self.ticket);
        }
    }
}

pub struct AirLine {
    air: Air,
    line: u64,
}

impl Drop for AirLine {
    fn drop(&mut self) {
        let mut s = self.air.sky.borrow_mut();
        if s.lines.remove(&self.line).is_some() {
            s.drops.push(self.line);
        }
    }
}

impl Line for AirLine {
    fn now_ms(&self) -> u64 {
        self.air.sky.borrow().now_ms
    }

    async fn send(&mut self, text: &str) -> Result<(), String> {
        let mut s = self.air.sky.borrow_mut();
        match s.lines.get(&self.line).map(|l| l.down.clone()) {
            Some(None) => {
                let line = self.line;
                s.asks.push(Ask { ticket: 0, what: What::Say { line, text: text.to_string() } });
                Ok(())
            }
            Some(Some(why)) => Err(why),
            None => Err("closed".into()),
        }
    }

    async fn recv(&mut self, wait: Duration) -> Result<Option<String>, Stop> {
        let until = self.now_ms().saturating_add(millis(wait));
        poll_fn(|_| {
            let mut s = self.air.sky.borrow_mut();
            let now = s.now_ms;
            let Some(l) = s.lines.get_mut(&self.line) else { return Poll::Ready(Err(Stop::Broke("closed".into()))) };
            if let Some(t) = l.heard.pop_front() {
                return Poll::Ready(Ok(Some(t)));
            }
            if let Some(why) = &l.down {
                return Poll::Ready(Err(Stop::Broke(why.clone())));
            }
            if now >= until {
                return Poll::Ready(Ok(None));
            }
            let mut probes = false;
            let next = match l.probed_ms {
                Some(at) if now >= at + millis(PONG_WITHIN) => {
                    l.down = Some("the relay did not answer in time".into());
                    return Poll::Ready(Err(Stop::Broke("the relay did not answer in time".into())));
                }
                Some(at) => at + millis(PONG_WITHIN),
                None if now >= l.last_ms + millis(PING_EVERY) => {
                    l.probed_ms = Some(now);
                    probes = true;
                    now + millis(PONG_WITHIN)
                }
                None => l.last_ms + millis(PING_EVERY),
            };
            if probes {
                s.asks.push(Ask { ticket: 0, what: What::Say { line: self.line, text: probe() } });
            }
            s.wake(until.min(next));
            Poll::Pending
        })
        .await
    }

    fn close(self) {}
}

fn auth(token: &str) -> (&'static str, String) {
    ("Authorization", token.to_string())
}

impl Wire for Air {
    type Line = AirLine;

    fn now_ms(&self) -> u64 {
        self.sky.borrow().now_ms
    }

    async fn open(&self, url: &str, within: Duration) -> Result<AirLine, Stop> {
        let what = What::Open { url: url.to_string(), within_ms: millis(within) };
        match self.answered(what, Some(within)).await {
            (line, a) if a.came == Came::Whole => Ok(AirLine { air: self.clone(), line }),
            (_, a) => Err(Stop::Broke(a.came.why().into())),
        }
    }

    async fn put(&self, url: &str, token: &str, x: &str, body: &[u8], within: Duration) -> Result<Reply, String> {
        let headers = vec![auth(token), ("Content-Type", "application/octet-stream".into()), ("X-SHA-256", x.to_string())];
        reply(self.answered(What::Put { url: url.to_string(), headers, body: body.to_vec(), within_ms: millis(within) }, Some(within)).await.1)
    }

    async fn get(&self, url: &str, token: Option<&str>, bytes: u64, idle: Duration) -> Result<Reply, String> {
        reply(self.answered(What::Get { url: url.to_string(), headers: token.map(auth).into_iter().collect(), most: bytes.saturating_add(64 * 1024), idle_ms: millis(idle) }, None).await.1)
    }

    async fn head(&self, url: &str, token: &str, x: &str, bytes: u64, within: Duration) -> Result<Option<u16>, String> {
        let headers = vec![auth(token), ("X-SHA-256", x.to_string()), ("X-Content-Length", bytes.to_string()), ("X-Content-Type", "application/octet-stream".into())];
        reply(self.answered(What::Head { url: url.to_string(), headers, within_ms: millis(within) }, Some(within)).await.1).map(|r| Some(r.status))
    }

    async fn landings(&self, all: Vec<Reaching>, each: &mut dyn FnMut(Landing)) {
        let mut left: VecDeque<Reaching> = all.into();
        let mut going: Vec<Pin<Box<dyn Future<Output = Landing> + '_>>> = Vec::new();
        poll_fn(|c: &mut Context<'_>| {
            loop {
                while going.len() < self.together {
                    let Some(r) = left.pop_front() else { break };
                    going.push(Box::pin(r.run(self)));
                }
                let before = going.len();
                going.retain_mut(|g| match g.as_mut().poll(c) {
                    Poll::Ready(l) => {
                        each(l);
                        false
                    }
                    Poll::Pending => true,
                });
                if going.is_empty() && left.is_empty() {
                    return Poll::Ready(());
                }
                if going.len() == before || left.is_empty() {
                    return Poll::Pending;
                }
            }
        })
        .await
    }

    async fn kept(&self) -> bool {
        let mark = self.kept.mark();
        poll_fn(|_| self.kept.settled(mark).map_or(Poll::Pending, Poll::Ready)).await
    }
}

fn reply(a: Answer) -> Result<Reply, String> {
    if a.came != Came::Whole {
        return Err(a.came.why().into());
    }
    let ok = (200..300).contains(&a.status);
    let (reason, body) = if ok { (String::new(), a.body) } else { (String::from_utf8_lossy(&a.body).into_owned(), Vec::new()) };
    Ok(Reply { status: a.status, reason, body })
}
