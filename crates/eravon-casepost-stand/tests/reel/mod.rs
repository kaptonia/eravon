#![allow(dead_code)]

#[path = "../scene/mod.rs"]
pub mod scene;

use eravon_casepost::event::Event;
use eravon_casepost::hidden::{Before, Hide, Of};
use eravon_casepost::host::{Keys, Known, Said, Set, Want};
use eravon_casepost::json::{self, Value};
use eravon_casepost::letter::{Line, Type};
use eravon_casepost::member::{self, Members, Reading, SeatRead};
use eravon_casepost::outbox::{self, File, Origins, Outbox, Sealed, Staged};
use eravon_casepost::post::{self, CaseRef, Entry, Out, Pulled, Sent, Stored, Switched};
use eravon_casepost::table::{set_stations, Stations};
use eravon_casepost::{b64, file, hexs, key, letter, refuse};
use scene::stand::tape::{written, Reel, Tape};
use scene::stand::{files, keys, relay, Knobs};
use scene::{mem, sample, Mem, BUYER, JUDGE, JUDGE2, NOW, SELLER, SELLER2};
use std::sync::atomic::{AtomicU64, Ordering};

pub trait Goes {
    fn publish(&self, h: &Mem, force: bool) -> Vec<(String, Option<Said>)>;
    fn deliver(&self, h: &Mem, c: &CaseRef, id: &str) -> Result<Sent, Said>;
    fn resend(&self, h: &Mem, c: &CaseRef, id: &str, only: Option<&str>) -> Result<Sent, Said>;
    fn pull(&self, h: &Mem, ob: Option<&dyn Outbox>) -> Result<Pulled, Said>;
    fn receiving(&self, h: &Mem, c: &CaseRef, on: bool) -> Result<Switched, Said>;
    fn fetch(&self, h: &Mem, c: &CaseRef, id: &str) -> Result<String, Said>;
    fn receipt(&self, h: &Mem, c: &CaseRef, s: &Stored) -> Result<String, Said>;
    fn bindings(&self, keys: &[[u8; 32]]) -> (Vec<Event>, bool);
    fn post(&self, url: &str, e: &Event) -> bool;
    fn listen(&self, h: &Mem, url: &str) -> usize;
}

pub struct Stage<'a> {
    go: &'a dyn Goes,
    pub dir: String,
    pub inbox: String,
    pub files: [String; 2],
    refuse_to: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    hosts: Vec<(&'static str, Mem)>,
    said: Vec<Value>,
}

const DOWN: &str = "ws://127.0.0.1:9";
pub const PORT: u16 = 28_471;

