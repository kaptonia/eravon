use crate::book::{self, Find, Me, Round, Unwrapped};
use crate::event::Event;
use crate::hexs;
use crate::hidden::{self, Hide, Mark, Pairs};
use crate::host::{said, Host, Known, Said, Set, Shelf, Store, Want};
use crate::json::{self as cj, Value};
use crate::letter::{self, Case, Draft, Letter, Line, Type};
use crate::member::{self, Members};
use crate::outbox::Outbox;
use crate::wire::Wire;
#[cfg(feature = "net")]
use crate::{host::{Fan, InTurn}, net::Desk, wire::now};
use std::sync::Mutex;

pub const E_NOT_SET_UP: &str = "E_MSG_NOT_SET_UP";
pub const E_OFF: &str = "E_MSG_OFF";
pub const E_NOT_CURRENT: &str = "E_MSG_NOT_CURRENT";
pub const E_CLOSED: &str = "E_MSG_CLOSED";
pub const E_EMPTY: &str = "E_MSG_EMPTY";
pub const E_UNSENT: &str = "E_MSG_UNSENT";
pub const E_NO_FILES: &str = "E_MSG_NO_FILES";
pub const E_NO_MESSAGE: &str = "E_MSG_NO_MESSAGE";
pub const E_NOT_FILE: &str = "E_MSG_NOT_FILE";
pub const E_NOT_MINE: &str = "E_MSG_NOT_MINE";
pub const E_STATION_HAVE: &str = "E_MSG_STATION_HAVE";
pub const E_STATION_NOT_IN: &str = "E_MSG_STATION_NOT_IN";
pub const E_STATION_LAST: &str = "E_MSG_STATION_LAST";
pub const E_CHAIN_UNREAD: &str = crate::host::UNREAD;
pub const E_STORE: &str = "E_MSG_STORE";
pub const E_ARGS: &str = "E_ARGS";

pub const SENDING: &str = "sending";
pub const DELIVERED: &str = "delivered";
pub const RECEIVED: &str = "received";
pub const FAILED: &str = "failed";
pub const NONE: &str = "none";
pub const OFF: &str = "off";
pub const CLOSED: &str = "closed";
pub const CONFLICT: &str = "conflict";
pub const STOPPED: &str = "stopped";
pub const NOT_CURRENT: &str = "notCurrent";
pub const NOT_MEMBER: &str = "notMember";
pub const WAITING: &str = "waiting";

pub const WHY_JUDGE_CHANGED: &str = "judgeChanged";

pub const SEG: usize = 64;
pub const SELF_ID: &str = "post-self";
pub const SEEN_MAX: usize = 4096;
pub const CARD_FRESH_MS: u64 = 10 * 60 * 1000;

static WRITE: Mutex<()> = Mutex::new(());

pub fn guard() -> std::sync::MutexGuard<'static, ()> {
    WRITE.lock().unwrap_or_else(|p| p.into_inner())
}

fn no(name: &str, detail: impl std::fmt::Display) -> Said {
    (name.to_string(), detail.to_string())
}

