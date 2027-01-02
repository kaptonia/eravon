#[path = "../../../crates/eravon-casepost-stand/tests/reel/mod.rs"]
mod reel;

use eravon_casepost::event::Event;
use eravon_casepost::host::Said;
use eravon_casepost::letter::Type;
use eravon_casepost::outbox::Outbox;
use eravon_casepost::post::{self, CaseRef, Pulled, Sent, Stored, Switched};
use eravon_casepost::relay::{Ear, Heard, Put};
use eravon_casepost::{book, json, letter};
use eravon_web_post::air::Stored as Kept;
use eravon_web_post::{Air, Ask, Came, What};
use reel::scene::stand::tape::{Reel, Way};
use reel::scene::{Mem, NOW};
use reel::{run, Goes, SCENES};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::future::Future;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

struct Always;

impl Kept for Always {
    fn mark(&self) -> u64 {
        0
    }

    fn settled(&self, _mark: u64) -> Option<bool> {
        Some(true)
    }
}

struct Page {
    air: Air,
    reel: Reel,
    lines: Cell<usize>,
    asks: Cell<usize>,
    at: RefCell<BTreeMap<u64, (usize, usize)>>,
}

impl Page {
    fn plays_on(&self, ticket: u64) {
        let mut at = self.at.borrow_mut();
        let (line, i) = at.get_mut(&ticket).expect("a line that was opened");
        while let Some((Way::Said, text)) = self.reel.lines[*line].frames.get(*i) {
            self.air.heard(ticket, text.clone().into_bytes());
            *i += 1;
        }
    }

    fn does(&self, a: Ask) {
        match a.what {
            What::Purse { .. } => unreachable!("no wallet is asked here"),
            What::Open { url, .. } if self.reel.lines.get(self.lines.get()).is_none_or(|l| l.url != url) => self.air.answer(a.ticket, Came::Broke, 0, Vec::new()),
            What::Open { .. } => {
                self.at.borrow_mut().insert(a.ticket, (self.lines.replace(self.lines.get() + 1), 0));
                self.air.answer(a.ticket, Came::Whole, 0, Vec::new());
                self.plays_on(a.ticket);
            }
            What::Say { line, text } => {
                let (l, i) = self.at.borrow()[&line];
                assert_eq!(self.reel.lines[l].frames.get(i), Some(&(Way::Heard, text.clone())), "victim: the other end of a page, who is told something else than by the desktop: line {l} frame {i}");
                self.at.borrow_mut().insert(line, (l, i + 1));
                self.plays_on(line);
                if text.starts_with("[\"EVENT\"") && self.reel.lines[l].frames.len() == i + 1 {
                    self.air.hung_up(line);
                }
            }
            What::Put { url, headers, body, .. } => self.asked(a.ticket, "PUT", url, headers, &body),
            What::Get { url, headers, .. } => self.asked(a.ticket, "GET", url, headers, &[]),
            What::Head { url, headers, .. } => self.asked(a.ticket, "HEAD", url, headers, &[]),
            What::Post { url, headers, body, .. } => self.asked(a.ticket, "POST", url, headers, &body),
        }
    }

    fn asked(&self, ticket: u64, method: &str, url: String, headers: Vec<(&'static str, String)>, body: &[u8]) {
        let want = &self.reel.asks[self.asks.replace(self.asks.get() + 1)];
        let mut said: Vec<(String, String)> = headers.into_iter().map(|(k, v)| (k.to_ascii_lowercase(), v)).collect();
        said.sort();
        let mut head: Vec<(String, String)> = want.head.iter().filter(|(k, _)| k != "content-length").cloned().collect();
        head.sort();
        assert_eq!((method, url, said, body), (want.method.as_str(), format!("{}{}", want.url, want.path), head, want.body.as_slice()));
        let ok = (200..300).contains(&want.status);
        self.air.answer(ticket, Came::Whole, want.status, if ok { want.answer.clone() } else { want.reason.clone().into_bytes() });
    }

    fn now<T>(&self, work: impl Future<Output = T>) -> T {
        let mut work = std::pin::pin!(work);
        let mut c = Context::from_waker(Waker::noop());
        for _ in 0..100_000 {
            self.air.at(NOW * 1000);
            if let Poll::Ready(x) = work.as_mut().poll(&mut c) {
                self.air.asked().into_iter().for_each(|a| self.does(a));
                return x;
            }
            let asks = self.air.asked();
            assert!(!asks.is_empty(), "it waits for nothing");
            asks.into_iter().for_each(|a| self.does(a));
        }
        panic!("it never ends");
    }
}

impl Goes for Page {
    fn publish(&self, h: &Mem, force: bool) -> Vec<(String, Option<Said>)> {
        let set = h.set.borrow().clone();
        self.now(post::publish_told_over(&self.air, h, &h.me, &set, force))
    }