pub type Play = fn(&mut Stage<'_>);

pub struct Scene {
    pub name: &'static str,
    pub knobs: fn() -> Knobs,
    pub play: Play,
}

const fn scene(name: &'static str, knobs: fn() -> Knobs, play: Play) -> Scene {
    Scene { name, knobs, play }
}

pub const SCENES: [Scene; 17] = [
    scene("publish", Knobs::default, publish),
    scene("letters", Knobs::default, letters),
    scene("auth", || Knobs { auth_wraps: true, ..Knobs::default() }, auth),
    scene("unreached", Knobs::default, unreached),
    scene("refused", Knobs::default, refused),
    scene("hung-up", || Knobs { hang_up_on: Some(eravon_casepost::KIND_WRAP), ..Knobs::default() }, hung_up),
    scene("file-401", || Knobs { files_keys: vec!["nobody".into()], ..Knobs::default() }, one_file),
    scene("file-413", || Knobs { files_max: Some(4), ..Knobs::default() }, one_file),
    scene("file-415", || Knobs { media_only: true, ..Knobs::default() }, one_file),
    scene("file-404", || Knobs { gone: true, ..Knobs::default() }, one_file),
    scene("file-swapped", || Knobs { swap_bytes: true, ..Knobs::default() }, one_file),
    scene("file-get-401", || Knobs { get_keys: vec![signs(&SELLER)], ..Knobs::default() }, one_file),
    scene("judged-later", Knobs::default, judged_later),
    scene("rotated", Knobs::default, rotated),
    scene("closed", Knobs::default, closed),
    scene("evidence", Knobs::default, evidence),
    scene("live", || Knobs { auth_wraps: true, ..Knobs::default() }, live),
];

fn me_of(k: &[u8; 32]) -> eravon_casepost::book::Me {
    eravon_casepost::book::Me::of(&keys::Raw(*k), "").expect("a messaging key")
}

fn signs(k: &[u8; 32]) -> String {
    hexs::lower(&me_of(k).key)
}

static DRAWN: AtomicU64 = AtomicU64::new(0);

pub fn drawn(buf: &mut [u8]) -> bool {
    for c in buf.chunks_mut(32) {
        let n = DRAWN.fetch_add(1, Ordering::SeqCst);
        c.copy_from_slice(&file::sha256(format!("drawn {n}").as_bytes())[..c.len()]);
    }
    true
}

pub struct Ran {
    pub reel: Reel,
    pub text: String,
}

pub fn run(s: &Scene, go: &dyn Goes, real: bool) -> Ran {
    let tape = Tape::default();
    let k = Knobs { clock: Some(NOW), tape: Some(tape.clone()), ..(s.knobs)() };
    let plain = Knobs { clock: Some(NOW), tape: Some(tape.clone()), ..Knobs::default() };
    let first = PORT + 4 * SCENES.iter().position(|x| x.name == s.name).expect("one of the scenes") as u16;
    let at = |k: &Knobs, n: u16| Knobs { at: Some(first + n), ..k.clone() };
    if real {
        relay::start(&at(&k, 0)).expect("the directory relay");
        relay::start(&at(&k, 1)).expect("the inbox relay");
        files::start(&at(&k, 2)).expect("the first file server");
        files::start(&at(&plain, 3)).expect("the second file server");
    }
    let url = |scheme: &str, n: u16| format!("{scheme}://127.0.0.1:{}", first + n);
    let mut stage = Stage { go, dir: url("ws", 0), inbox: url("ws", 1), files: [url("http", 2), url("http", 3)], refuse_to: k.refuse_to.clone(), hosts: Vec::new(), said: Vec::new() };
    stage.directory(None);
    DRAWN.store(0, Ordering::SeqCst);
    refuse::set_random(Some(drawn));
    (s.play)(&mut stage);
    refuse::set_random(None);
    set_stations(None);
    let books = Value::Obj(stage.hosts.iter().map(|(n, h)| (n.to_string(), book_value(h))).collect());
    let reel = tape.reel();
    let mut all = vec![("scene".to_string(), Value::s(s.name))];
    all.extend(reel.value());
    all.push(("said".into(), Value::Arr(stage.said)));
    all.push(("books".into(), books));
    Ran { reel, text: written(&all) }
}

fn book_value(h: &Mem) -> Value {
    Value::Obj(
        h.kept
            .borrow()
            .iter()
            .map(|((owner, shelf, name), (fields, parts))| {
                let f = fields.iter().map(|(k, v)| Value::Arr(vec![Value::s(k), Value::s(v)])).collect();
                let p = parts.iter().map(|(k, b)| (k.clone(), match std::str::from_utf8(b) {
                    Ok(t) => Value::s(t),
                    Err(_) => Value::Obj(vec![("b64".into(), Value::Str(b64::std_encode(b)))]),
                }));
                (format!("{owner}/{shelf}/{name}"), Value::Arr(vec![Value::Arr(f), Value::Obj(p.collect())]))
            })
            .collect(),
    )
}

fn rows(to: &[post::Delivery]) -> Value {
    Value::Arr(to.iter().map(|d| Value::Str(format!("{} {} {}", d.seat, d.state, d.why.as_deref().unwrap_or("-")))).collect())
}

fn told(r: Result<Out, Said>) -> Value {
    match r {
        Ok(o) => Value::Obj(vec![("id".into(), Value::Str(o.id)), ("to".into(), rows(&o.to))]),
        Err((n, d)) => Value::Str(format!("{n}: {d}")),
    }
}

impl Stage<'_> {
    fn directory(&self, only: Option<&str>) {
        set_stations(Some(Stations { directory: vec![only.unwrap_or(&self.dir).to_string()], inbox: vec![self.inbox.clone()], files: self.files.to_vec() }));
    }

    fn host(&mut self, name: &'static str, k: [u8; 32], publish: bool) {
        let set = Set { on: true, inbox: vec![self.inbox.clone()], files: self.files.to_vec() };
        let h = mem(k, set, sample().1);
        if publish {
            let r = self.go.publish(&h, true);
            assert!(r.iter().all(|(_, why)| why.is_none()), "{name}: {r:?}");
        }
        self.hosts.push((name, h));
    }

    fn at(&self, name: &str) -> &Mem {
        &self.hosts.iter().find(|(n, _)| *n == name).expect("a host of this scene").1
    }

    fn cref(&self) -> CaseRef {
        let case = sample().0;
        CaseRef { title: case.venue.clone(), case, seat: "party".into() }
    }

    fn say(&mut self, what: &str, v: Value) {
        self.said.push(Value::Arr(vec![Value::s(what), v]));
    }

    fn enters(&self, name: &str, e: Entry) -> String {
        let h = self.at(name);
        post::enter(h, &h.me, &self.cref(), e).expect("entered").id
    }

    fn sends(&mut self, name: &str, e: Entry) -> String {
        let id = self.enters(name, e);
        self.goes(name, &id);
        id
    }

    fn goes(&mut self, name: &str, id: &str) {
        let (c, h) = (self.cref(), self.at(name));
        let r = self.go.deliver(h, &c, id).map(Sent::out);
        self.say(&format!("{name} sends"), told(r));
    }

    fn again(&mut self, name: &str, id: &str, only: Option<&str>) {
        let (c, h) = (self.cref(), self.at(name));
        let r = self.go.resend(h, &c, id, only).map(Sent::out);
        self.say(&format!("{name} sends again"), told(r));
    }

    fn pulls(&mut self, name: &str) {
        let r = self.go.pull(self.at(name), None);
        self.pulled(name, r);
    }

    fn pulled(&mut self, name: &str, r: Result<Pulled, Said>) {
        let v = match r {
            Ok(p) => Value::Obj(vec![("kept".into(), Value::n(p.kept as u64)), ("reached".into(), Value::n(p.reached as u64)), ("down".into(), Value::Arr(p.down.iter().map(|d| Value::s(d)).collect()))]),
            Err((n, d)) => Value::Str(format!("{n}: {d}")),
        };
        self.say(&format!("{name} pulls"), v);
    }

    fn fetches(&mut self, name: &str, id: &str) {
        let r = self.go.fetch(self.at(name), &self.cref(), id);
        self.say(&format!("{name} fetches"), Value::Str(r.unwrap_or_else(|(n, d)| format!("{n}: {d}"))));
    }

    fn passes(&self, name: &str, secs: u64) {
        let h = self.at(name);
        h.now.set(h.now.get() + secs);
        h.clock.set(h.clock.get() + secs * 1000);
    }
}