pub fn case_record(c: &Case) -> String {
    let h = crate::file::sha256(format!("{}|{}|{}", c.chain, c.venue, c.case_id).as_bytes());
    format!("post-{}", hexs::lower(&h[..16]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseRef {
    pub case: Case,
    pub title: String,
    pub seat: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub address: String,
    pub seat: String,
    pub state: String,
    pub why: Option<String>,
    pub stands_for: String,
}

impl Delivery {
    pub fn done(&self) -> bool {
        matches!(self.state.as_str(), DELIVERED | RECEIVED)
    }

    pub fn same_seat(&self, other: &Delivery) -> bool {
        match (self.stands_for.is_empty(), other.stands_for.is_empty()) {
            (false, false) => self.stands_for.eq_ignore_ascii_case(&other.stands_for),
            _ => self.address.eq_ignore_ascii_case(&other.address),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub seq: u64,
    pub got_at: u64,
    pub line: Line,
    pub letter: Event,
    pub keys: Vec<[u8; 32]>,
    pub from: String,
    pub mine: bool,
    pub stamp: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub owner: String,
    pub id: String,
    pub case: Option<Case>,
    pub seat: String,
    pub title: String,
    pub mute: bool,
    pub closed: bool,
    pub read: Vec<(String, u64)>,
    pub next: u64,
    pub entries: Vec<Stored>,
    pub out: Vec<(String, Vec<Delivery>)>,
    pub files: Vec<(String, String, Option<String>)>,
    pub members: Vec<(String, bool, u64)>,
    pub queued: Vec<String>,
    pub own: Vec<String>,
    pub segs: usize,
    pub sealed: Vec<(String, Vec<u8>)>,
}

fn stored_value(s: &Stored) -> Value {
    Value::Obj(vec![
        ("seq".into(), Value::n(s.seq)),
        ("got".into(), Value::n(s.got_at)),
        ("line".into(), Value::Str(s.line.word())),
        ("letter".into(), s.letter.value()),
        ("keys".into(), Value::Arr(s.keys.iter().map(|k| Value::Str(hexs::lower(k))).collect())),
        ("from".into(), Value::s(&s.from)),
        ("mine".into(), Value::Bool(s.mine)),
        ("ms".into(), Value::n(s.stamp)),
    ])
}

fn stored_of(v: &Value) -> Option<Stored> {
    Some(Stored {
        seq: v.member("seq")?.u64()?,
        got_at: v.member("got")?.u64()?,
        line: Line::of(v.member("line")?.str()?)?,
        letter: Event::of(v.member("letter")?)?,
        keys: v.member("keys")?.arr()?.iter().map(|k| hexs::fixed::<32>(k.str()?)).collect::<Option<Vec<_>>>()?,
        from: v.member("from")?.str()?.to_string(),
        mine: v.member("mine")?.bool()?,
        stamp: v.member("ms").and_then(Value::u64).unwrap_or(0),
    })
}

fn delivery_value(d: &Delivery) -> Value {
    Value::Obj(vec![
        ("address".into(), Value::s(&d.address)),
        ("seat".into(), Value::s(&d.seat)),
        ("state".into(), Value::s(&d.state)),
        ("why".into(), d.why.clone().map_or(Value::Null, Value::Str)),
        ("for".into(), Value::s(&d.stands_for)),
    ])
}

fn delivery_of(d: &Value) -> Option<Delivery> {
    Some(Delivery {
        address: d.member("address")?.str()?.into(),
        seat: d.member("seat")?.str()?.into(),
        state: d.member("state")?.str()?.into(),
        why: d.member("why").and_then(Value::str).map(str::to_string),
        stands_for: d.member("for").and_then(Value::str).unwrap_or_default().to_string(),
    })
}

fn deliveries_value(out: &[(String, Vec<Delivery>)]) -> Value {
    Value::Arr(out.iter().map(|(id, ds)| Value::Obj(vec![("id".into(), Value::s(id)), ("to".into(), Value::Arr(ds.iter().map(delivery_value).collect()))])).collect())
}

fn deliveries_of(v: &Value) -> Option<Vec<(String, Vec<Delivery>)>> {
    v.arr()?.iter().map(|x| Some((x.member("id")?.str()?.to_string(), x.member("to")?.arr()?.iter().map(delivery_of).collect::<Option<Vec<_>>>()?))).collect()
}

fn field<'a>(fields: &'a [(String, String)], k: &str) -> Option<&'a str> {
    fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

fn sealed_part(id: &str) -> String {
    format!("ct-{}", id.get(..32).unwrap_or(id))
}

pub fn load(st: &dyn Store, owner: &str, id: &str) -> Result<Option<Book>, Said> {
    let Some(fields) = st.fields(owner, Shelf::Post, id)? else { return Ok(None) };
    let f = |k: &str| field(&fields, k).unwrap_or_default().to_string();
    let n = |k: &str| field(&fields, k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let case = Case::new(n("chain"), &f("venue"), &f("case"));
    let segs = n("segs") as usize;
    let mut entries = Vec::new();
    for i in 0..segs {
        let bytes = st.part(owner, Shelf::Post, id, &format!("seg-{i}"))?.ok_or_else(|| no(E_STORE, format!("segment {i} of {id} is missing")))?;
        let v = cj::parse(&bytes).ok_or_else(|| no(E_STORE, format!("segment {i} of {id} does not read")))?;
        for x in v.arr().unwrap_or_default() {
            entries.push(stored_of(x).ok_or_else(|| no(E_STORE, format!("an entry of {id} does not read")))?);
        }
    }
    let part = |name: &str| st.part(owner, Shelf::Post, id, name).ok().flatten().and_then(|b| cj::parse(&b));
    let out = part("out").and_then(|v| deliveries_of(&v)).unwrap_or_default();
    let files = part("files").and_then(|v| v.arr().map(|a| a.iter().filter_map(|x| Some((x.member("id")?.str()?.to_string(), x.member("state")?.str()?.to_string(), x.member("path").and_then(Value::str).map(str::to_string)))).collect())).unwrap_or_default();
    let members = part("members").and_then(|v| v.arr().map(|a| a.iter().filter_map(|x| Some((x.member("address")?.str()?.to_string(), x.member("closed")?.bool()?, x.member("at")?.u64()?))).collect())).unwrap_or_default();
    let queued = part("queued").and_then(|v| v.str_list()).unwrap_or_default();
    let read = fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("read:")?.to_string(), v.parse().ok()?))).collect();
    Ok(Some(Book { owner: owner.into(), id: id.into(), case, seat: f("seat"), title: f("title"), mute: f("mute") == "1", closed: f("closed") == "1", read, next: n("next"), entries, out, files, members, queued, own: f("own").split(' ').filter(|x| !x.is_empty()).map(str::to_string).collect(), segs, sealed: Vec::new() }))
}

pub fn fresh(owner: &str, c: &CaseRef) -> Book {
    Book { owner: owner.into(), id: case_record(&c.case), case: Some(c.case.clone()), seat: c.seat.clone(), title: c.title.clone(), next: 1, ..Book::default() }
}

impl Book {
    pub fn has(&self, id: &[u8; 32]) -> bool {
        self.entries.iter().any(|e| e.letter.id == *id)
    }

    pub fn entry(&self, id: &str) -> Option<&Stored> {
        self.entries.iter().find(|e| e.letter.id_hex() == id)
    }

    pub fn next_at(&self, now: u64) -> u64 {
        self.entries.iter().filter(|e| e.mine).map(|e| e.letter.created_at.saturating_add(1)).max().unwrap_or(0).max(now)
    }

    pub fn push(&mut self, line: Line, letter: Event, keys: Vec<[u8; 32]>, from: &str, mine: bool, now: u64, stamp: u64) -> u64 {
        let seq = self.next.max(1);
        self.next = seq + 1;
        self.entries.push(Stored { seq, got_at: now, line, letter, keys, from: from.to_ascii_lowercase(), mine, stamp });
        seq
    }

    pub fn read_of(&self, line: &Line) -> u64 {
        self.read.iter().find(|(l, _)| *l == line.word()).map_or(0, |(_, n)| *n)
    }

    pub fn set_read(&mut self, line: &Line, through: u64) {
        let w = line.word();
        match self.read.iter_mut().find(|(l, _)| *l == w) {
            Some(x) => x.1 = x.1.max(through),
            None => self.read.push((w, through)),
        }
    }

    fn in_order(&mut self) {
        let at = |e: &Stored| e.letter.created_at;
        if self.entries.windows(2).all(|w| at(&w[0]) <= at(&w[1])) {
            return;
        }
        let had: Vec<(String, u64)> = std::mem::take(&mut self.read);
        self.entries.sort_by_key(at);
        for (line, through) in had {
            let mut to = 0;
            for (i, e) in self.entries.iter().enumerate().filter(|(_, e)| e.line.word() == line) {
                if !e.mine && e.seq > through {
                    break;
                }
                to = i as u64 + 1;
            }
            self.read.push((line, to));
        }
        self.entries.iter_mut().zip(1..).for_each(|(e, n)| e.seq = n);
        self.next = self.entries.len() as u64 + 1;
        self.segs = 0;
    }

    pub fn deliveries(&self, id: &str) -> Vec<Delivery> {
        self.out.iter().find(|(i, _)| i == id).map(|(_, d)| d.clone()).unwrap_or_default()
    }

    fn halves(&self, id: &str) -> Option<(String, String)> {
        let s = Pairs::of(self, &|_| true).0.into_iter().find(|s| s.id == id || s.content.as_deref() == Some(id))?;
        s.content.filter(|c| self.entry(c).is_some_and(|e| e.mine)).map(|c| (c, s.id))
    }

    fn reached(&self, content: &str) -> bool {
        let rows = self.deliveries(content);
        rows.is_empty() || rows.iter().any(Delivery::done)
    }

    pub fn waits(&self, id: &str) -> bool {
        self.halves(id).is_some_and(|(content, stand)| stand == id && !self.reached(&content))
    }

    pub fn told(&self, id: &str) -> Vec<Delivery> {
        let Some((content, stand)) = self.halves(id) else { return self.deliveries(id) };
        let held = !self.reached(&content);
        let mut rows = if id == content { self.deliveries(&content) } else { Vec::new() };
        for mut d in self.deliveries(&stand) {
            if rows.iter().any(|r| r.same_seat(&d)) {
                continue;
            }
            if held && d.state == SENDING {
                d.state = WAITING.into();
            }
            rows.push(d);
        }
        rows
    }

    pub fn set_deliveries(&mut self, id: &str, d: Vec<Delivery>) {
        match self.out.iter_mut().find(|(i, _)| i == id) {
            Some(x) => x.1 = d,
            None => self.out.push((id.to_string(), d)),
        }
    }

    pub fn land(&mut self, id: &str, row: Delivery) {
        let mut ds = self.deliveries(id);
        match ds.iter_mut().find(|d| d.same_seat(&row)) {
            Some(d) if (d.state == RECEIVED && row.state == DELIVERED) || (d.done() && !row.done()) => {}
            Some(d) => *d = row,
            None => ds.push(row),
        }
        self.set_deliveries(id, ds);
    }

    pub fn sending(&self, id: &str) -> bool {
        self.queued.iter().any(|q| q == id) || self.deliveries(id).iter().any(|d| d.state == SENDING)
    }

    fn owes_own(&mut self, id: &str, owed: bool) -> bool {
        let had = self.own.iter().any(|x| x == id);
        match (had, owed) {
            (false, true) => self.own.push(id.to_string()),
            (true, false) => self.own.retain(|x| x != id),
            _ => return false,
        }
        true
    }

    pub fn file_state(&self, id: &str) -> (String, Option<String>) {
        self.files.iter().find(|(i, _, _)| i == id).map(|(_, s, p)| (s.clone(), p.clone())).unwrap_or_else(|| ("new".into(), None))
    }

    pub fn set_file(&mut self, id: &str, state: &str, path: Option<String>) {
        self.files.retain(|(i, _, _)| i != id);
        self.files.push((id.to_string(), state.to_string(), path));
    }

    pub fn member_closed(&self, address: &str) -> bool {
        self.members.iter().find(|(a, _, _)| a.eq_ignore_ascii_case(address)).is_some_and(|(_, c, _)| *c)
    }

    pub fn set_member(&mut self, address: &str, closed: bool, at: u64) {
        let a = address.to_ascii_lowercase();
        match self.members.iter_mut().find(|(x, _, _)| *x == a) {
            Some(m) if m.2 > at => {}
            Some(m) => {
                m.1 = closed;
                m.2 = at;
            }
            None => self.members.push((a, closed, at)),
        }
    }

    pub fn save(&mut self, st: &dyn Store) -> Result<(), Said> {
        let c = self.case.clone().ok_or_else(|| no(E_STORE, "a record without its case"))?;
        let segs = self.entries.len().div_ceil(SEG).max(1);
        let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
        let from = self.segs.saturating_sub(1);
        for i in from..segs {
            let chunk: Vec<Value> = self.entries.iter().skip(i * SEG).take(SEG).map(stored_value).collect();
            parts.push((format!("seg-{i}"), cj::wire(&Value::Arr(chunk)).into_bytes()));
        }
        parts.push(("out".into(), cj::wire(&deliveries_value(&self.out)).into_bytes()));
        parts.push(("files".into(), cj::wire(&Value::Arr(self.files.iter().map(|(i, s, p)| Value::Obj(vec![("id".into(), Value::s(i)), ("state".into(), Value::s(s)), ("path".into(), p.clone().map_or(Value::Null, Value::Str))])).collect())).into_bytes()));
        parts.push(("members".into(), cj::wire(&Value::Arr(self.members.iter().map(|(a, c, t)| Value::Obj(vec![("address".into(), Value::s(a)), ("closed".into(), Value::Bool(*c)), ("at".into(), Value::n(*t))])).collect())).into_bytes()));
        parts.push(("queued".into(), cj::wire(&Value::Arr(self.queued.iter().map(|q| Value::s(q)).collect())).into_bytes()));
        parts.extend(std::mem::take(&mut self.sealed).into_iter().map(|(id, b)| (sealed_part(&id), b)));
        let mut fields = vec![
            ("chain".to_string(), c.chain.to_string()),
            ("venue".to_string(), c.venue.clone()),
            ("case".to_string(), c.case_id.clone()),
            ("seat".to_string(), self.seat.clone()),
            ("title".to_string(), self.title.clone()),
            ("mute".to_string(), if self.mute { "1" } else { "0" }.to_string()),
            ("closed".to_string(), if self.closed { "1" } else { "0" }.to_string()),
            ("next".to_string(), self.next.to_string()),
            ("segs".to_string(), segs.to_string()),
        ];
        if !self.own.is_empty() {
            fields.push(("own".to_string(), self.own.join(" ")));
        }
        fields.extend(self.read.iter().map(|(l, n)| (format!("read:{l}"), n.to_string())));
        st.put(&self.owner, Shelf::Post, &self.id, &fields, &parts)?;
        self.segs = segs;
        Ok(())
    }
}

pub fn is_book(name: &str) -> bool {
    name.starts_with("post-") && name != SELF_ID
}

pub fn books(st: &dyn Store, owner: &str) -> Result<Vec<Book>, Said> {
    let mut out = Vec::new();
    for id in st.names(owner, Shelf::Post)?.into_iter().filter(|n| is_book(n)) {
        if let Some(b) = load(st, owner, &id)? {
            out.push(b);
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub address: String,
    pub key: [u8; 32],
    pub inbox: Vec<String>,
    pub files: Vec<String>,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waited {
    pub wrap: Event,
    pub arrived: u64,
    pub back: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mine {
    pub since: u64,
    pub marks: Vec<(String, u64)>,
    pub from: Vec<(String, u64)>,
    pub published: Vec<(String, u64)>,
    pub lists: Option<(Vec<String>, Vec<String>)>,
    pub seen: Vec<String>,
    pub wait: Vec<Waited>,
    pub refused: Vec<String>,
    pub cards: Vec<Card>,
}

fn card_value(c: &Card) -> Value {
    let list = |v: &[String]| Value::Arr(v.iter().map(|u| Value::s(u)).collect());
    Value::Obj(vec![("address".into(), Value::s(&c.address)), ("key".into(), Value::Str(hexs::lower(&c.key))), ("inbox".into(), list(&c.inbox)), ("files".into(), list(&c.files)), ("at".into(), Value::n(c.at))])
}

fn card_of(v: &Value) -> Option<Card> {
    Some(Card {
        address: v.member("address")?.str()?.to_string(),
        key: hexs::fixed::<32>(v.member("key")?.str()?)?,
        inbox: v.member("inbox")?.str_list()?,
        files: v.member("files")?.str_list()?,
        at: v.member("at")?.u64()?,
    })
}

fn waited_of(v: &Value) -> Option<Waited> {
    let e = v.member("ev").unwrap_or(v);
    Some(Waited { wrap: Event::of(e)?, arrived: v.member("ms").and_then(Value::u64).unwrap_or(0), back: v.member("back").and_then(Value::bool).unwrap_or(false) })
}

fn waited_value(w: &Waited) -> Value {
    let mut m = vec![("ev".to_string(), w.wrap.value()), ("ms".to_string(), Value::n(w.arrived))];
    if w.back {
        m.push(("back".to_string(), Value::Bool(true)));
    }
    Value::Obj(m)
}

fn just_in(wraps: impl IntoIterator<Item = Event>, arrived: u64, back: bool) -> Vec<Waited> {
    wraps.into_iter().map(|wrap| Waited { wrap, arrived, back }).collect()
}

pub fn mine_of(st: &dyn Store, owner: &str) -> Mine {
    let Ok(Some(fields)) = st.fields(owner, Shelf::Post, SELF_ID) else { return Mine::default() };
    let part = |n: &str| st.part(owner, Shelf::Post, SELF_ID, n).ok().flatten().and_then(|b| cj::parse(&b));
    Mine {
        since: field(&fields, "since").and_then(|v| v.parse().ok()).unwrap_or(0),
        published: fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("pub:")?.to_string(), v.parse().ok()?))).collect(),
        marks: fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("mark:")?.to_string(), v.parse().ok()?))).collect(),
        from: fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("from:")?.to_string(), v.parse().ok()?))).collect(),
        lists: field(&fields, "lists").map(|v| {
            let (inbox, files) = v.split_once('|').unwrap_or((v, ""));
            let of = |x: &str| x.split(' ').filter(|u| !u.is_empty()).map(str::to_string).collect();
            (of(inbox), of(files))
        }),
        seen: part("seen").and_then(|v| v.str_list()).unwrap_or_default(),
        wait: part("wait").and_then(|v| v.arr().map(|a| a.iter().filter_map(waited_of).collect())).unwrap_or_default(),
        refused: part("refused").and_then(|v| v.str_list()).unwrap_or_default(),
        cards: part("cards").and_then(|v| v.arr().map(|a| a.iter().filter_map(card_of).collect())).unwrap_or_default(),
    }
}

