#[path = "../../../crates/eravon-casepost-stand/tests/scene/mod.rs"]
mod scene;

use eravon_casepost::host::Set;
use eravon_casepost::member::Members;
use eravon_casepost::net::Desk as Real;
use eravon_casepost::host::InTurn;
use eravon_casepost::post::{self, CaseRef, Entry};
use eravon_casepost::wire::{now, Line as _, Stop, Wire as _};
use eravon_evidence_case::seal::{pick_of_input, Pick, SEALED_SUFFIX};
use eravon_shipto::{Address, Label, Tongue};
use eravon_web_post::desk::{Case, Desk, Paper, Slot};
use eravon_web_post::keys::Held;
use eravon_web_post::ship::{marks_bytes, Bought, Marks, Says, ORDER_HEAD};
use eravon_web_post::{Ask, Came, Change, Chest, Keep, What};
use scene::stand::keys::address;
use scene::{ids, sample, Mem, Scene, BUYER, JUDGE, NOW, SELLER};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

struct Plain;

impl Chest for Plain {
    fn shut(&self, name: &str, plain: &[u8]) -> Option<Vec<u8>> {
        Some([name.as_bytes(), &[0], &plain.iter().map(|b| b ^ 0x5a).collect::<Vec<u8>>()].concat())
    }

    fn open(&self, name: &str, shut: &[u8]) -> Option<Vec<u8>> {
        Some(shut.strip_prefix(name.as_bytes())?.strip_prefix(&[0])?.iter().map(|b| b ^ 0x5a).collect())
    }
}

struct English;

impl Says for English {
    fn tongue(&self) -> Tongue {
        Tongue::En
    }

    fn label(&self, l: Label) -> String {
        format!("{l:?}")
    }

    fn head(&self, _again: bool) -> String {
        "Shipping address".into()
    }

    fn before(&self, _of: eravon_casepost::hidden::Of) -> eravon_casepost::hidden::Before {
        Default::default()
    }
}

struct Browser {
    kept: BTreeMap<String, Vec<u8>>,
    stores: bool,
    lines: BTreeMap<u64, eravon_casepost::net::DeskLine>,
    said: Vec<String>,
    dropped: Vec<u64>,
    at_ms: u64,
    most: usize,
    chain: RefCell<Option<(eravon_casepost::letter::Case, Case)>>,
    reads: usize,
}

impl Browser {
    fn new() -> Browser {
        Browser { kept: BTreeMap::new(), stores: true, lines: BTreeMap::new(), said: Vec::new(), dropped: Vec::new(), at_ms: NOW * 1000, most: 0, chain: RefCell::default(), reads: 0 }
    }