fn note(text: &str) -> Entry {
    Entry::note("all", text, None)
}

fn publish(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, false);
    for force in [true, false] {
        let r = s.go.publish(s.at("buyer"), force);
        s.say("buyer is told of", Value::Arr(r.into_iter().map(|(u, why)| Value::Arr(vec![Value::Str(u), why.map_or(Value::Null, |(n, _)| Value::Str(n))])).collect()));
    }
    let (found, whole) = s.go.bindings(&[me_of(&BUYER).key, me_of(&SELLER).key]);
    s.say("bindings", Value::Arr(found.iter().map(|e| Value::Str(e.id_hex())).chain([Value::Bool(whole)]).collect()));
}

fn letters(s: &mut Stage<'_>) {
    for (n, k) in [("buyer", BUYER), ("seller", SELLER), ("judge", JUDGE)] {
        s.host(n, k, true);
    }
    s.sends("buyer", note("one line for all"));
    let file = s.sends("buyer", Entry::note("all", "the contract is in the file", Some(("contract.pdf".into(), b"%PDF the contract".to_vec()))));
    s.sends("buyer", note("Name: Lin").hidden(Some(Hide { of: Of::Address, before: Before::default() })));
    s.sends("seller", Entry::note("judge", "for the judge alone", None));
    for n in ["seller", "judge", "buyer"] {
        s.pulls(n);
    }
    s.fetches("seller", &file);
    s.fetches("judge", &file);
    s.pulls("buyer");
    s.passes("seller", 600);
    s.pulls("seller");
}