fn told_key(owner: &str, url: &str) -> String {
    format!("{} {url}", owner.to_ascii_lowercase())
}

impl Mine {
    pub fn mark_of(&self, url: &str) -> u64 {
        self.marks.iter().find(|(u, _)| u == url).map_or(self.since, |(_, t)| *t)
    }

    pub fn asked_from(&self, url: &str) -> u64 {
        self.from.iter().find(|(u, _)| u == url).map_or(self.since, |(_, t)| *t)
    }

    fn asked_back(&mut self, urls: &[String], from: u64) {
        for u in urls {
            self.from.retain(|(x, _)| x != u);
            self.from.push((u.clone(), from));
        }
    }

    pub fn answered(&mut self, urls: &[String], now: u64) {
        for u in urls {
            match self.marks.iter_mut().find(|(x, _)| x == u) {
                Some(m) => m.1 = now,
                None => self.marks.push((u.clone(), now)),
            }
        }
    }

    pub fn since_at(&self, formers: &[String], url: &str) -> u64 {
        formers.iter().map(|f| self.mark_of(&told_key(f, url))).chain([self.mark_of(url)]).min().unwrap_or(self.since)
    }

    fn answered_for(&mut self, formers: &[String], urls: &[String], now: u64) {
        self.answered(urls, now);
        for f in formers {
            let keyed: Vec<String> = urls.iter().map(|u| told_key(f, u)).collect();
            self.answered(&keyed, now);
        }
    }

    pub fn told_at(&self, owner: &str, url: &str) -> Option<u64> {
        let k = told_key(owner, url);
        self.published.iter().find(|(r, _)| *r == k).map(|(_, t)| *t)
    }

    pub fn told(&mut self, owner: &str, url: &str, now: u64) {
        let k = told_key(owner, url);
        self.published.retain(|(r, _)| *r != k && r != url);
        self.published.push((k, now));
    }

    pub fn card(&self, address: &str, stamp: u64) -> Option<&Card> {
        self.cards.iter().find(|c| c.address.eq_ignore_ascii_case(address) && stamp.saturating_sub(c.at) <= CARD_FRESH_MS)
    }

    pub fn keep_card(&mut self, c: Card) {
        self.cards.retain(|x| !x.address.eq_ignore_ascii_case(&c.address));
        self.cards.push(c);
    }
}

pub fn save_mine(st: &dyn Store, owner: &str, m: &Mine) -> Result<(), Said> {
    let mut fields = vec![("since".to_string(), m.since.to_string())];
    fields.extend(m.published.iter().map(|(r, t)| (format!("pub:{r}"), t.to_string())));
    fields.extend(m.marks.iter().map(|(r, t)| (format!("mark:{r}"), t.to_string())));
    fields.extend(m.from.iter().map(|(r, t)| (format!("from:{r}"), t.to_string())));
    fields.extend(m.lists.iter().map(|(inbox, files)| ("lists".to_string(), format!("{}|{}", inbox.join(" "), files.join(" ")))));
    let seen: Vec<Value> = m.seen.iter().rev().take(SEEN_MAX).rev().map(|s| Value::s(s)).collect();
    let parts = vec![
        ("seen".to_string(), cj::wire(&Value::Arr(seen)).into_bytes()),
        ("wait".to_string(), cj::wire(&Value::Arr(m.wait.iter().map(waited_value).collect())).into_bytes()),
        ("refused".to_string(), cj::wire(&Value::Arr(m.refused.iter().map(|s| Value::s(s)).collect())).into_bytes()),
        ("cards".to_string(), cj::wire(&Value::Arr(m.cards.iter().map(card_value).collect())).into_bytes()),
    ];
    st.put(owner, Shelf::Post, SELF_ID, &fields, &parts)
}

fn change_mine(st: &dyn Store, owner: &str, f: impl FnOnce(&mut Mine)) -> Result<(), Said> {
    let _g = guard();
    let mut m = mine_of(st, owner);
    f(&mut m);
    save_mine(st, owner, &m)
}

pub struct Ring {
    pub now: Me,
    formers: Vec<Me>,
}

impl Ring {
    pub fn of(h: &dyn Host, owner: &str) -> Result<Ring, Said> {
        let now = Me::of(h, owner)?;
        let formers = h.formers(owner).iter().filter(|k| !k.eq_ignore_ascii_case(owner)).filter_map(|k| Me::of(h, k).ok().map(|m| Me { address: k.to_ascii_lowercase(), comm: m.comm, key: m.key })).collect();
        Ok(Ring { now, formers })
    }

    pub fn comms(&self) -> Vec<[u8; 32]> {
        std::iter::once(&self.now).chain(&self.formers).map(|m| m.comm).collect()
    }

    fn formers(&self) -> Vec<String> {
        self.formers.iter().map(|m| m.address.clone()).collect()
    }

    fn holds(&self, key: &str) -> bool {
        std::iter::once(&self.now).chain(&self.formers).any(|m| *key == hexs::lower(&m.key))
    }
}

pub fn since(h: &dyn Host, owner: &str, url: &str) -> u64 {
    let formers = Ring::of(h, owner).map(|r| r.formers()).unwrap_or_default();
    mine_of(h, owner).since_at(&formers, url)
}

pub fn directory() -> Vec<String> {
    crate::table::stations().directory
}

pub fn defaults() -> Set {
    let s = crate::table::stations();
    Set { on: true, inbox: s.inbox, files: s.files }
}


pub fn need_on(h: &dyn Host) -> Result<Set, Said> {
    match h.set() {
        None => Err(no(E_NOT_SET_UP, "case messages are not set up on this machine")),
        Some(p) if !p.on => Err(no(E_OFF, "receiving case messages is turned off")),
        Some(p) => Ok(p),
    }
}

pub enum Stand {
    Yes,
    HandedOver(String),
    NotYet,
    Unread(Said),
}


pub fn stands(h: &dyn Host, owner: &str, chain: u64, since: u64) -> Stand {
    match h.current(owner, chain, since) {
        Known::Is(f) if f.value.eq_ignore_ascii_case(owner) => Stand::Yes,
        Known::Is(f) => Stand::HandedOver(f.value),
        Known::NotYet => {
            h.ask(owner, &Want::Current(chain));
            Stand::NotYet
        }
        Known::No(s) => Stand::Unread(s),
    }
}

pub fn role_word(m: &Members, address: &str) -> String {
    match m.roles_of(address).first() {
        Some(member::Role::Party(0)) => "buyer".into(),
        Some(member::Role::Party(_)) => "seller".into(),
        Some(member::Role::Judge) => "judge".into(),
        None => String::new(),
    }
}

pub fn line_of(word: &str, m: &Members, me: &str) -> Result<Line, Said> {
    match word {
        "all" | "group" => Ok(Line::Group),
        "judge" => {
            let mine = m.parties.iter().find(|p| p.address.eq_ignore_ascii_case(me) || p.stands_for.eq_ignore_ascii_case(me)).map(|p| p.stands_for.clone());
            mine.map(Line::Party).ok_or_else(|| no(E_ARGS, "--line judge is a party's line; a judge picks the party's address"))
        }
        w => Line::of(&w.to_ascii_lowercase()).filter(|l| m.lines().contains(l)).ok_or_else(|| no(E_ARGS, format!("--line takes all, judge or a party's address: {w}"))),
    }
}

pub struct Out {
    pub id: String,
    pub seq: u64,
    pub to: Vec<Delivery>,
}

impl Out {
    pub fn handed_over(&self) -> bool {
        !self.to.is_empty() && self.to.iter().all(|d| d.state == NOT_CURRENT)
    }

    pub fn reached(&self) -> bool {
        self.to.iter().any(Delivery::done)
    }
}

pub enum Sent {
    Done(Out),
    Pending(Out),
}

impl Sent {
    pub fn out(self) -> Out {
        match self {
            Sent::Done(o) | Sent::Pending(o) => o,
        }
    }
}

fn targets_of(inbox: &[String]) -> Vec<String> {
    if inbox.is_empty() { directory() } else { book::targets(&directory(), inbox) }
}

fn closed_out(book: &Book, address: &str) -> bool {
    book.member_closed(address)
}


pub fn why_word(name: &str) -> String {
    match name {
        crate::refuse::FILES_MEDIA => "filesMedia",
        crate::refuse::TOO_LARGE => "tooLarge",
        crate::refuse::FILES_TOO_LARGE => "filesTooLarge",
        crate::refuse::FILES_REFUSED => "filesRefused",
        crate::refuse::FILES_DOWN => "filesDown",
        crate::refuse::AUTH_REFUSED => "authRefused",
        crate::refuse::RELAY_REFUSED => "relayRefused",
        _ => "relayDown",
    }
    .to_string()
}

fn row(m: &Members, x: &member::Member, state: &str) -> Delivery {
    Delivery { address: x.address.clone(), seat: role_word(m, &x.address), state: state.into(), why: None, stands_for: x.stands_for.clone() }
}