    fn deliver(&self, h: &Mem, c: &CaseRef, id: &str) -> Result<Sent, Said> {
        self.now(post::deliver_over(&self.air, h, &h.me, c, id))
    }

    fn resend(&self, h: &Mem, c: &CaseRef, id: &str, only: Option<&str>) -> Result<Sent, Said> {
        self.now(post::resend_over(&self.air, h, &h.me, c, id, only))
    }

    fn pull(&self, h: &Mem, ob: Option<&dyn Outbox>) -> Result<Pulled, Said> {
        self.now(post::pull_all_over(&self.air, h, ob))
    }

    fn receiving(&self, h: &Mem, c: &CaseRef, on: bool) -> Result<Switched, Said> {
        self.now(post::receiving_over(&self.air, h, &h.me, c, on, eravon_casepost::host::Host::stamp(h)))
    }

    fn fetch(&self, h: &Mem, c: &CaseRef, id: &str) -> Result<String, Said> {
        let (s, f) = self.now(post::fetch_file_over(&self.air, h, &h.me, c, id))?;
        let told = self.now(post::fetched_over(&self.air, h, &h.me, c, &s, &f, "/tmp/x"))?;
        Ok(format!("{told} {}", String::from_utf8_lossy(&f.plain)))
    }

    fn receipt(&self, h: &Mem, c: &CaseRef, s: &Stored) -> Result<String, Said> {
        let me = book::Me::of(h, &h.me)?;
        let set = h.set.borrow().clone();
        let got = letter::read(&s.letter).map(|l| l.blobs.iter().map(|b| b.ox).collect()).unwrap_or_default();
        self.now(post::simple_over(&self.air, h, &h.me, &me, &set, c, &s.line, Type::Receipt, Some((s, got))))
    }

    fn bindings(&self, keys: &[[u8; 32]]) -> (Vec<Event>, bool) {
        self.now(post::bindings_asked_over(&self.air, keys, NOW))
    }

    fn post(&self, url: &str, e: &Event) -> bool {
        let urls = [url.to_string()];
        let mut r = book::Round::new(&self.air, &urls, NOW);
        let took = self.now(r.publish_all(e, None)).into_iter().all(|(_, r)| r == Ok(Put::Taken));
        r.close();
        took
    }

    fn listen(&self, h: &Mem, url: &str) -> usize {
        let me = book::Me::of(h, &h.me).expect("a key");
        let mut l = self.now(Ear::open(&self.air, url, post::live_filter(&[me.comm], post::since(h, &h.me, url)), vec![me.comm], NOW)).expect("a line");
        let mut kept = 0;
        loop {
            for x in self.now(l.take(std::time::Duration::from_secs(10))).expect("the line stands") {
                match x {
                    Heard::Wrap(e) => kept += self.now(post::take_pushed_over(&self.air, h, vec![e])).expect("judged"),
                    Heard::CaughtUp => {
                        post::caught_up(h, url);
                        l.close();
                        return kept;
                    }
                }
            }
        }
    }
}

#[test]
fn a_page_given_the_same_answers_sends_the_same_frames_and_keeps_the_same_books() {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/eravon-casepost-stand/tests/fixtures/reel");
    for s in &SCENES {
        let text = std::fs::read_to_string(at.join(format!("{}.json", s.name))).expect("the frozen scene");
        let (reel, want) = reel::read(&text);
        let (lines, asks) = (reel.lines.len(), reel.asks.len());
        let page = Page { air: Air::new(Rc::new(Always), 0).one_at_a_time(), reel, lines: Cell::new(0), asks: Cell::new(0), at: RefCell::default() };
        let ran = run(s, &page, false);
        let got = json::parse(ran.text.as_bytes()).expect("reads");
        assert_eq!((page.lines.get(), page.asks.get()), (lines, asks), "{}: every line and every request the desktop made, and no other", s.name);
        for k in ["said", "books"] {
            assert_eq!(got.member(k).map(json::wire), want.member(k).map(json::wire), "victim: one who opens the same order in the page and at the desk and reads two different things: {} {k}", s.name);
        }
    }
}