fn auth(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, true);
    s.host("seller", SELLER, true);
    s.sends("buyer", note("behind a sign-in"));
    s.pulls("seller");
    s.pulls("buyer");
}

fn unreached(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, true);
    let first = s.sends("buyer", note("nobody has set up"));
    s.host("seller", SELLER, true);
    let me = s.at("seller").me.clone();
    s.again("buyer", &first, Some(&me));
    s.at("seller").set.borrow_mut().on = false;
    s.passes("seller", 60);
    s.go.publish(s.at("seller"), true);
    s.sends("buyer", note("the seller has turned it off"));
    s.at("seller").set.borrow_mut().on = true;
    s.passes("seller", 60);
    s.go.publish(s.at("seller"), true);
    s.directory(Some(DOWN));
    let blind = s.sends("buyer", note("the directory does not answer"));
    s.directory(None);
    s.again("buyer", &blind, None);
    let other = [0x55u8; 32];
    let pk = eravon_casepost::event::xonly(&other).expect("a key");
    let sig = keys::Raw(SELLER).sign("", &key::statement(&me, &pk)).expect("signed");
    let e = key::signed(&me, &other, &sig, true, NOW).expect("a second binding");
    let took = s.go.post(&s.dir, &e);
    s.say("a second binding", Value::Bool(took));
    s.sends("buyer", note("the seller has two keys"));
}

fn refused(s: &mut Stage<'_>) {
    for (n, k) in [("buyer", BUYER), ("seller", SELLER), ("judge", JUDGE)] {
        s.host(n, k, true);
    }
    let to = |s: &Stage<'_>, v: Vec<String>| *s.refuse_to.lock().unwrap_or_else(|p| p.into_inner()) = v;
    to(s, vec![signs(&SELLER)]);
    let id = s.sends("buyer", note("the inbox takes nothing now"));
    to(s, Vec::new());
    s.again("buyer", &id, None);
    s.pulls("seller");
}

fn hung_up(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, true);
    s.host("seller", SELLER, true);
    s.sends("buyer", note("the line drops before an answer"));
}

fn one_file(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, true);
    s.host("seller", SELLER, true);
    let id = s.sends("buyer", Entry::note("all", "", Some(("a.txt".into(), b"seven bytes and more".to_vec()))));
    s.pulls("seller");
    s.fetches("seller", &id);
    s.pulls("buyer");
}

fn judged_later(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, true);
    s.host("seller", SELLER, true);
    s.sends("seller", note("sent while the buyer's node is down"));
    s.at("buyer").unread.set(true);
    s.pulls("buyer");
    s.at("buyer").unread.set(false);
    s.pulls("buyer");
    let id = s.enters("buyer", note("waits for the chain"));
    s.at("buyer").fresh.set(false);
    s.goes("buyer", &id);
    let asked = s.at("buyer").asked.borrow().iter().filter(|w| matches!(w, Want::Current(_))).count();
    s.say("asked", Value::n(asked as u64));
    s.at("buyer").fresh.set(true);
    s.pulls("buyer");
}

fn rotated(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, true);
    s.host("seller", SELLER, true);
    s.sends("buyer", note("to the key before"));
    let after = Reading { current: vec![(keys::address(&SELLER), keys::address(&SELLER2))], ..sample().1 };
    *s.at("buyer").reading.borrow_mut() = after.clone();
    s.host("after", SELLER2, true);
    let h = s.at("after");
    *h.reading.borrow_mut() = after;
    *h.formers.borrow_mut() = vec![SELLER];
    s.sends("buyer", note("to the key now"));
    s.pulls("after");
    s.passes("after", 3_600);
    s.pulls("after");
    s.sends("after", note("from the key now"));
    s.pulls("buyer");
}