fn rows_among<'a>(m: &Members, who: impl IntoIterator<Item = &'a member::Member>, owner: &str, book: &Book) -> Vec<Delivery> {
    who.into_iter().filter(|x| !x.address.eq_ignore_ascii_case(owner)).map(|x| row(m, x, if closed_out(book, &x.address) { CLOSED } else { SENDING })).collect()
}

pub enum Landing {
    Row { id: String, row: Delivery, card: Option<Card> },
    Own { id: String, ok: bool },
}

struct Reach {
    letter: Event,
    keys: Vec<[u8; 32]>,
    comm: [u8; 32],
    now: u64,
    dir: Vec<String>,
}

impl Drop for Reach {
    fn drop(&mut self) {
        self.comm.iter_mut().for_each(|b| *b = 0);
    }
}

async fn reach_one<W: Wire>(w: &W, r: &Reach, id: &str, mut d: Delivery, stamp: u64) -> Landing {
    let mut s = Round::directory(w, &r.dir, r.now);
    let f = s.find(&d.address).await;
    s.close();
    let c = match f {
        Find::Open { key, inbox, files } => Card { address: d.address.clone(), key, inbox, files, at: stamp },
        Find::Off { key } => {
            d.state = OFF.into();
            d.why = None;
            let c = Card { address: d.address.clone(), key, inbox: Vec::new(), files: Vec::new(), at: stamp };
            return Landing::Row { id: id.to_string(), row: d, card: Some(c) };
        }
        Find::NotSetUp => {
            d.state = NONE.into();
            d.why = None;
            return Landing::Row { id: id.to_string(), row: d, card: None };
        }
        Find::Unreachable => {
            d.state = FAILED.into();
            d.why = Some(crate::outbox::WHY_DIRECTORY_DOWN.into());
            return Landing::Row { id: id.to_string(), row: d, card: None };
        }
        Find::Conflict => {
            d.state = CONFLICT.into();
            d.why = None;
            return Landing::Row { id: id.to_string(), row: d, card: None };
        }
    };
    let sent = book::deliver_over(w, &r.letter, &r.keys, &c.key, &targets_of(&c.inbox), &r.comm, r.now).await;
    let (state, why) = match &sent {
        Ok(s) if s.delivered() => (DELIVERED, None),
        Ok(s) => (FAILED, Some(why_word(s.why().map(|x| x.name).unwrap_or(crate::refuse::RELAY_DOWN)))),
        Err(x) => (FAILED, Some(why_word(x.name))),
    };
    d.state = state.into();
    d.why = why;
    Landing::Row { id: id.to_string(), row: d, card: Some(c) }
}

enum To {
    Row(Delivery),
    Own(Vec<String>),
}

pub struct Reaching {
    r: std::sync::Arc<Reach>,
    id: String,
    to: To,
    stamp: u64,
}

impl Reaching {
    pub async fn run<W: Wire>(self, w: &W) -> Landing {
        let Reaching { r, id, to, stamp } = self;
        match to {
            To::Row(d) => reach_one(w, &r, &id, d, stamp).await,
            To::Own(mine) => {
                let ok = match crate::event::xonly(&r.comm) {
                    Ok(k) => book::deliver_over(w, &r.letter, &r.keys, &k, &mine, &r.comm, r.now).await.is_ok_and(|s| s.delivered()),
                    Err(_) => false,
                };
                Landing::Own { id, ok }
            }
        }
    }
}

fn reaching(r: &std::sync::Arc<Reach>, id: &str, rows: Vec<Delivery>, own: Option<Vec<String>>, stamp: u64) -> Vec<Reaching> {
    rows.into_iter().map(To::Row).chain(own.map(To::Own)).map(|to| Reaching { r: r.clone(), id: id.to_string(), to, stamp }).collect()
}

fn land(h: &dyn Host, owner: &str, c: &CaseRef, l: Landing) {
    match l {
        Landing::Row { id, row, card } => {
            {
                let _g = guard();
                if let Ok(mut b) = load(h, owner, &case_record(&c.case)).map(|b| b.unwrap_or_else(|| fresh(owner, c))) {
                    b.land(&id, row);
                    let _ = b.save(h);
                }
            }
            if let Some(card) = card {
                let _ = change_mine(h, owner, |m| m.keep_card(card));
            }
        }
        Landing::Own { id, ok } => {
            let _g = guard();
            if let Ok(Some(mut b)) = load(h, owner, &case_record(&c.case))
                && b.owes_own(&id, !ok)
            {
                let _ = b.save(h);
            }
        }
    }
}

fn settle_rows(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, f: impl FnOnce(&mut Book)) -> Result<Book, Said> {
    let _g = guard();
    let mut b = load(h, owner, &case_record(&c.case))?.unwrap_or_else(|| fresh(owner, c));
    f(&mut b);
    b.save(h)?;
    let _ = id;
    Ok(b)
}

fn out_of(b: &Book, id: &str) -> Out {
    Out { id: id.to_string(), seq: b.entry(id).map_or(0, |e| e.seq), to: b.told(id) }
}

fn file_of(name: &str, plain: &[u8], servers: &[String]) -> Result<(letter::Blob, [u8; 32], Vec<u8>), Said> {
    let name = crate::file::name_for(name).map_err(said)?;
    let s = crate::file::seal(plain).map_err(said)?;
    let urls = book::planned_urls(&s.x, servers);
    if urls.is_empty() {
        return Err(no(E_NO_FILES, "no file server address can be reached"));
    }
    let blob = letter::Blob { name, x: s.x, ox: s.ox, bytes: s.ct.len() as u64, key_hash: crate::file::sha256(&s.key), nonce: s.nonce, urls };
    Ok((blob, s.key, s.ct))
}

pub struct Entry {
    pub kind: Type,
    pub line: String,
    pub text: String,
    pub file: Option<(String, Vec<u8>)>,
    pub replies: Option<(Event, Vec<[u8; 32]>, Option<String>)>,
    pub only: Option<String>,
    pub hide: Option<Hide>,
}