    fn does(&mut self, d: &Desk, a: Ask) {
        let w = Real(&InTurn);
        let of = |hs: &[(&'static str, String)], k: &str| hs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()).unwrap_or_default();
        let went = |r: Result<eravon_casepost::wire::Reply, String>| match r {
            Ok(r) => d.air.answer(a.ticket, Came::Whole, r.status, if (200..300).contains(&r.status) { r.body } else { r.reason.into_bytes() }),
            Err(_) => d.air.answer(a.ticket, Came::Broke, 0, Vec::new()),
        };
        match a.what {
            What::Purse { .. } => unreachable!("no wallet is asked here"),
            What::Open { url, within_ms } => match now(w.open(&url, Duration::from_millis(within_ms))) {
                Ok(l) => {
                    self.lines.insert(a.ticket, l);
                    self.most = self.most.max(self.lines.len());
                    d.air.answer(a.ticket, Came::Whole, 0, Vec::new());
                }
                Err(_) => d.air.answer(a.ticket, Came::Broke, 0, Vec::new()),
            },
            What::Say { line, text } => {
                self.said.push(text.clone());
                if let Some(l) = self.lines.get_mut(&line) {
                    let _ = now(l.send(&text));
                }
            }
            What::Put { url, headers, body, within_ms } => went(now(w.put(&url, &of(&headers, "Authorization"), &of(&headers, "X-SHA-256"), &body, Duration::from_millis(within_ms)))),
            What::Get { url, headers, most, idle_ms } => {
                let auth = of(&headers, "Authorization");
                went(now(w.get(&url, Some(auth.as_str()).filter(|a| !a.is_empty()), most, Duration::from_millis(idle_ms))));
            }
            What::Head { .. } | What::Post { .. } => d.air.answer(a.ticket, Came::Broke, 0, Vec::new()),
        }
    }

    fn says(&self, d: &Desk, c: &eravon_casepost::letter::Case, read: Case) {
        *self.chain.borrow_mut() = Some((c.clone(), read));
        self.read(d);
    }

    fn read(&self, d: &Desk) {
        if let Some((c, read)) = &*self.chain.borrow() {
            let at = d.house.begins(self.at_ms);
            d.house.case_read(c, read.clone(), at);
            d.house.key_read(&address(&BUYER), c.chain, &address(&BUYER), 1, at);
            d.house.tried(c.chain, at);
        }
    }

    fn turn(&mut self, d: &mut Desk) {
        self.at_ms += 5;
        if self.chain.borrow().is_some() && !d.house.needs().is_empty() {
            self.reads += 1;
            self.read(d);
        }
        let b = d.beat(self.at_ms, true);
        if let Some(changes) = b.save {
            if self.stores {
                self.stored(changes);
            }
            d.house.keep.landed(self.stores);
        }
        for a in b.asks {
            self.does(d, a);
        }
        for l in b.drops {
            self.dropped.push(l);
            if let Some(l) = self.lines.remove(&l) {
                l.close();
            }
        }
        for (id, l) in &mut self.lines {
            loop {
                match now(l.recv(Duration::from_millis(1))) {
                    Ok(Some(t)) => d.air.heard(*id, t.into_bytes()),
                    Ok(None) => break,
                    Err(Stop::Closed | Stop::Broke(_)) => {
                        d.air.hung_up(*id);
                        break;
                    }
                }
            }
        }
    }

    fn stored(&mut self, changes: Vec<Change>) {
        for (k, v) in changes {
            match v {
                Some(b) => self.kept.insert(k, b),
                None => self.kept.remove(&k),
            };
        }
    }

    fn until(&mut self, d: &mut Desk, what: &str, done: impl Fn(&Desk, &Browser) -> bool) {
        for _ in 0..3_000 {
            self.turn(d);
            if done(d, self) {
                return;
            }
        }
        panic!("{what}: {:?}", d.house.books().iter().map(|b| (b.entries.len(), b.out.clone())).collect::<Vec<_>>());
    }

    fn got<T>(&mut self, d: &mut Desk, s: &Slot<T>) -> T {
        self.until(d, "a step ends", |_, _| s.borrow().is_some());
        s.borrow_mut().take().expect("its answer")
    }
}

fn members() -> Members {
    sample().1.members().expect("members")
}

fn case(phase: u64) -> Case {
    Case { title: "order".into(), members: members(), phase, judge: address(&JUDGE), block: 1, opened: Some(NOW) }
}

fn sits(sc: &Scene, b: &Browser, read: bool) -> Desk {
    let keep = Rc::new(Keep::of(b.kept.iter().map(|(k, v)| (k.as_str(), v.as_slice())), Box::new(Plain)));
    let set = Set { on: true, inbox: vec![sc.st.relay.clone()], files: vec![sc.st.files.clone()] };
    let d = Desk::new(Box::new(Held::new(&address(&BUYER), BUYER)), keep, Some(set), Rc::new(English), 0);
    d.house.buys(vec![Bought { at: sc.cref(), seller: address(&SELLER), buyer: address(&BUYER) }]);
    if read {
        b.says(&d, &sc.case, case(1));
    }
    d
}

fn enters(d: &mut Desk, c: &CaseRef, words: &'static str) -> Slot<Result<String, String>> {
    let c = c.clone();
    d.start(move |h, air| async move {
        let out = post::enter(&*h, &h.me, &c, Entry::note("all", words, None)).map_err(|e| e.0)?;
        let kept = air.kept().await;
        h.poke();
        if kept { Ok(out.id) } else { Err(post::E_STORE.to_string()) }
    })
}

fn state(d: &Desk, c: &CaseRef, id: &str, who: &[u8; 32]) -> String {
    let b = post::book_of(&*d.house, &d.house.me, c).expect("the book");
    b.deliveries(id).iter().find(|r| r.address == address(who)).map(|r| r.state.clone()).unwrap_or_default()
}

fn set_up(who: &[&Mem]) {
    for h in who {
        post::publish(*h, &h.me, &h.set.borrow(), true);
    }
}

#[test]
fn a_message_the_browser_did_not_store_goes_nowhere_and_one_it_stored_goes_out() {
    let sc = Scene::new(Default::default());
    let seller = sc.host(SELLER);
    set_up(&[&seller]);
    let (mut b, c) = (Browser::new(), sc.cref());
    let mut d = sits(&sc, &b, true);
    b.until(&mut d, "the line stands", |d, _| d.house.pulled.get().is_some());
    let wraps = |b: &Browser| b.said.iter().filter(|t| t.starts_with("[\"EVENT\"") && t.contains("\"kind\":1059")).count();
    b.stores = false;
    let s = enters(&mut d, &c, "never kept");
    assert_eq!(b.got(&mut d, &s), Err(post::E_STORE.to_string()));
    for _ in 0..50 {
        b.turn(&mut d);
    }
    assert_eq!(wraps(&b), 0, "victim: one whose words went out and whose own page has no trace of them");
    assert!(d.house.books().iter().all(|b| b.entries.is_empty()), "what was not stored is not shown as kept");
    b.stores = true;
    let s = enters(&mut d, &c, "kept first");
    let id = b.got(&mut d, &s).expect("kept");
    b.until(&mut d, "it is delivered", |d, _| state(d, &c, &id, &SELLER) == post::DELIVERED);
    post::pull_all(&seller, None).expect("pulled");
    assert_eq!(ids(&seller, &c), [id]);
}

#[test]
fn a_message_waits_for_a_reading_begun_after_it_and_asks_for_one() {
    let sc = Scene::new(Default::default());
    let seller = sc.host(SELLER);
    set_up(&[&seller]);
    let (mut b, c) = (Browser::new(), sc.cref());
    let mut d = sits(&sc, &b, true);
    b.until(&mut d, "the line stands", |d, _| d.house.pulled.get().is_some());
    let read = b.chain.take();
    let begun = d.house.begins(b.at_ms);
    b.at_ms += 1_000;
    let s = enters(&mut d, &c, "after the reading began");
    let id = b.got(&mut d, &s).expect("kept");
    let (at, members) = read.clone().expect("a case");
    d.house.case_read(&at, members, begun);
    d.house.key_read(&address(&BUYER), at.chain, &address(&BUYER), 1, begun);
    d.house.tried(at.chain, begun);
    for _ in 0..50 {
        b.turn(&mut d);
    }
    assert_eq!((state(&d, &c, &id, &SELLER).as_str(), d.house.needs()), (post::SENDING, vec![at.chain]), "victim: one whose key was given up while the page was still reading, and whose words go out under it");
    b.chain.replace(read);
    b.until(&mut d, "it is delivered", |d, _| state(d, &c, &id, &SELLER) == post::DELIVERED);
    let mut rest = |b: &mut Browser| (0..100).for_each(|_| {
        d.house.poke();
        b.turn(&mut d);
    });
    rest(&mut b);
    let reads = b.reads;
    assert!((1..=2).contains(&reads), "one for the message, one for its copy that comes back: {reads}");
    rest(&mut b);
    assert_eq!(b.reads, reads, "victim: one whose nodes are asked over and over for one message");
}

#[test]
fn a_page_closed_on_its_way_out_finishes_after_it_is_opened_again_and_sends_nothing_twice() {
    let sc = Scene::new(Default::default());
    let (seller, judge) = (sc.host(SELLER), sc.host(JUDGE));
    set_up(&[&seller, &judge]);
    let (mut b, c) = (Browser::new(), sc.cref());
    let mut d = sits(&sc, &b, true).alone();
    let s = enters(&mut d, &c, "half way");
    let id = b.got(&mut d, &s).expect("kept");
    let go = id.clone();
    let at = c.clone();
    b.read(&d);
    let _sending: Slot<bool> = d.start(move |h, air| async move { post::deliver_over(&air, &*h, &h.me, &at, &go).await.is_ok() });
    b.until(&mut d, "one has it", |d, b| state(d, &c, &id, &SELLER) == post::DELIVERED && b.kept.values().count() > 0 && d.house.keep.going_out().is_none());
    assert_ne!(state(&d, &c, &id, &JUDGE), post::DELIVERED);
    let before = b.kept.clone();
    drop(d);
    b.lines.clear();
    b.kept = before;
    let mut d = sits(&sc, &b, true);
    b.until(&mut d, "the rest goes out", |d, _| state(d, &c, &id, &JUDGE) == post::DELIVERED && state(d, &c, &id, &SELLER) == post::DELIVERED);
    for h in [&seller, &judge] {
        post::pull_all(h, None).expect("pulled");
        assert_eq!(ids(h, &c), [id.clone()], "victim: a buyer who sent and closed the page");
    }
}

#[test]
fn a_locked_page_hangs_up_every_line_and_takes_nothing_that_comes_after() {
    let sc = Scene::new(Default::default());
    let seller = sc.host(SELLER);
    let (mut b, c) = (Browser::new(), sc.cref());
    let mut d = sits(&sc, &b, true);
    set_up(&[&seller]);
    b.until(&mut d, "the line stands", |d, _| d.house.pulled.get().is_some());
    let first = post::send(&seller, &seller.me, &c, "all", "while open", None).expect("sent").id;
    b.until(&mut d, "a letter is heard as it is sent", |d, _| d.house.books().iter().any(|b| b.has(&eravon_casepost::hexs::fixed::<32>(&first).expect("an id"))));
    let (house, air) = (d.house.clone(), d.air.clone());
    let open: Vec<u64> = b.lines.keys().copied().collect();
    assert!(!open.is_empty());
    let (drops, _) = d.hang_up();
    assert!(open.iter().all(|l| drops.contains(l)), "victim: one who locked the page and left the seat: {open:?} {drops:?}");
    for l in open {
        air.heard(l, b"[\"EVENT\",\"s1\",{}]".to_vec());
    }
    assert_eq!(house.books().iter().map(|b| b.entries.len()).sum::<usize>(), 1);
}

#[test]
fn a_page_that_starts_over_gets_what_was_said_since_the_order_opened() {
    let sc = Scene::new(Default::default());
    let (old, seller, c) = (sc.host(BUYER), sc.host(SELLER), sc.cref());
    set_up(&[&old, &seller]);
    let sent: Vec<String> = (0..8u64).map(|i| {
        let h = if i % 2 == 0 { &old } else { &seller };
        h.now.set(NOW + i * 4 * 86_400);
        post::send(h, &h.me, &c, "all", &format!("line {i}"), None).expect("sent").id
    }).collect();
    let mut b = Browser::new();
    b.at_ms = (NOW + 40 * 86_400) * 1000;
    let mut d = sits(&sc, &b, true);
    b.until(&mut d, "every letter since then", |d, _| post::book_of(&*d.house, &d.house.me, &c).is_ok_and(|b| b.entries.iter().map(|e| e.letter.id_hex()).collect::<Vec<_>>() == sent));
}

fn home() -> Address {
    Address { label: "Home".into(), name: "Lin".into(), country: "GB".into(), dial: "44".into(), phone: "7700 900123".into(), city: "London".into(), line1: "1 Example Street".into(), postcode: "SW1A 1AA".into(), ..Address::default() }
}

fn addresses(h: &Mem, c: &CaseRef) -> Vec<String> {
    post::book_of(h, &h.me, c).expect("the book").entries.iter().filter_map(|e| eravon_shipto::read(&e.letter.content)).map(|s| s.line1).collect()
}

#[test]
fn an_address_goes_by_itself_once_after_a_judge_accepted_and_not_again_on_a_page_that_starts_over() {
    let sc = Scene::new(Default::default());
    let (seller, judge) = (sc.host(SELLER), sc.host(JUDGE));
    set_up(&[&seller, &judge]);
    let (mut b, c) = (Browser::new(), sc.cref());
    let marks = Marks { asked: true, auto: true, letter: None };
    let mut d = sits(&sc, &b, true);
    let mut waits = sample().1;
    waits.seats[0].accepted = 0;
    let unaccepted = Case { members: waits.members().expect("members"), ..case(1) };
    b.says(&d, &sc.case, unaccepted);
    d.house.ship_add("a1", home(), true).expect("kept");
    d.house.ship_auto(true);
    d.house.keep.set(vec![(format!("{ORDER_HEAD}{}", sc.case.case_id), Some(marks_bytes(&marks)))]);
    d.house.poke();
    for _ in 0..200 {
        b.turn(&mut d);
    }
    post::pull_all(&seller, None).expect("pulled");
    assert!(addresses(&seller, &c).is_empty(), "victim: a buyer whose address goes to a seller no judge has yet answered for");
    b.says(&d, &sc.case, case(1));
    let one = |d: &Desk| d.house.ship_marks(&sc.case).and_then(|m| m.letter).is_some_and(|id| state(d, &c, &id, &SELLER) == post::DELIVERED);
    b.until(&mut d, "it goes by itself", |d, _| one(d));
    for _ in 0..100 {
        d.house.poke();
        b.turn(&mut d);
    }
    let mut over = Browser::new();
    let mut d = sits(&sc, &over, true);
    d.house.ship_add("a1", home(), true).expect("kept");
    d.house.ship_auto(true);
    d.house.keep.set(vec![(format!("{ORDER_HEAD}{}", sc.case.case_id), Some(marks_bytes(&marks)))]);
    over.until(&mut d, "its own letter comes back", |d, _| d.house.ship_last(&c).is_ok_and(|l| l.is_some()));
    for _ in 0..100 {
        d.house.poke();
        over.turn(&mut d);
    }
    post::pull_all(&seller, None).expect("pulled");
    assert_eq!(addresses(&seller, &c), ["1 Example Street"], "victim: a seller who gets two addresses and does not know which to use");
    post::pull_all(&judge, None).expect("pulled");
    assert!(addresses(&judge, &c).is_empty(), "victim: a buyer whose street the judge reads");
}

#[test]
fn evidence_stays_until_its_record_is_on_the_chain() {
    let sc = Scene::new(Default::default());
    let judge = sc.host(JUDGE);
    set_up(&[&judge]);
    let mut b = Browser::new();
    let mut d = sits(&sc, &b, true);
    b.says(&d, &sc.case, case(4));
    let files = vec![("photo.png".to_string(), "image/png".to_string(), vec![7u8; 900])];
    eravon_casepost::outbox::stage(&*d.house, &d.house.me, &sc.case.venue, sc.case.chain, &sc.case.case_id, b"{}", &Default::default(), &files, None, eravon_casepost::outbox::FROM_EVIDENCE, NOW).expect("staged");
    for _ in 0..200 {
        d.house.poke();
        b.turn(&mut d);
    }
    let kept = eravon_casepost::outbox::list(&*d.house, &d.house.me).expect("listed");
    assert!(kept.len() == 1 && kept[0].plain == files && kept[0].letter.is_empty(), "victim: a party whose originals are gone before the judge has them: {:?}", kept[0].state);
    assert!(b.kept.keys().any(|k| k.starts_with("outbox/")));
}

fn one(recipient: &str) -> Pick {
    use galeed::json::{self, Value};
    let mut k = [0u8; 32];
    k[31] = 1;
    let key = galeed::cryptox::Privkey::from_bytes(&k).expect("a key");
    let judge = galeed::hexform::encode(&key.address());
    let entry = |seq: u64, prev: Option<&str>, kind: &str, body: &str| {
        let mut six = vec![
            ("body".to_string(), json::read(body.as_bytes()).expect("a body")),
            ("entryType".to_string(), Value::Str(kind.into())),
            ("judge".to_string(), Value::Str(judge.clone())),
            ("prev".to_string(), prev.map_or(Value::Null, |p| Value::Str(p.into()))),
            ("seq".to_string(), Value::Int(seq)),
            ("spec".to_string(), Value::Str(galeed::LAW.into())),
        ];
        let signed = galeed::sign::sign_as(&key, &json::canonical(&Value::Obj(six.clone())).expect("canonical"), galeed::literals::SEAT_JUDGE, galeed::LAW).expect("signed");
        six.push(("sig".to_string(), Value::Str(galeed::hexform::encode(&signed.sig))));
        json::canonical(&Value::Obj(six)).expect("canonical")
    };
    let id = |b: &[u8]| galeed::hexform::encode(&galeed::cryptox::sha256(b));
    let g = entry(0, None, "genesis", r#"{"statement_md":""}"#);
    let b1 = entry(1, Some(&id(&g)), "keybinding", &format!(r#"{{"effective":1,"recipient":"{recipient}"}}"#));
    let rec = |n: u64, b: &[u8]| format!(r#"{{"chainId":1,"blockNumber":{n},"blockTimestamp":{n},"tx":"0x{n:064x}","sender":"{judge}","hash":"{}","verdict":"counted","entry":"{}"}}"#, id(b), galeed::hexform::encode(b));
    let text = format!(r#"{{"root":"{judge}","anchors":[{},{}],"basis":{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":100,"registries":[],"senders":["{judge}"]}}]}}}}"#, rec(1, &g), rec(2, &b1));
    let p = pick_of_input(text.as_bytes());
    assert!(matches!(p, Pick::One(_)), "{p:?}");
    p
}

#[test]
fn evidence_on_the_chain_is_sealed_for_the_judge_and_handed_to_him_while_the_originals_stay() {
    let sc = Scene::new(Default::default());
    let judge = sc.host(JUDGE);
    set_up(&[&judge]);
    let mut b = Browser::new();
    let mut d = sits(&sc, &b, true);
    b.says(&d, &sc.case, case(3));
    let files = vec![("photo.png".to_string(), "application/octet-stream".to_string(), vec![7u8; 900])];
    let (h, out) = (d.house.clone(), eravon_casepost::outbox::stage(&*d.house, &d.house.me, &sc.case.venue, sc.case.chain, &sc.case.case_id, b"{}", &Default::default(), &[], None, eravon_casepost::outbox::FROM_EVIDENCE, NOW).expect("staged"));
    h.keeps_paper(&out.id, &Paper { manifest: b"{}".to_vec(), files: files.clone() });
    for _ in 0..50 {
        b.turn(&mut d);
    }
    assert!(h.pick_wanted().is_none(), "nothing is done for a judge before the chain has the list");
    h.lodges(&sc.case.venue, [out.manifest.clone()]);
    b.until(&mut d, "his key is asked for", |d, _| d.house.pick_wanted().is_some());
    let opens = galeed::cryptox::AgeIdentity::generate();
    let (chain, who) = h.pick_wanted().expect("a judge");
    assert_eq!((chain, who.as_str()), (sc.case.chain, address(&JUDGE).as_str()));
    h.pick_read(chain, &who, Ok(one(&opens.recipient())));
    let now = |d: &Desk| eravon_casepost::outbox::list(&*d.house, &d.house.me).expect("listed").remove(0);
    b.until(&mut d, "it is delivered", |d, _| now(d).state == eravon_casepost::outbox::DELIVERED);
    let sent = now(&d);
    let shut = sent.sealed.iter().find(|(n, _)| *n == format!("photo.png{SEALED_SUFFIX}")).expect("the file, sealed");
    assert_eq!(galeed_evidence::decrypt(&opens, &shut.1), Some(files[0].2.clone()), "victim: a judge who cannot open what a buyer gave him");
    assert_eq!(h.paper(&sent.id).map(|p| p.files), Some(files), "the buyer's own copies stay, for another judge");
    post::pull_all(&judge, None).expect("pulled");
    assert_eq!(post::books(&judge, &judge.me).expect("books").iter().flat_map(|b| b.entries.iter()).count(), 1, "it reached him");
}
