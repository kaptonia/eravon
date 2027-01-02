#![allow(dead_code)]

use eravon_casepost::member::{Reading, SeatRead, SEATED};
use eravon_casepost::table::{set_stations, Stations};
use eravon_literals::json::{read, write, In, Out};
use eravon_web_post::desk::Case;
use eravon_web_core::pay::Wanted;
use eravon_web_core::web::{Give, Save};
use eravon_web_core::{Ask, Done, Host, Reply, Turn, Web, What};
use std::collections::{BTreeMap, VecDeque};

pub const PIN: &str = "7k2m9q4x";
pub const OTHER_PIN: &str = "Qp3n8r5t";
pub const PHRASE: &str = "test test test test test test test test test test test junk";
pub const STRANGER: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
pub const NOW: u64 = 1_798_709_400;
pub const ORDERS: &[u8] = include_bytes!("../../../../crates/eravon-order-form/tests/fixtures/orders.json");
const ENTRY: &str = r#"{"state":"none","pointer":null,"count":1,"countBad":false,"max":null,"ship":null,"back":null,"backRefused":false}"#;
pub const SITE: &str = r#"{"v":"eravon.web.site/1","chains":{"1":{"name":"Ethereum","rpc":["https://a.example"]},"8453":{"name":"Base","rpc":["https://b.example"]}},"trading":true,"theme":"default"}"#;

pub struct Page {
    pub web: Web,
    pub kept: BTreeMap<String, Vec<u8>>,
    pub given: Vec<(String, Vec<u8>)>,
    pub stores: bool,
    pub store_most: Option<usize>,
    pub takes: bool,
    pub now_ms: u64,
    pub here: String,
    pub args: String,
    pub seen: Vec<String>,
    pub asked: Vec<Ask>,
    pub dropped: Vec<u64>,
    pub site: String,
    pub net: Option<Net>,
    pub quick: bool,
    pub purse_says: Option<String>,
    pub lines_stand: bool,
    pub silent: Option<&'static str>,
    wake: Option<u64>,
    todo: VecDeque<Act>,
}

pub type Net = Box<dyn FnMut(&str, &[u8]) -> (u32, u32, Vec<u8>)>;

enum Act {
    Save(Save),
    Give(Give),
    Ask(Ask),
}

pub fn quoted(s: &str) -> String {
    String::from_utf8(write(&Out::S(s.to_string()))).expect("text")
}

fn screen_of(state: &str) -> &str {
    state.split('.').next().unwrap_or(state)
}

impl Page {
    pub fn cold(kept: BTreeMap<String, Vec<u8>>, host: Host) -> Page {
        let on = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        set_stations(Some(Stations { directory: on(&["wss://relay-a.example", "wss://relay-b.example"]), inbox: on(&["wss://relay-a.example"]), files: on(&["https://files.example"]) }));
        Page { web: Web::new(kept.clone(), "0.0.0", host), kept, given: Vec::new(), stores: true, store_most: None, takes: true, now_ms: NOW * 1000, here: String::new(), args: "{}".into(), seen: Vec::new(), asked: Vec::new(), dropped: Vec::new(), site: SITE.into(), net: None, quick: false, purse_says: None, lines_stand: false, silent: None, wake: None, todo: VecDeque::new() }
    }

    pub fn on(kept: BTreeMap<String, Vec<u8>>, host: Host) -> Page {
        let mut p = Page::cold(kept, host);
        p.start(ENTRY);
        p
    }

    pub fn fresh() -> Page {
        Page::on(BTreeMap::new(), Host::real())
    }