impl Entry {
    pub fn note(line: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Entry {
        Entry { kind: if file.is_some() { Type::File } else { Type::Note }, line: line.to_string(), text: text.to_string(), file, replies: None, only: None, hide: None }
    }

    pub fn hidden(self, hide: Option<Hide>) -> Entry {
        Entry { hide, ..self }
    }
}

fn facts_now(h: &dyn Host, owner: &str, case: &Case, since: u64) -> Result<Option<Members>, Said> {
    match h.facts(owner, case, since) {
        Known::Is(f) => Ok(Some(f.value)),
        Known::NotYet => {
            h.ask(owner, &Want::Case(case.clone()));
            Ok(None)
        }
        Known::No(s) => Err(s),
    }
}

pub fn may(h: &dyn Host, owner: &str, c: &CaseRef, e: &Entry) -> Result<(Set, Members, Line), Said> {
    let set = need_on(h)?;
    if e.kind == Type::Note && e.text.trim().is_empty() {
        return Err(no(E_EMPTY, "the message is empty"));
    }
    if e.text.len() > crate::TEXT_MAX {
        return Err(no(crate::refuse::TOO_LONG, format!("{} bytes; send a longer text as a file", e.text.len())));
    }
    if e.file.is_some() && set.files.is_empty() {
        return Err(no(E_NO_FILES, "no file server is set"));
    }
    if let Some(x) = e.hide.as_ref().filter(|x| !x.of.fits(e.kind)) {
        return Err(no(E_ARGS, format!("a {} is not hidden as {}", e.kind.word(), x.of.word())));
    }
    let m = facts_now(h, owner, &c.case, 0)?.ok_or_else(|| no(E_CHAIN_UNREAD, format!("the members of order {} are not read yet on this machine", c.case.venue)))?;
    let line = line_of(&e.line, &m, owner)?;
    match e.hide {
        Some(_) => m.hideable(&line, owner).map_err(said)?,
        None => m.sendable(&line, owner).map(|_| ()).map_err(said)?,
    }
    Ok((set, m, line))
}

pub fn open(b: &Book, kind: Type) -> Result<(), Said> {
    if b.closed && !matches!(kind, Type::Closed | Type::Opened) {
        return Err(no(E_CLOSED, "receiving is closed for this order"));
    }
    Ok(())
}

pub fn enter(h: &dyn Host, owner: &str, c: &CaseRef, e: Entry) -> Result<Out, Said> {
    let now = h.now();
    let stamp = h.stamp();
    let (set, m, line) = may(h, owner, c, &e)?;
    let me = Me::of(h, owner)?;
    let mut d = Draft::new(&c.case, &line, e.kind);
    d.content = e.text.clone();
    let mut keys = Vec::new();
    let mut sealed = None;
    if let Some((name, bytes)) = &e.file {
        let (blob, k, ct) = file_of(name, bytes, &set.files)?;
        d.blobs = vec![blob];
        keys.push(k);
        sealed = Some(ct);
    }
    if let Some((s, got, manifest)) = &e.replies {
        d.replies = Some(s.id);
        d.got = got.clone();
        d.manifest = manifest.clone();
    }
    let _g = guard();
    let mut b = load(h, owner, &case_record(&c.case))?.unwrap_or_else(|| fresh(owner, c));
    open(&b, e.kind)?;
    let cards = mine_of(h, owner);
    let mut rows = match e.hide {
        Some(_) => rows_among(&m, &m.parties, owner, &b),
        None => rows_among(&m, m.on(&line), owner, &b),
    };
    if let Some(o) = &e.only {
        rows.retain(|r| r.address.eq_ignore_ascii_case(o));
    }
    let to_keys = |rows: &[Delivery]| rows.iter().filter(|r| r.state == SENDING).filter_map(|r| cards.card(&r.address, stamp).map(|c| c.key)).chain(std::iter::once(me.key)).collect();
    d.to = to_keys(&rows);
    let letter = d.sign(&me.comm, b.next_at(now)).map_err(said)?;
    if crate::wrap::inner(&letter, &keys).len() > crate::TEXT_MAX {
        return Err(no(crate::refuse::TOO_LONG, "the message passes the bound of one message; send it as a file"));
    }
    let id = letter.id_hex();
    let stand = e.hide.as_ref().map(|x| hidden::write(&Mark { of: x.of, print: hidden::print_of(&letter) }, &x.before)).transpose().map_err(said)?;
    b.push(line.clone(), letter, keys, owner, true, now, stamp);
    b.set_deliveries(&id, rows);
    b.queued.push(id.clone());
    if let Some(ct) = sealed {
        b.sealed.push((id.clone(), ct));
    }
    if let Some(words) = stand {
        let rows = rows_among(&m, m.on(&line), owner, &b);
        let mut d = Draft::new(&c.case, &line, Type::Note);
        d.content = words;
        d.to = to_keys(&rows);
        let letter = d.sign(&me.comm, b.next_at(now)).map_err(said)?;
        let stand = letter.id_hex();
        b.push(line, letter, Vec::new(), owner, true, now, stamp);
        b.set_deliveries(&stand, rows);
        b.queued.push(stand);
    }
    let out = out_of(&b, &id);
    kept(h, &mut b)?;
    Ok(out)
}

fn kept(h: &dyn Host, b: &mut Book) -> Result<(), Said> {
    b.save(h)
}


fn mark_rows(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, state: &str, why: Option<&str>) -> Result<Book, Said> {
    settle_rows(h, owner, c, id, |b| {
        let mut ds = b.deliveries(id);
        for d in ds.iter_mut().filter(|d| !d.done()) {
            d.state = state.into();
            d.why = why.map(str::to_string);
        }
        if ds.is_empty() {
            ds.push(Delivery { address: String::new(), seat: String::new(), state: state.into(), why: why.map(str::to_string), stands_for: String::new() });
        }
        b.set_deliveries(id, ds);
        b.queued.retain(|q| q != id);
    })
}

async fn upload_first<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, id: &str, set: &Set, me: &Me) -> Result<Option<Book>, Said> {
    let record = case_record(&c.case);
    let Some(ct) = h.part(owner, Shelf::Post, &record, &sealed_part(id))?.filter(|ct| !ct.is_empty()) else { return Ok(None) };
    let _moving = crate::moving::under(id.to_string());
    if let Err(r) = book::put_sealed_over(w, &ct, &set.files, &me.comm, h.now()).await {
        return mark_rows(h, owner, c, id, FAILED, Some(&why_word(r.name))).map(Some);
    }
    let _g = guard();
    if let Some(mut b) = load(h, owner, &record)? {
        b.sealed.push((id.to_string(), Vec::new()));
        b.save(h)?;
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
async fn reach_rows<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, id: &str, e: &Stored, m: &Members, me: &Me, pick: &dyn Fn(&Delivery) -> bool, own: Option<Vec<String>>) -> Result<Book, Said> {
    let mut todo: Vec<Delivery> = Vec::new();
    settle_rows(h, owner, c, id, |b| {
        let (due, mut ds): (Vec<Delivery>, Vec<Delivery>) = b.deliveries(id).into_iter().partition(|r| pick(r));
        for r in due {
            match seat_member(m, &r) {
                Some(x) if closed_out(b, &x.address) => ds.push(Delivery { seat: r.seat.clone(), ..row(m, x, CLOSED) }),
                Some(x) => todo.push(Delivery { seat: r.seat.clone(), ..row(m, x, SENDING) }),
                None => ds.push(Delivery { state: STOPPED.into(), why: Some(WHY_JUDGE_CHANGED.into()), ..r }),
            }
        }
        ds.extend(todo.iter().cloned());
        b.set_deliveries(id, ds);
        if own.is_some() {
            b.owes_own(id, true);
        }
    })?;
    let stamp = h.stamp();
    let reach = std::sync::Arc::new(Reach { letter: e.letter.clone(), keys: e.keys.clone(), comm: me.comm, now: h.now(), dir: directory() });
    need_kept(w).await?;
    w.landings(reaching(&reach, id, todo, own, stamp), &mut |l| land(h, owner, c, l)).await;
    settle_rows(h, owner, c, id, |b| b.queued.retain(|q| q != id))
}

pub(crate) async fn need_kept<W: Wire>(w: &W) -> Result<(), Said> {
    if w.kept().await { Ok(()) } else { Err(no(E_STORE, "what is to go out was not stored here first")) }
}

#[cfg(feature = "net")]
pub fn deliver(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, fan: &dyn Fan) -> Result<Sent, Said> {
    now(deliver_over(&Desk(fan), h, owner, c, id))
}

pub async fn deliver_over<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, id: &str) -> Result<Sent, Said> {
    need_on(h)?;
    let b = book_of(h, owner, c)?;
    let Some((content, stand)) = b.halves(id) else { return one_out(w, h, owner, c, id).await };
    if b.sending(&content) {
        match one_out(w, h, owner, c, &content).await? {
            Sent::Pending(_) => return Ok(Sent::Pending(out_of(&book_of(h, owner, c)?, id))),
            Sent::Done(o) if o.to.iter().any(|d| d.state == NOT_CURRENT) && !o.reached() => {
                return mark_rows(h, owner, c, &stand, NOT_CURRENT, None).map(|b| Sent::Done(out_of(&b, id)));
            }
            Sent::Done(_) => {}
        }
    }
    let b = book_of(h, owner, c)?;
    if !b.reached(&content) || !b.sending(&stand) || crate::halt::on() {
        return Ok(Sent::Done(out_of(&b, id)));
    }
    let _ = one_out(w, h, owner, c, &stand).await;
    Ok(Sent::Done(out_of(&book_of(h, owner, c)?, id)))
}

async fn one_out<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, id: &str) -> Result<Sent, Said> {
    let set = need_on(h)?;
    let b = book_of(h, owner, c)?;
    let e = b.entry(id).cloned().ok_or_else(|| no(E_NO_MESSAGE, id))?;
    if !e.mine {
        return Err(no(E_NOT_MINE, id));
    }
    let signer = if e.from.is_empty() { owner } else { e.from.as_str() };
    match stands(h, signer, c.case.chain, e.stamp) {
        Stand::Yes => {}
        Stand::NotYet => return Ok(Sent::Pending(out_of(&b, id))),
        Stand::Unread(s) => return Err(s),
        Stand::HandedOver(_) => return mark_rows(h, owner, c, id, NOT_CURRENT, None).map(|b| Sent::Done(out_of(&b, id))),
    }
    let Some(m) = facts_now(h, owner, &c.case, e.stamp)? else { return Ok(Sent::Pending(out_of(&b, id))) };
    if m.sendable(&e.line, owner).is_err() {
        return mark_rows(h, owner, c, id, FAILED, Some(NOT_MEMBER)).map(|b| Sent::Done(out_of(&b, id)));
    }
    let me = Me::of(h, owner)?;
    need_kept(w).await?;
    if let Some(b) = upload_first(w, h, owner, c, id, &set, &me).await? {
        return Ok(Sent::Done(out_of(&b, id)));
    }
    let own = Some(book::targets(&directory(), &set.inbox));
    let b = reach_rows(w, h, owner, c, id, &e, &m, &me, &|r: &Delivery| r.state == SENDING, own).await?;
    Ok(Sent::Done(out_of(&b, id)))
}

#[cfg(feature = "net")]
pub fn send(h: &dyn Host, owner: &str, c: &CaseRef, line_word: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Result<Out, Said> {
    now(send_over(&Desk(&InTurn), h, owner, c, line_word, text, file))
}

pub async fn send_over<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, line_word: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Result<Out, Said> {
    let entered = enter(h, owner, c, Entry::note(line_word, text, file))?;
    match deliver_over(w, h, owner, c, &entered.id).await? {
        Sent::Done(o) => {
            if o.handed_over() {
                return Err(no(E_NOT_CURRENT, format!("{owner} is no longer this seat's key on chain {}; message {} was not sent", c.case.chain, o.id)));
            }
            Ok(o)
        }
        Sent::Pending(o) => Ok(o),
    }
}

#[cfg(feature = "net")]
pub fn resume(h: &dyn Host, owner: &str, fan: &dyn Fan) -> usize {
    now(resume_over(&Desk(fan), h, owner))
}

pub async fn resume_over<W: Wire>(w: &W, h: &dyn Host, owner: &str) -> usize {
    resume_of(w, h, owner, None).await
}


async fn resume_of<W: Wire>(w: &W, h: &dyn Host, owner: &str, only: Option<&Case>) -> usize {
    let Ok(all) = books(h, owner) else { return 0 };
    let mut n = 0;
    for b in all {
        let Some(case) = b.case.clone().filter(|c| only.is_none_or(|o| o == c)) else { continue };
        let c = CaseRef { case, title: b.title.clone(), seat: b.seat.clone() };
        own_again(w, h, owner, &c, &b).await;
        let ids: Vec<String> = b.entries.iter().filter(|e| e.mine && b.sending(&e.letter.id_hex())).map(|e| e.letter.id_hex()).filter(|id| !b.waits(id)).collect();
        for id in ids {
            if crate::halt::on() {
                return n;
            }
            if matches!(deliver_over(w, h, owner, &c, &id).await, Ok(Sent::Done(_))) {
                n += 1;
            }
        }
    }
    n
}

async fn own_again<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, b: &Book) {
    let owed: Vec<Stored> = b.own.iter().filter(|id| !b.sending(id)).filter_map(|id| b.entry(id).cloned()).collect();
    let (Some(set), Ok(me)) = (h.set().filter(|_| !owed.is_empty()), Me::of(h, owner)) else { return };
    if need_kept(w).await.is_err() {
        return;
    }
    let to = book::targets(&directory(), &set.inbox);
    for e in owed {
        if crate::halt::on() {
            return;
        }
        let reach = std::sync::Arc::new(Reach { letter: e.letter.clone(), keys: e.keys.clone(), comm: me.comm, now: h.now(), dir: directory() });
        w.landings(reaching(&reach, &e.letter.id_hex(), Vec::new(), Some(to.clone()), h.stamp()), &mut |l| land(h, owner, c, l)).await;
    }
}

pub fn told_anywhere(h: &dyn Host, owner: &str, set: &Set) -> bool {
    let mine = mine_of(h, owner);
    book::targets(&directory(), &set.inbox).iter().any(|t| mine.told_at(owner, t).is_some())
}

#[cfg(feature = "net")]
pub fn publish(h: &dyn Host, owner: &str, set: &Set, force: bool) -> Vec<(String, bool)> {
    publish_told(h, owner, set, force).into_iter().map(|(u, why)| (u, why.is_none())).collect()
}

#[cfg(feature = "net")]
pub fn publish_told(h: &dyn Host, owner: &str, set: &Set, force: bool) -> Vec<(String, Option<Said>)> {
    now(publish_told_over(&Desk(&InTurn), h, owner, set, force))
}