fn closed(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, true);
    s.host("seller", SELLER, true);
    for on in [false, true] {
        let r = s.go.receiving(s.at("seller"), &s.cref(), on).map(|x| x.told.out());
        s.say("seller switches", told(r));
        s.pulls("buyer");
        s.sends("buyer", note(if on { "open again" } else { "while closed" }));
        s.pulls("seller");
    }
}

struct Lodged {
    reading: Reading,
    judge: [u8; 32],
    committed: bool,
}

impl Outbox for Lodged {
    fn phase(&self, _owner: &str, _s: &Staged) -> Known<u64> {
        Known::Is(3)
    }

    fn committed(&self, _owner: &str, _s: &Staged, _mine: &[String]) -> Known<bool> {
        Known::Is(self.committed)
    }

    fn reading(&self, _owner: &str, _s: &Staged) -> Known<(Members, String)> {
        Known::Is((self.reading.members().expect("members"), keys::address(&self.judge)))
    }

    fn originals(&self, _s: &Staged) -> Option<Vec<File>> {
        Some(vec![("photo.txt".into(), "text/plain".into(), b"what was sent".to_vec())])
    }

    fn seal(&self, _owner: &str, _s: &Staged, files: &[File], judge: &str) -> Sealed {
        Sealed::Parts(files.iter().map(|(n, _, b)| (format!("{n}.sealed"), [judge.as_bytes(), b].concat())).collect())
    }

    fn mine(&self, owner: &str) -> Vec<String> {
        vec![owner.to_string()]
    }
}

fn evidence(s: &mut Stage<'_>) {
    for (n, k) in [("buyer", BUYER), ("judge", JUDGE), ("next", JUDGE2)] {
        s.host(n, k, true);
    }
    let case = sample().0;
    let files = vec![("photo.txt".to_string(), "text/plain".to_string(), b"what was sent".to_vec())];
    let h = s.at("buyer");
    outbox::stage(h, &h.me, &case.venue, case.chain, &case.case_id, b"{\"files\":[]}", &Origins::default(), &files, None, outbox::FROM_EVIDENCE, NOW).expect("staged");
    let tick = |s: &mut Stage<'_>, ob: &Lodged| {
        let r = s.go.pull(s.at("buyer"), Some(ob));
        s.pulled("buyer", r);
        let h = s.at("buyer");
        let rows = outbox::list(h, &h.me).expect("the outbox").iter().map(|x| Value::Str(format!("{} {} {}", x.state, x.why, x.judge))).collect();
        s.say("the outbox", Value::Arr(rows));
    };
    let mut ob = Lodged { reading: sample().1, judge: JUDGE, committed: false };
    tick(s, &ob);
    ob.committed = true;
    tick(s, &ob);
    s.pulls("judge");
    let h = s.at("judge");
    let got = post::book_of(h, &h.me, &s.cref()).expect("the judge's book").entries.into_iter().find(|e| letter::read(&e.letter).is_some_and(|l| l.kind == Type::Evidence)).expect("the evidence");
    assert!(matches!(got.line, Line::Party(_)));
    let r = s.go.receipt(s.at("judge"), &s.cref(), &got);
    s.say("judge receipts", Value::Str(r.unwrap_or_else(|(n, d)| format!("{n}: {d}"))));
    tick(s, &ob);
    let a = keys::address;
    ob.reading = Reading { seats: vec![SeatRead { judge: a(&JUDGE), state: member::RESIGNED, accepted: 1 }, SeatRead { judge: a(&JUDGE2), state: member::SEATED, accepted: 1 }], ..sample().1 };
    ob.judge = JUDGE2;
    tick(s, &ob);
    *s.at("next").reading.borrow_mut() = ob.reading.clone();
    s.pulls("next");
}

fn live(s: &mut Stage<'_>) {
    s.host("buyer", BUYER, true);
    s.host("seller", SELLER, true);
    s.sends("buyer", note("stored before the line opens"));
    let kept = s.go.listen(s.at("seller"), &s.inbox);
    s.say("heard", Value::n(kept as u64));
    s.pulls("seller");
}

pub fn read(text: &str) -> (Reel, Value) {
    let v = json::parse(text.as_bytes()).expect("a frozen scene reads");
    (Reel::of(&v).expect("its reel"), v)
}