    pub fn start(&mut self, entry: &str) {
        let r = self.raw("Start", &format!(r#"{{"args":{{"origin":"https://eravon.shop.example","site":{},"entry":{entry},"lang":"zh","quick":{},"store":{{"persisted":true,"iosTab":false}}}}}}"#, self.site, self.quick));
        assert!(r.ok, "{r:?}");
    }

    pub fn reload(&mut self) {
        self.web = Web::new(self.kept.clone(), "0.0.0", Host::real());
        self.start(ENTRY);
    }

    pub fn raw(&mut self, name: &str, asked: &str) -> Reply {
        let s = self.web.step(name, asked.as_bytes(), self.now_ms);
        self.look();
        if s.more { self.settle() } else { s.reply }
    }

    fn look(&mut self) {
        for screen in ["new-words", "passcode-set", "backup-file", "unlock", "wipe", "restore-file", "set-passcode", "set-wipe"] {
            if let Some(s) = self.page(screen).and_then(|p| p.get("state").and_then(In::as_str).map(str::to_string)) {
                if self.seen.last() != Some(&s) {
                    self.seen.push(s);
                }
            }
        }
    }

    pub fn settle(&mut self) -> Reply {
        let mut turn = self.web.tick(self.now_ms);
        for _ in 0..2_000 {
            let done = std::mem::take(&mut turn.done);
            let wake = turn.wake_ms;
            self.takes_in(turn);
            if let Done::Said(r) = done {
                self.rests();
                return r;
            }
            turn = match self.does() {
                Some(t) => t,
                None => {
                    self.now_ms = self.now_ms.max(wake.expect("it waits for nothing"));
                    self.web.tick(self.now_ms)
                }
            };
        }
        panic!("it never settles on {}", self.here);
    }

    pub fn rests(&mut self) {
        let turn = self.web.tick(self.now_ms);
        self.takes_in(turn);
        while let Some(t) = self.does() {
            self.takes_in(t);
        }
    }

    pub fn until(&mut self, what: &str, done: impl Fn(&Page) -> bool) {
        for _ in 0..20_000 {
            if done(self) {
                return;
            }
            let t = match self.does() {
                Some(t) => t,
                None => {
                    let t = self.web.tick(self.now_ms);
                    if t.ask.is_empty() && t.save.is_none() && matches!(t.done, Done::Yes | Done::No) {
                        self.now_ms = self.now_ms.max(t.wake_ms.unwrap_or_else(|| panic!("{what}: it waits for nothing on {}", self.state())));
                    }
                    t
                }
            };
            self.goes_in(t);
        }
        panic!("{what}: never, on {}", self.state());
    }

    fn goes_in(&mut self, mut t: Turn) {
        if let Done::Said(r) = std::mem::take(&mut t.done) {
            self.follow(r);
        }
        self.takes_in(t);
    }

    pub fn passes(&mut self, ms: u64) {
        let end = self.now_ms + ms;
        while self.now_ms < end {
            while let Some(t) = self.does() {
                self.goes_in(t);
            }
            let t = self.web.tick(self.now_ms);
            let wake = t.wake_ms;
            self.goes_in(t);
            if self.todo.is_empty() {
                self.now_ms = wake.map_or(end, |w| w.clamp(self.now_ms + 1, end));
            }
        }
    }

    fn done_for_now(&mut self) {
        let wake = self.wake;
        let more = self.web.tick(self.now_ms);
        assert!(more.ask.is_empty() && more.save.is_none(), "victim: one whose page has something to do and sleeps until something else wakes it: {more:?}");
        self.goes_in(more);
        self.wake = wake;
    }

    pub fn lives(&mut self, ms: u64) {
        let end = self.now_ms + ms;
        loop {
            self.done_for_now();
            let t = match self.does() {
                Some(t) => t,
                None => match self.wake.filter(|w| *w <= end) {
                    Some(w) => {
                        self.now_ms = w.max(self.now_ms + 1);
                        self.web.tick(self.now_ms)
                    }
                    None => break,
                },
            };
            self.goes_in(t);
        }
        self.now_ms = end;
    }

    fn takes_in(&mut self, turn: Turn) {
        self.wake = turn.wake_ms;
        self.todo.extend(turn.save.map(Act::Save));
        self.todo.extend(turn.give.map(Act::Give));
        self.todo.extend(turn.ask.into_iter().map(Act::Ask));
        self.dropped.extend(turn.drop);
    }

    fn does(&mut self) -> Option<Turn> {
        Some(match self.todo.pop_front()? {
            Act::Save(s) => {
                if let Some(n) = self.store_most.as_mut() {
                    self.stores = *n > 0;
                    *n = n.saturating_sub(1);
                }
                if self.stores {
                    for (k, b) in s.changes {
                        match b {
                            Some(b) => self.kept.insert(k, b),
                            None => self.kept.remove(&k),
                        };
                    }
                }
                self.web.saved(s.id, self.stores, self.now_ms)
            }
            Act::Give(g) => {
                if self.takes {
                    self.given.push((g.name, g.bytes));
                }
                self.web.given(g.id, self.takes, self.now_ms)
            }
            Act::Ask(a) => {
                let ticket = a.ticket;
                if let (Some(no), What::Post { url, .. }) = (self.silent, &a.what)
                    && url.starts_with(no)
                {
                    self.asked.push(a);
                    return self.does();
                }
                if let (Some(net), What::Post { url, body, .. }) = (self.net.as_mut(), &a.what) {
                    let (came, status, said) = net(url, body);
                    return Some(self.web.answer(ticket, came, status, said, self.now_ms));
                }
                if let (Some(said), What::Purse { .. }) = (self.purse_says.clone(), &a.what) {
                    self.asked.push(a);
                    return Some(self.web.answer(ticket, 0, 200, said.into_bytes(), self.now_ms));
                }
                if self.lines_stand && matches!(a.what, What::Open { .. }) {
                    self.asked.push(a);
                    return Some(self.web.answer(ticket, 0, 0, Vec::new(), self.now_ms));
                }
                if let (true, What::Say { line, text }) = (self.lines_stand, &a.what) {
                    let (line, q) = (*line, read(text.as_bytes()).expect("a frame"));
                    let word = |i: usize| q.as_arr().and_then(|q| q.get(i)).cloned();
                    let back = match word(0).as_ref().and_then(In::as_str) {
                        Some("REQ") => word(1).and_then(|s| s.as_str().map(|s| format!(r#"["EOSE",{}]"#, quoted(s)))),
                        Some("EVENT") => word(1).and_then(|e| e.get("id").and_then(In::as_str).map(|id| format!(r#"["OK",{},true,""]"#, quoted(id)))),
                        _ => None,
                    };
                    self.asked.push(a);
                    return Some(match back {
                        Some(b) => self.web.heard(line, 0, b.into_bytes(), self.now_ms),
                        None => self.web.tick(self.now_ms),
                    });
                }
                let said = matches!(a.what, What::Say { .. });
                self.asked.push(a);
                if said { self.web.tick(self.now_ms) } else { self.web.answer(ticket, 2, 0, Vec::new(), self.now_ms) }
            }
        })
    }

    fn follow(&mut self, r: Reply) -> Reply {
        if let Some(to) = &r.goto {
            self.here = screen_of(to).to_string();
            let out = r.out(self.web.lang()).into_iter().find(|(k, _)| *k == "args").map(|(_, v)| v).expect("args");
            self.args = String::from_utf8(write(&out)).expect("text");
        }
        r
    }

    pub fn step(&mut self, name: &str, args: &str) -> Reply {
        let asked = format!(r#"{{"args":{args},"at":{{"screen":{},"state":"","args":{}}}}}"#, quoted(&self.here), self.args);
        let r = self.raw(name, &asked);
        self.follow(r)
    }

    pub fn open_with(&mut self, target: &str, args: &str) -> String {
        let screen = screen_of(target);
        let state = if target == screen { "null".to_string() } else { quoted(target) };
        let r = self.raw("Open", &format!(r#"{{"args":{{"screen":"{screen}","state":{state},"args":{args},"by":"go","replace":false}}}}"#));
        assert!(r.ok, "{target}: {r:?}");
        (self.here, self.args) = (screen.to_string(), args.to_string());
        self.follow(r);
        self.state()
    }

    pub fn open(&mut self, target: &str) -> String {
        self.open_with(target, "{}")
    }

    pub fn pick(&mut self, name: &str, bytes: &[u8]) -> String {
        format!(r#""file":{}"#, self.web.file(name, bytes.to_vec()))
    }

    pub fn page(&self, name: &str) -> Option<In> {
        self.web.page(name).map(|v| read(&write(&v)).expect("a page reads"))
    }

    pub fn state(&self) -> String {
        self.text(&self.here, "state")
    }

    pub fn at(&self, page: &str, path: &str) -> In {
        let mut v = self.page(page).unwrap_or(In::Null);
        for k in path.split('/') {
            v = v.get(k).cloned().unwrap_or(In::Null);
        }
        v
    }

    pub fn text(&self, page: &str, path: &str) -> String {
        self.at(page, path).as_str().unwrap_or_default().to_string()
    }

    pub fn to_check(&mut self) -> Vec<String> {
        assert_eq!(self.open("start"), "start");
        assert_eq!(self.step("NewIdentity", "{}").goto.as_deref(), Some("new-words"));
        assert!(self.step("ShownWords", "{}").ok);
        let words: Vec<String> = self.at("new-words", "shownWords").as_arr().expect("words").iter().map(|w| w.as_str().expect("a word").to_string()).collect();
        assert_eq!(self.open_with("new-check", &self.args.clone()), "new-check");
        words
    }

    pub fn answers(&self, words: &[String]) -> String {
        let picks = self.at("new-check", "fresh/picks");
        let said: Vec<String> = picks.as_arr().expect("picks").iter().map(|p| if let In::Int(i) = p { format!("[{i},{}]", quoted(&words[*i as usize])) } else { panic!("a pick") }).collect();
        format!(r#"{{"answers":[{}]}}"#, said.join(","))
    }

    pub fn made(&mut self) -> Vec<String> {
        let words = self.to_check();
        let answers = self.answers(&words);
        assert_eq!(self.step("ConfirmIdentity", &answers).goto.as_deref(), Some("passcode-set"));
        let r = self.pin("SetPin", PIN, PIN);
        assert_eq!(r.goto.as_deref(), Some("backup-file"), "{r:?}");
        words
    }

    pub fn pin(&mut self, step: &str, pin: &str, again: &str) -> Reply {
        self.step(step, &format!(r#"{{"pin":{},"again":{}}}"#, quoted(pin), quoted(again)))
    }

    pub fn from_words(&mut self, phrase: &str, flow: &str) -> Reply {
        self.open_with("restore-words", &format!(r#"{{"flow":"{flow}"}}"#));
        let words: Vec<String> = phrase.split(' ').map(quoted).collect();
        self.step("RecoverWords", &format!(r#"{{"words":[{}]}}"#, words.join(",")))
    }

    pub fn known() -> Page {
        let mut p = Page::fresh();
        assert_eq!(p.from_words(PHRASE, "words").goto.as_deref(), Some("passcode-set"));
        let r = p.pin("RecoverWords", PIN, PIN);
        assert!(r.goto.as_deref().is_some_and(|g| g.starts_with("restore-scan")), "{r:?}");
        p.open("backup-file");
        p
    }

    pub fn unlock(&mut self, pin: &str) -> Reply {
        self.open("unlock");
        self.step("Unlock", &format!(r#"{{"pin":{}}}"#, quoted(pin)))
    }

    pub fn export(&mut self) -> (String, Vec<u8>) {
        self.open("backup-file");
        assert_eq!(self.step("ExportBackup", "{}").goto.as_deref(), Some("backup-file.made"));
        self.given.pop().expect("a file")
    }

    pub fn place(&mut self, name: &str) -> Reply {
        self.web.place(wanted(name));
        self.settle()
    }

    pub fn password(&mut self, name: &str, file: &[u8], password: &str) -> Reply {
        let f = self.pick(name, file);
        assert_eq!(self.step("PickBackup", &format!(r#"{{"name":{},"size":{},{f}}}"#, quoted(name), file.len())).goto.as_deref(), Some("restore-file.picked"));
        self.step("PeekBackup", &format!(r#"{{"password":{}}}"#, quoted(password)))
    }
}

pub fn case(name: &str) -> In {
    let all = read(ORDERS).expect("the frozen answers");
    all.get("orders").and_then(In::as_arr).expect("orders").iter().find(|c| c.get("name").and_then(In::as_str) == Some(name)).cloned().unwrap_or_else(|| panic!("no case {name}"))
}

pub fn wanted(name: &str) -> Wanted {
    let c = case(name);
    let a = c.get("ask").expect("asks");
    let s = |k: &str| a.get(k).and_then(In::as_str).expect("a text").to_string();
    let n = |k: &str| match a.get(k) {
        Some(In::Int(n)) => Some(*n as u64),
        _ => None,
    };
    Wanted {
        link: s("link").into_bytes(),
        listing: s("listing").into_bytes(),
        candidate: n("candidate").expect("a candidate"),
        seq: n("seq"),
        payout: s("payout"),
        open_by: n("openBy").expect("a time"),
        prev: s("prev"),
        trade: eravon_standard_abi::trade::Trade::New,
        attachments: a.get("attachments").and_then(In::as_arr).expect("texts").iter().map(|t| t.as_str().expect("a text").to_string()).collect(),
    }
}

pub fn answer(name: &str, k: &str) -> String {
    case(name).get("answer").and_then(|a| a.get(k)).and_then(In::as_str).unwrap_or_default().to_string()
}

pub fn on_chain(p: &Page, accepted: u64) {
    let h = p.web.house().expect("open");
    let b = h.bought().first().cloned().expect("an order");
    let r = Reading { case: b.at.case.clone(), roles: "buyer,seller".into(), parties: vec![h.me.clone(), b.seller.clone()], seats: vec![SeatRead { judge: format!("0x{}", "7".repeat(40)), state: SEATED, accepted }], current: vec![] };
    let judge = r.seats[0].judge.clone();
    let at = h.begins(p.now_ms);
    h.case_read(&b.at.case, Case { title: b.at.title.clone(), members: r.members().expect("members"), phase: 1, judge, block: 1, opened: Some(NOW) }, at);
    h.key_read(&h.me, b.at.case.chain, &h.me, 1, at);
}