pub async fn publish_told_over<W: Wire>(w: &W, h: &dyn Host, owner: &str, set: &Set, force: bool) -> Vec<(String, Option<Said>)> {
    let now = h.now();
    let targets = book::targets(&directory(), &set.inbox);
    let self_rec = mine_of(h, owner);
    let due: Vec<String> = targets.iter().filter(|t| force || book::due(self_rec.told_at(owner, t), now)).cloned().collect();
    if due.is_empty() {
        return Vec::new();
    }
    let Ok(m) = Me::of(h, owner) else { return Vec::new() };
    let mut sess = Round::directory(w, &due, now);
    let set = &with_elsewhere(&mut sess, h, &m, set, &self_rec).await;
    let Ok(evs) = book::statements(h, owner, &m, set.on, &set.inbox, &set.files, now) else {
        sess.close();
        return Vec::new();
    };
    let mut out: Vec<(String, Option<Said>)> = due.iter().map(|u| (u.clone(), None)).collect();
    for e in &evs {
        for (url, r) in sess.publish_all(e, Some(&m.comm)).await {
            let why = match r {
                Ok(crate::relay::Put::Taken) => continue,
                Ok(crate::relay::Put::Refused(why)) => (crate::refuse::RELAY_REFUSED.to_string(), why),
                Err(e) => said(e),
            };
            if let Some(x) = out.iter_mut().find(|(u, _)| *u == url) {
                x.1.get_or_insert(why);
            }
        }
    }
    sess.close();
    let _ = change_mine(h, owner, |self_rec| {
        if set.on && self_rec.since == 0 {
            self_rec.since = self_rec.published.iter().map(|(_, t)| *t).min().unwrap_or(now);
        }
        for (u, why) in &out {
            if why.is_none() {
                self_rec.told(owner, u, now);
                self_rec.lists = Some((set.inbox.clone(), set.files.clone()));
            }
        }
    });
    out
}

const ELSEWHERE_MOST: usize = 8;

async fn with_elsewhere<W: Wire>(sess: &mut Round<'_, W>, h: &dyn Host, me: &Me, set: &Set, had: &Mine) -> Set {
    if had.lists.is_none() && !had.published.is_empty() {
        return set.clone();
    }
    let (inbox, files) = sess.lists(&me.key).await;
    let (last_inbox, last_files) = had.lists.clone().unwrap_or_default();
    let with = |mine: &[String], theirs: Vec<String>, last: &[String]| {
        let new = theirs.into_iter().filter(|u| !mine.contains(u) && !last.contains(u)).take(ELSEWHERE_MOST);
        mine.iter().cloned().chain(new).collect::<Vec<String>>()
    };
    let wide = Set { on: set.on, inbox: with(&set.inbox, inbox, &last_inbox), files: with(&set.files, files, &last_files) };
    if wide != *set && h.widen(&wide).is_err() {
        return set.clone();
    }
    wide
}

#[cfg(feature = "net")]
pub fn publish_every(h: &dyn Host, set: &Set, force: bool) -> Vec<(String, Option<Said>)> {
    now(publish_every_over(&Desk(&InTurn), h, set, force))
}

pub async fn publish_every_over<W: Wire>(w: &W, h: &dyn Host, set: &Set, force: bool) -> Vec<(String, Option<Said>)> {
    let mut out: Vec<(String, Option<Said>)> = Vec::new();
    let mut owners: Vec<String> = h.locals().into_iter().map(|(o, _)| o).collect();
    owners.sort();
    owners.dedup();
    for owner in owners {
        for (u, why) in publish_told_over(w, h, &owner, set, force).await {
            match out.iter_mut().find(|(x, _)| *x == u) {
                Some(x) => x.1 = x.1.take().or(why),
                None => out.push((u, why)),
            }
        }
    }
    out
}

pub struct Pulled {
    pub kept: usize,
    pub reached: usize,
    pub down: Vec<String>,
    pub closing: bool,
}

#[cfg(feature = "net")]
pub fn pull_all(h: &dyn Host, ob: Option<&dyn Outbox>) -> Result<Pulled, Said> {
    now(pull_all_over(&Desk(&InTurn), h, ob))
}

pub async fn pull_all_over<W: Wire>(w: &W, h: &dyn Host, ob: Option<&dyn Outbox>) -> Result<Pulled, Said> {
    pull_of(w, h, ob, None).await
}

#[cfg(feature = "net")]
pub fn pull_case(h: &dyn Host, ob: Option<&dyn Outbox>, case: &Case) -> Result<Pulled, Said> {
    now(pull_case_over(&Desk(&InTurn), h, ob, case))
}

pub async fn pull_case_over<W: Wire>(w: &W, h: &dyn Host, ob: Option<&dyn Outbox>, case: &Case) -> Result<Pulled, Said> {
    pull_of(w, h, ob, Some(case)).await
}

async fn pull_of<W: Wire>(w: &W, h: &dyn Host, ob: Option<&dyn Outbox>, only: Option<&Case>) -> Result<Pulled, Said> {
    let mut total = Pulled { kept: 0, reached: 0, down: Vec::new(), closing: false };
    let Some(mut set) = h.set() else { return Ok(total) };
    for (owner, seat) in h.locals() {
        if !set.on || crate::halt::on() {
            break;
        }
        let Ok(ring) = Ring::of(h, &owner) else { continue };
        let _ = publish_told_over(w, h, &owner, &set, false).await;
        set = h.set().unwrap_or(set);
        let p = pull_one(w, h, &owner, &seat, &ring, &set, only).await?;
        resume_of(w, h, &owner, only).await;
        if let Some(ob) = ob {
            crate::outbox::tick_of(w, h, ob, &owner, &set, only).await;
        }
        total.kept += p.kept;
        total.reached = total.reached.max(p.reached);
        total.down.extend(p.down);
        total.closing |= p.closing;
        if total.closing {
            break;
        }
    }
    Ok(total)
}

async fn pull_one<W: Wire>(w: &W, h: &dyn Host, owner: &str, seat: &str, ring: &Ring, set: &Set, only: Option<&Case>) -> Result<Pulled, Said> {
    let now = h.now();
    let relays = book::targets(&directory(), &set.inbox);
    let marks = mine_of(h, owner);
    let formers = ring.formers();
    let got = book::pull_over(w, &ring.comms(), &relays, &|u| marks.since_at(&formers, u), now).await;
    let arrived = h.stamp();
    let mut kept = take(w, h, owner, seat, ring, set, just_in(got.wraps, arrived, false), only).await?;
    change_mine(h, owner, |m| m.answered_for(&formers, &got.answered, now))?;
    if !got.closing {
        kept += bring_back(w, h, owner, seat, ring, set, only).await?;
    }
    Ok(Pulled { kept, reached: got.reached, down: got.down.iter().map(|(u, r)| format!("{u} · {}", r.name)).collect(), closing: got.closing })
}

pub(crate) async fn bring_back_all<W: Wire>(w: &W, h: &dyn Host, owner: &str, seat: &str, set: &Set) -> usize {
    let Ok(ring) = Ring::of(h, owner) else { return 0 };
    bring_back(w, h, owner, seat, &ring, set, None).await.unwrap_or(0)
}


async fn bring_back<W: Wire>(w: &W, h: &dyn Host, owner: &str, seat: &str, ring: &Ring, set: &Set, only: Option<&Case>) -> Result<usize, Said> {
    let Some(opened) = h.first_opened(owner, only) else { return Ok(0) };
    let mine = mine_of(h, owner);
    let relays: Vec<String> = book::targets(&directory(), &set.inbox).into_iter().filter(|u| opened < mine.asked_from(u)).collect();
    if relays.is_empty() {
        return Ok(0);
    }
    let got = book::pull_back_over(w, &ring.comms(), &relays, opened, h.now()).await;
    let arrived = h.stamp();
    let kept = take(w, h, owner, seat, ring, set, just_in(got.wraps, arrived, true), only).await?;
    change_mine(h, owner, |m| m.asked_back(&got.answered, opened))?;
    Ok(kept)
}

pub fn caught_up(h: &dyn Host, url: &str) {
    let now = h.now();
    for (owner, _) in h.locals() {
        let formers = Ring::of(h, &owner).map(|r| r.formers()).unwrap_or_default();
        let _ = change_mine(h, &owner, |m| m.answered_for(&formers, &[url.to_string()], now));
    }
}

#[cfg(feature = "net")]
pub fn take_pushed(h: &dyn Host, wraps: Vec<Event>) -> Result<usize, Said> {
    now(take_pushed_over(&Desk(&InTurn), h, wraps))
}

pub async fn take_pushed_over<W: Wire>(w: &W, h: &dyn Host, wraps: Vec<Event>) -> Result<usize, Said> {
    let Some(set) = h.set() else { return Ok(0) };
    let arrived = h.stamp();
    let mut kept = 0;
    for (owner, seat) in h.locals() {
        let Ok(ring) = Ring::of(h, &owner) else { continue };
        let mine = just_in(wraps.iter().filter(|e| e.tag("p").iter().any(|t| t.get(1).is_some_and(|k| ring.holds(k)))).cloned(), arrived, false);
        if mine.is_empty() {
            continue;
        }
        kept += take(w, h, &owner, &seat, &ring, &set, mine, None).await?;
    }
    Ok(kept)
}

#[cfg(feature = "net")]
pub fn rejudge(h: &dyn Host) -> usize {
    now(rejudge_over(&Desk(&InTurn), h))
}

pub async fn rejudge_over<W: Wire>(w: &W, h: &dyn Host) -> usize {
    let Some(set) = h.set() else { return 0 };
    let mut kept = 0;
    for (owner, seat) in h.locals() {
        if mine_of(h, &owner).wait.is_empty() {
            continue;
        }
        let Ok(ring) = Ring::of(h, &owner) else { continue };
        kept += take(w, h, &owner, &seat, &ring, &set, Vec::new(), None).await.unwrap_or(0);
    }
    kept
}

struct Opened {
    from: Waited,
    keys: Vec<[u8; 32]>,
    letter: Letter,
}

#[allow(clippy::too_many_arguments)]
async fn take<W: Wire>(over: &W, h: &dyn Host, owner: &str, seat: &str, ring: &Ring, set: &Set, wraps: Vec<Waited>, only: Option<&Case>) -> Result<usize, Said> {
    let now = h.now();
    let comms = ring.comms();
    let Mine { wait: waited, seen, .. } = mine_of(h, owner);
    let taken: Vec<[u8; 32]> = waited.iter().map(|w| w.wrap.id).collect();
    let mut all = wraps;
    all.extend(waited);
    let mut opened: Vec<Opened> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    let mut waits: Vec<Waited> = Vec::new();
    for w in all {
        let wid = w.wrap.id_hex();
        if seen.contains(&wid) || opened.iter().any(|o| o.from.wrap.id == w.wrap.id) {
            continue;
        }
        match book::unwrap(&w.wrap, &comms) {
            Unwrapped::Letter { letter, .. } if only.is_some_and(|c| *c != letter.case) => waits.push(w),
            Unwrapped::Letter { opened: o, letter, .. } => opened.push(Opened { from: w, keys: o.keys, letter: *letter }),
            Unwrapped::Drop("keys") => {}
            Unwrapped::Drop(_) => dropped.push(wid),
        }
    }
    opened.sort_by_key(|o| o.letter.event.created_at);
    let senders: Vec<[u8; 32]> = {
        let mut v: Vec<[u8; 32]> = opened.iter().map(|o| o.letter.event.pubkey).collect();
        v.sort();
        v.dedup();
        v
    };
    let (who, answered) = if senders.is_empty() {
        (std::collections::BTreeMap::new(), 0)
    } else {
        let mut dir = Round::directory(over, &directory(), now);
        let x = dir.senders(&senders).await;
        dir.close();
        x
    };
    let mut kept = 0;
    let mut replies: Vec<(CaseRef, Line, Type)> = Vec::new();
    {
        let _g = guard();
        for o in opened {
            let wid = o.from.wrap.id_hex();
            let (arrived, back) = (o.from.arrived, o.from.back);
            let addrs = who.get(&o.letter.event.pubkey).cloned().unwrap_or_default();
            let sender = match addrs.as_slice() {
                [a] => a.clone(),
                [] if answered == 0 => {
                    waits.push(o.from);
                    continue;
                }
                _ => {
                    dropped.push(wid);
                    continue;
                }
            };
            let l = o.letter;
            let cref = CaseRef { case: l.case.clone(), title: h.title(&l.case), seat: seat.to_string() };
            let m = match h.facts(owner, &cref.case, arrived) {
                Known::Is(f) => f.value,
                Known::NotYet => {
                    h.ask(owner, &Want::Case(cref.case.clone()));
                    waits.push(o.from);
                    continue;
                }
                Known::No(s) if !crate::host::settled(&s) => {
                    h.ask(owner, &Want::Case(cref.case.clone()));
                    waits.push(o.from);
                    continue;
                }
                Known::No(_) => {
                    dropped.push(wid);
                    continue;
                }
            };
            if member::judge(&l, &sender, owner, &m).is_err() {
                dropped.push(wid);
                continue;
            }
            let rid = case_record(&l.case);
            let mut b = load(h, owner, &rid)?.unwrap_or_else(|| fresh(owner, &cref));
            dropped.push(wid);
            if matches!(l.kind, Type::Closed | Type::Opened) {
                b.set_member(&sender, l.kind == Type::Closed, l.event.created_at);
            }
            if b.closed && !matches!(l.kind, Type::Closed | Type::Opened) {
                if !back && !sender.eq_ignore_ascii_case(owner) {
                    replies.push((cref, Line::Group, Type::Closed));
                }
                b.save(h)?;
                continue;
            }
            if l.kind == Type::Receipt {
                if let (Some(m), Some(e)) = (&l.manifest, l.replies) {
                    let _ = crate::outbox::received(h, owner, m, &hexs::lower(&e));
                }
                receipt_landed(&mut b, &l, &sender);
            }
            if b.has(&l.event.id) {
                b.save(h)?;
                continue;
            }
            b.push(l.line.clone(), l.event.clone(), o.keys, &sender, sender.eq_ignore_ascii_case(owner), now, arrived);
            if back {
                b.in_order();
            }
            b.save(h)?;
            kept += 1;
        }
        let mut m = mine_of(h, owner);
        m.wait.retain(|w| !taken.contains(&w.wrap.id));
        m.seen.extend(dropped);
        for w in waits {
            if !m.wait.iter().any(|x| x.wrap.id == w.wrap.id) {
                m.wait.push(w);
            }
        }
        save_mine(h, owner, &m)?;
    }
    for (c, line, kind) in replies {
        let _ = simple_over(over, h, owner, &ring.now, set, &c, &line, kind, None).await;
    }
    Ok(kept)
}

fn receipt_landed(b: &mut Book, l: &Letter, sender: &str) {
    if let Some(e) = l.replies {
        let id = hexs::lower(&e);
        let mut ds = b.deliveries(&id);
        if let Some(d) = ds.iter_mut().find(|d| d.address.eq_ignore_ascii_case(sender)) {
            d.state = RECEIVED.into();
            d.why = None;
        }
        b.set_deliveries(&id, ds);
    }
}


#[cfg(feature = "net")]
#[allow(clippy::too_many_arguments)]
pub fn simple(h: &dyn Host, owner: &str, me: &Me, set: &Set, c: &CaseRef, line: &Line, kind: Type, replying: Option<(&Stored, Vec<[u8; 32]>)>) -> Result<String, Said> {
    now(simple_over(&Desk(&InTurn), h, owner, me, set, c, line, kind, replying))
}

#[allow(clippy::too_many_arguments)]
pub async fn simple_over<W: Wire>(w: &W, h: &dyn Host, owner: &str, _me: &Me, _set: &Set, c: &CaseRef, line: &Line, kind: Type, replying: Option<(&Stored, Vec<[u8; 32]>)>) -> Result<String, Said> {
    let mut e = Entry { kind, line: line_word_of(line), text: String::new(), file: None, replies: None, only: None, hide: None };
    if let Some((s, got)) = replying {
        e.replies = Some((s.letter.clone(), got, letter::read(&s.letter).and_then(|l| l.manifest)));
        e.only = Some(s.from.clone());
    }
    let entered = enter(h, owner, c, e)?;
    match deliver_over(w, h, owner, c, &entered.id).await? {
        Sent::Done(o) if o.to.is_empty() || o.reached() => Ok(o.id),
        Sent::Done(o) => Err(no(E_UNSENT, format!("no relay took message {}", o.id))),
        Sent::Pending(o) => Ok(o.id),
    }
}

fn line_word_of(line: &Line) -> String {
    match line {
        Line::Group => "group".into(),
        Line::Party(a) => a.clone(),
    }
}

pub fn book_of(h: &dyn Host, owner: &str, c: &CaseRef) -> Result<Book, Said> {
    Ok(load(h, owner, &case_record(&c.case))?.unwrap_or_else(|| fresh(owner, c)))
}

fn change(h: &dyn Host, owner: &str, c: &CaseRef, f: impl FnOnce(&mut Book) -> Result<(), Said>) -> Result<Book, Said> {
    let _g = guard();
    let mut b = load(h, owner, &case_record(&c.case))?.unwrap_or_else(|| fresh(owner, c));
    f(&mut b)?;
    b.save(h)?;
    Ok(b)
}

pub fn mark_read(h: &dyn Host, owner: &str, c: &CaseRef, line: &Line, through: Option<u64>) -> Result<Book, Said> {
    if let Some(b) = load(h, owner, &case_record(&c.case))?.filter(|b| read_already(b, line, through)) {
        return Ok(b);
    }
    change(h, owner, c, |b| {
        let top = b.entries.iter().filter(|e| e.line == *line).map(|e| e.seq).max().unwrap_or(0);
        let to = through.unwrap_or(top);
        if to > top {
            return Err(no(E_NO_MESSAGE, format!("no message {to} on this line")));
        }
        b.set_read(line, to);
        Ok(())
    })
}

fn read_already(b: &Book, line: &Line, through: Option<u64>) -> bool {
    let top = b.entries.iter().filter(|e| e.line == *line).map(|e| e.seq).max().unwrap_or(0);
    let to = through.unwrap_or(top);
    to <= top && b.read_of(line) >= to
}

pub fn mute(h: &dyn Host, owner: &str, c: &CaseRef, on: bool) -> Result<Book, Said> {
    change(h, owner, c, |b| {
        b.mute = on;
        Ok(())
    })
}

pub struct Switched {
    pub book: Book,
    pub told: Sent,
}

#[cfg(feature = "net")]
pub fn receiving(h: &dyn Host, owner: &str, c: &CaseRef, on: bool) -> Result<Switched, Said> {
    now(receiving_over(&Desk(&InTurn), h, owner, c, on, h.stamp()))
}

pub async fn receiving_over<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, on: bool, since: u64) -> Result<Switched, Said> {
    need_on(h)?;
    Me::of(h, owner)?;
    match stands(h, owner, c.case.chain, since) {
        Stand::Yes => {}
        Stand::HandedOver(_) => return Err(no(E_NOT_CURRENT, format!("{owner} is no longer this seat's key on chain {}; receiving was left as it was", c.case.chain))),
        Stand::NotYet => return Err(no(E_CHAIN_UNREAD, format!("this seat's key on chain {} is being read; receiving was left as it was, try again", c.case.chain))),
        Stand::Unread(s) => return Err(s),
    }
    if let Some(m) = facts_now(h, owner, &c.case, 0)? {
        m.sendable(&Line::Group, owner).map_err(said)?;
    }
    let book = change(h, owner, c, |b| {
        b.closed = !on;
        Ok(())
    })?;
    let e = Entry { kind: if on { Type::Opened } else { Type::Closed }, line: line_word_of(&Line::Group), text: String::new(), file: None, replies: None, only: None, hide: None };
    let entered = enter(h, owner, c, e)?;
    let told = deliver_over(w, h, owner, c, &entered.id).await?;
    Ok(Switched { book, told })
}

pub struct Fetched {
    pub blob: crate::letter::Blob,
    pub plain: Vec<u8>,
}

#[cfg(feature = "net")]
pub fn fetch_file(h: &dyn Host, owner: &str, c: &CaseRef, id: &str) -> Result<(Stored, Fetched), Said> {
    now(fetch_file_over(&Desk(&InTurn), h, owner, c, id))
}

pub async fn fetch_file_over<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, id: &str) -> Result<(Stored, Fetched), Said> {
    need_on(h)?;
    let b = book_of(h, owner, c)?;
    let e = b.entry(id).cloned().ok_or_else(|| no(E_NO_MESSAGE, id))?;
    let l = letter::read(&e.letter).ok_or_else(|| no(E_NO_MESSAGE, id))?;
    let (blob, key) = match (l.blobs.first(), e.keys.first()) {
        (Some(bl), Some(k)) if l.kind == Type::File => (bl.clone(), *k),
        _ => return Err(no(E_NOT_FILE, id)),
    };
    let me = Me::of(h, owner)?;
    let now = h.now();
    let also = match mine_of(h, owner).card(&e.from, h.stamp()) {
        Some(c) => c.files.clone(),
        None => {
            let mut d = Round::directory(w, &directory(), now);
            let f = match d.find(&e.from).await {
                Find::Open { files, .. } => files,
                _ => Vec::new(),
            };
            d.close();
            f
        }
    };
    match book::get_file_over(w, &blob, &key, &also, &me.comm, now).await {
        Ok(plain) => Ok((e, Fetched { blob, plain })),
        Err(r) => {
            let state = if r.name == crate::refuse::FILE_HASH { "bad" } else { "gone" };
            change(h, owner, c, |b| {
                b.set_file(id, state, None);
                Ok(())
            })?;
            Err(said(r))
        }
    }
}

#[cfg(feature = "net")]
pub fn fetched(h: &dyn Host, owner: &str, c: &CaseRef, e: &Stored, f: &Fetched, shown: &str) -> Result<String, Said> {
    now(fetched_over(&Desk(&InTurn), h, owner, c, e, f, shown))
}

pub async fn fetched_over<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, e: &Stored, f: &Fetched, shown: &str) -> Result<String, Said> {
    let id = e.letter.id_hex();
    change(h, owner, c, |b| {
        b.set_file(&id, "fetched", Some(shown.to_string()));
        Ok(())
    })?;
    if e.mine {
        return Ok("none".to_string());
    }
    let set = need_on(h)?;
    let me = Me::of(h, owner)?;
    Ok(match simple_over(w, h, owner, &me, &set, c, &e.line, Type::Receipt, Some((e, vec![f.blob.ox]))).await {
        Ok(_) => "sent".into(),
        Err((n, d)) => format!("failed: {n}: {d}"),
    })
}

fn seat_member<'a>(m: &'a Members, r: &Delivery) -> Option<&'a member::Member> {
    match r.seat.as_str() {
        "judge" => {
            let was = if r.stands_for.is_empty() { &r.address } else { &r.stands_for };
            m.judges.iter().find(|j| j.stands_for.eq_ignore_ascii_case(was) || j.address.eq_ignore_ascii_case(was))
        }
        _ if !r.stands_for.is_empty() => m.parties.iter().find(|p| p.stands_for.eq_ignore_ascii_case(&r.stands_for)),
        "buyer" => m.parties.iter().find(|p| p.role == member::Role::Party(0)),
        "seller" => m.parties.iter().find(|p| p.role == member::Role::Party(1)),
        _ => m.parties.iter().chain(m.judges.iter()).find(|x| x.address.eq_ignore_ascii_case(&r.address) || x.stands_for.eq_ignore_ascii_case(&r.address)),
    }
}

#[cfg(feature = "net")]
pub fn resend(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, only: Option<&str>, fan: &dyn Fan) -> Result<Sent, Said> {
    now(resend_over(&Desk(fan), h, owner, c, id, only))
}

pub async fn resend_over<W: Wire>(w: &W, h: &dyn Host, owner: &str, c: &CaseRef, id: &str, only: Option<&str>) -> Result<Sent, Said> {
    need_on(h)?;
    {
        let _g = guard();
        let mut b = book_of(h, owner, c)?;
        let e = b.entry(id).cloned().ok_or_else(|| no(E_NO_MESSAGE, format!("message {id} is not in this machine's book; it cannot be sent again from here")))?;
        if !e.mine {
            return Err(no(E_NOT_MINE, id));
        }
        let ids = b.halves(id).map_or_else(|| vec![id.to_string()], |(content, stand)| vec![content, stand]);
        if let Some(o) = only
            && !ids.iter().flat_map(|i| b.deliveries(i)).any(|r| r.address.eq_ignore_ascii_case(o) || r.stands_for.eq_ignore_ascii_case(o))
        {
            return Err(no(E_ARGS, format!("--to {o} is not one of the recipients of message {id}")));
        }
        let pick = |r: &Delivery| !r.done() && only.is_none_or(|o| r.address.eq_ignore_ascii_case(o) || r.stands_for.eq_ignore_ascii_case(o));
        let mut any = false;
        for i in &ids {
            any |= resealed(&mut b, i, &pick);
        }
        if any {
            b.save(h)?;
        }
    }
    deliver_over(w, h, owner, c, id).await
}

fn resealed(b: &mut Book, id: &str, pick: &dyn Fn(&Delivery) -> bool) -> bool {
    let mut rows = b.deliveries(id);
    let mut any = false;
    for r in rows.iter_mut().filter(|r| pick(r)) {
        r.state = SENDING.into();
        r.why = None;
        any = true;
    }
    if any {
        b.set_deliveries(id, rows);
        if !b.queued.iter().any(|q| q == id) {
            b.queued.push(id.to_string());
        }
    }
    any
}


pub fn station(list: &mut Vec<String>, url: &str, add: bool, relay: bool) -> Result<(), Said> {
    let norm = if relay { crate::file::relay_url(url) } else { crate::file::files_url(url) }.map_err(said)?;
    match (add, list.contains(&norm)) {
        (true, true) => Err(no(E_STATION_HAVE, norm)),
        (true, false) => {
            list.push(norm);
            Ok(())
        }
        (false, false) => Err(no(E_STATION_NOT_IN, norm)),
        (false, true) if relay && list.len() == 1 => Err(no(E_STATION_LAST, norm)),
        (false, true) => {
            list.retain(|u| *u != norm);
            Ok(())
        }
    }
}

#[cfg(feature = "net")]
pub fn bindings_of(pubkeys: &[[u8; 32]], now: u64) -> Vec<Event> {
    bindings_asked(pubkeys, now).0
}

#[cfg(feature = "net")]
pub fn bindings_asked(pubkeys: &[[u8; 32]], now: u64) -> (Vec<Event>, bool) {
    crate::wire::now(bindings_asked_over(&Desk(&InTurn), pubkeys, now))
}

pub async fn bindings_asked_over<W: Wire>(w: &W, pubkeys: &[[u8; 32]], now: u64) -> (Vec<Event>, bool) {
    let mut dir = Round::directory(w, &directory(), now);
    let mut out = Vec::new();
    let mut answered = true;
    let mut seen: Vec<[u8; 32]> = Vec::new();
    for k in pubkeys {
        if seen.contains(k) {
            continue;
        }
        seen.push(*k);
        let f = crate::relay::filter(&[crate::KIND_BINDING], &[hexs::lower(k)], &[], None);
        let (evs, n) = dir.query_all(&f, &[]).await;
        answered &= n > 0;
        if let Some(b) = evs.into_iter().filter(|e| crate::key::read(e).is_some()).max_by_key(|e| e.created_at) {
            out.push(b);
        }
    }
    dir.close();
    (out, answered)
}

pub fn live_filter(keys: &[[u8; 32]], since: u64) -> Value {
    let pks: Vec<String> = keys.iter().filter_map(|k| crate::event::xonly(k).ok()).map(|k| hexs::lower(&k)).collect();
    crate::relay::filter(&[crate::KIND_WRAP], &[], &[("p", pks)], Some(since.saturating_sub(crate::BACKDATE_MAX)))
}

#[cfg(test)]
mod tests {
    use super::{Book, Mine};

    #[test]
    fn one_who_has_the_letter_is_not_taken_for_one_still_owed_by_a_try_that_ran_beside() {
        let row = |state: &str| super::Delivery { address: "0x0b".into(), seat: "seller".into(), state: state.into(), why: None, stands_for: String::new() };
        let mut b = Book::default();
        b.set_deliveries("m", vec![row(super::SENDING)]);
        b.land("m", row(super::DELIVERED));
        b.land("m", row(super::FAILED));
        assert_eq!(b.deliveries("m"), vec![row(super::DELIVERED)], "victim: a sender told a letter the other party holds was not delivered, and sending it again for ever");
        assert!(!b.sending("m"));
    }

    #[test]
    fn a_station_mark_moves_only_when_that_station_answered() {
        let mut m = Mine { since: 100, ..Default::default() };
        m.answered(&["wss://a".into()], 500);
        assert_eq!((m.mark_of("wss://a"), m.mark_of("wss://b")), (500, 100), "victim: a member whose letters to a silent relay fall out of the window");
        m.answered(&["wss://b".into()], 900);
        assert_eq!((m.mark_of("wss://a"), m.mark_of("wss://b")), (500, 900));
    }

    #[test]
    fn a_relay_told_of_one_key_is_still_owed_another_and_one_written_before_is_told_once_more() {
        let mut m = Mine { published: vec![("wss://a".into(), 100)], ..Default::default() };
        assert_eq!(m.told_at("0xK1", "wss://a"), None, "a line naming no key is told once more");
        m.told("0xK1", "wss://a", 500);
        assert_eq!((m.told_at("0xk1", "wss://a"), m.told_at("0xK2", "wss://a"), m.told_at("0xK1", "wss://b")), (Some(500), None, None), "victim: a key in office after a rotation whose binding no relay is ever given");
        m.told("0xK2", "wss://a", 900);
        assert_eq!((m.told_at("0xK1", "wss://a"), m.told_at("0xK2", "wss://a"), m.published.len()), (Some(500), Some(900), 2));
    }

    #[test]
    fn two_letters_sent_in_one_second_carry_increasing_times_so_readers_keep_their_order() {
        let ev = |at: u64| crate::event::Event { id: [at as u8; 32], pubkey: [1; 32], created_at: at, kind: 1, tags: Vec::new(), content: String::new(), sig: [0; 64] };
        let mut b = Book::default();
        assert_eq!(b.next_at(100), 100);
        b.push(crate::letter::Line::Group, ev(100), Vec::new(), "0xa", true, 100, 0);
        assert_eq!(b.next_at(100), 101, "victim: a reader who sees the second of two letters sent in one second above the first");
        b.push(crate::letter::Line::Group, ev(500), Vec::new(), "0xb", false, 100, 0);
        assert_eq!(b.next_at(100), 101, "only this seat's own letters set the floor");
        assert_eq!(b.next_at(200), 200);
    }
}
