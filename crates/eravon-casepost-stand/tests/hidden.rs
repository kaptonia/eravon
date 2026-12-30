mod scene;

use eravon_casepost::book::{self, Me, Unwrapped};
use eravon_casepost::event::Event;
use eravon_casepost::hidden::{self, Before, Hide, Of, Pairs};
use eravon_casepost::host::InTurn;
use eravon_casepost::letter::{self, Type};
use eravon_casepost::member::{self, Reading, SeatRead};
use eravon_casepost::post::{self, CaseRef, Entry};
use eravon_casepost::{hexs, refuse, transcript};
use scene::{forget_cards, ids, stand, stations, Mem, Scene, BUYER, JUDGE, JUDGE2, NOW, SELLER, SELLER2};

const ADDRESS: &str = "收货地址 Shipping address\n收货人 Name: 林小满";

fn hide(of: Of) -> Option<Hide> {
    Some(Hide { of, before: Before::default() })
}

fn address() -> Entry {
    Entry::note("all", ADDRESS, None).hidden(hide(Of::Address))
}

fn set_up(who: &[&Mem]) {
    for h in who {
        post::publish(*h, &h.me, &h.set.borrow(), true);
    }
}

fn in_wraps(sc: &Scene, h: &Mem) -> Vec<Event> {
    let me = Me::of(h, &h.me).expect("a messaging key");
    let got = book::pull(&[me.comm], &[sc.st.relay.clone()], &|_| 0, NOW);
    got.wraps.iter().filter_map(|w| match book::unwrap(w, &[me.comm]) {
        Unwrapped::Letter { letter, .. } => Some(letter.event),
        Unwrapped::Drop(_) => None,
    }).collect()
}

fn told_the_judge(sc: &Scene, judge: &Mem, id: &str, content: &str) -> Vec<Type> {
    let all = in_wraps(sc, judge);
    for e in &all {
        assert_ne!(e.id_hex(), id, "victim: a buyer who hid an address and whose judge holds a wrap of it");
        assert!(!e.wire().contains(id), "victim: a buyer whose short address the judge finds by trying words against its number: {}", e.wire());
        assert!(!e.content.contains(content), "victim: a buyer whose hidden words the judge reads");
    }
    all.iter().filter_map(letter::read).map(|l| l.kind).collect()
}

fn state(o: &post::Out, seat: &str) -> String {
    o.to.iter().find(|d| d.seat == seat).map(|d| d.state.clone()).unwrap_or_default()
}

fn swapped(sc: &Scene) -> Reading {
    let a = stand::keys::address;
    Reading { seats: vec![SeatRead { judge: a(&JUDGE), state: member::RESIGNED, accepted: 1 }, SeatRead { judge: a(&JUDGE2), state: member::SEATED, accepted: 1 }], ..sc.reading.clone() }
}

#[test]
fn no_wrap_of_a_hidden_letter_goes_to_a_judge_on_the_first_try_the_later_one_the_resend_or_after_the_seat_changed() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller, judge, next) = (sc.host(BUYER), sc.host(SELLER), sc.host(JUDGE), sc.host(JUDGE2));
    set_up(&[&buyer, &seller, &judge, &next]);
    let c = sc.cref();
    let mut sent: Vec<String> = Vec::new();

    let e = post::enter(&buyer, &buyer.me, &c, address()).expect("entered");
    let first = post::deliver(&buyer, &buyer.me, &c, &e.id, &InTurn).expect("sent").out();
    assert_eq!((state(&first, "seller").as_str(), state(&first, "judge").as_str()), (post::DELIVERED, post::DELIVERED), "{:?}", first.to);
    sent.push(e.id);

    let e = post::enter(&buyer, &buyer.me, &c, address()).expect("entered");
    assert_eq!(post::resume(&buyer, &buyer.me, &InTurn), 1, "one message goes on after a restart");
    let b = post::book_of(&buyer, &buyer.me, &c).expect("the book");
    assert!(b.told(&e.id).iter().all(post::Delivery::done), "both halves went: {:?}", b.told(&e.id));
    assert_eq!(post::resume(&buyer, &buyer.me, &InTurn), 0, "nothing is left to go on with");
    sent.push(e.id);

    forget_cards(&buyer);
    stations(&sc, "ws://127.0.0.1:9");
    let e = post::enter(&buyer, &buyer.me, &c, address()).expect("entered with no station");
    let down = post::deliver(&buyer, &buyer.me, &c, &e.id, &InTurn).expect("tried").out();
    assert_eq!((state(&down, "seller").as_str(), state(&down, "judge").as_str()), (post::FAILED, post::WAITING), "{:?}", down.to);
    stations(&sc, &sc.st.relay);
    let again = post::resend(&buyer, &buyer.me, &c, &e.id, None, &InTurn).expect("resent").out();
    assert_eq!((state(&again, "seller").as_str(), state(&again, "judge").as_str()), (post::DELIVERED, post::DELIVERED), "{:?}", again.to);
    sent.push(e.id);

    forget_cards(&buyer);
    stations(&sc, "ws://127.0.0.1:9");
    let e = post::enter(&buyer, &buyer.me, &c, address()).expect("entered");
    post::deliver(&buyer, &buyer.me, &c, &e.id, &InTurn).expect("tried");
    stations(&sc, &sc.st.relay);
    *buyer.reading.borrow_mut() = swapped(&sc);
    let moved = post::resend(&buyer, &buyer.me, &c, &e.id, None, &InTurn).expect("resent").out();
    let jr = moved.to.iter().find(|d| d.seat == "judge").expect("the judge's row");
    assert_eq!((state(&moved, "seller").as_str(), jr.state.as_str(), jr.why.as_deref()), (post::DELIVERED, post::STOPPED, Some(post::WHY_JUDGE_CHANGED)), "{:?}", moved.to);
    sent.push(e.id);

    post::pull_all(&seller, None).expect("the seller pulls");
    let kept = ids(&seller, &c);
    for id in &sent {
        assert!(kept.contains(id), "victim: a seller who has no address to send to");
        told_the_judge(&sc, &judge, id, "林小满");
        told_the_judge(&sc, &next, id, "林小满");
    }
    post::pull_all(&judge, None).expect("the judge pulls");
    let jb = post::book_of(&judge, &judge.me, &c).expect("the judge's book");
    assert_eq!(jb.entries.len(), 3, "one stand-in for each that went while the seat was his");
    assert!(jb.entries.iter().all(|e| hidden::read(&e.letter.content).is_some_and(|m| m.of == Of::Address)));
    assert!(in_wraps(&sc, &next).is_empty(), "victim: one misled by a stand-in written after the fact for a judge who came later");
}

#[test]
fn the_judge_learns_nothing_until_the_other_party_has_it() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller, judge) = (sc.host(BUYER), sc.host(SELLER), sc.host(JUDGE));
    set_up(&[&buyer, &judge]);
    let c = sc.cref();
    let e = post::enter(&buyer, &buyer.me, &c, address()).expect("entered");
    assert_eq!((state(&e, "seller").as_str(), state(&e, "judge").as_str()), (post::SENDING, post::WAITING), "said at once: the judge is told later");
    let out = post::deliver(&buyer, &buyer.me, &c, &e.id, &InTurn).expect("tried").out();
    assert_eq!((state(&out, "seller").as_str(), state(&out, "judge").as_str()), (post::NONE, post::WAITING), "{:?}", out.to);
    assert!(in_wraps(&sc, &judge).is_empty(), "victim: a seller the judge takes to have been told what never reached him");

    let asked = buyer.asked.borrow().len();
    buyer.fresh.set(false);
    for _ in 0..3 {
        assert_eq!(post::resume(&buyer, &buyer.me, &InTurn), 0);
    }
    assert_eq!(buyer.asked.borrow().len(), asked, "victim: a buyer whose machine asks the chain every round for a seller who never sets up");
    buyer.fresh.set(true);
    let only_judge = post::resend(&buyer, &buyer.me, &c, &e.id, Some(&judge.me), &InTurn).expect("asked again for the judge alone").out();
    assert_eq!(state(&only_judge, "judge"), post::WAITING, "still waiting: {:?}", only_judge.to);
    assert!(in_wraps(&sc, &judge).is_empty());

    set_up(&[&seller]);
    let back = post::resend(&buyer, &buyer.me, &c, &e.id, Some(&seller.me), &InTurn).expect("resent").out();
    assert_eq!((state(&back, "seller").as_str(), state(&back, "judge").as_str()), (post::DELIVERED, post::DELIVERED), "{:?}", back.to);
    assert_eq!(told_the_judge(&sc, &judge, &e.id, "林小满"), [Type::Note]);
}

#[test]
fn a_hidden_file_reaches_only_the_other_party_and_its_receipt_names_nothing_to_the_judge() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller, judge) = (sc.host(BUYER), sc.host(SELLER), sc.host(JUDGE));
    set_up(&[&buyer, &seller, &judge]);
    let c = sc.cref();
    let bytes = b"%PDF the goods".to_vec();
    let e = post::enter(&seller, &seller.me, &c, Entry::note("all", "", Some(("交付.pdf".into(), bytes.clone()))).hidden(hide(Of::File))).expect("entered");
    let out = post::deliver(&seller, &seller.me, &c, &e.id, &InTurn).expect("sent").out();
    assert!(out.reached() && state(&out, "judge") == post::DELIVERED, "{:?}", out.to);
    post::pull_all(&buyer, None).expect("the buyer pulls");
    let (stored, got) = post::fetch_file(&buyer, &buyer.me, &c, &e.id).expect("the buyer opens the file");
    assert_eq!(got.plain, bytes);
    assert_eq!(post::fetched(&buyer, &buyer.me, &c, &stored, &got, "/tmp/x").expect("receipted"), "sent");
    post::pull_all(&seller, None).expect("the seller pulls the receipt");
    let b = post::book_of(&seller, &seller.me, &c).expect("the book");
    assert_eq!(b.told(&e.id).iter().find(|d| d.seat == "buyer").map(|d| d.state.as_str()), Some(post::RECEIVED));
    assert_eq!(told_the_judge(&sc, &judge, &e.id, "交付.pdf"), [Type::Note], "one stand-in and nothing else");
    let jm = Me::of(&judge, &judge.me).expect("the judge's key");
    assert!(in_wraps(&sc, &judge).iter().filter_map(letter::read).all(|l| l.blobs.is_empty()) && jm.key != [0; 32], "no name, size, place or key of the file");

    for (h, from) in [(&buyer, &seller.me), (&seller, &seller.me)] {
        let b = post::book_of(h, &h.me, &c).expect("the book");
        let p = Pairs::of(&b, &|a| [&buyer.me, &seller.me].contains(&&a.to_string()));
        assert_eq!(p.0.len(), 1);
        assert_eq!((p.0[0].content.as_deref(), &p.0[0].from), (Some(e.id.as_str()), from), "both parties see one message");
    }
}

#[test]
fn with_no_judge_who_accepted_a_hidden_message_is_refused_and_nothing_enters_the_book() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller, judge) = (sc.host(BUYER), sc.host(SELLER), sc.host(JUDGE));
    set_up(&[&buyer, &seller, &judge]);
    let c = sc.cref();
    let a = stand::keys::address;
    let seats = |v: Vec<SeatRead>| Reading { seats: v, ..sc.reading.clone() };
    let drawn = |j: &[u8; 32], state: u8| SeatRead { judge: a(j), state, accepted: 0 };
    for (what, r) in [("not drawn", seats(vec![])), ("drawn, not accepted", seats(vec![drawn(&JUDGE, member::SEATED)])), ("declined, another drawn", seats(vec![drawn(&JUDGE, member::LAPSED), drawn(&JUDGE2, member::SEATED)]))] {
        for h in [&buyer, &seller] {
            *h.reading.borrow_mut() = r.clone();
            for e in [address(), Entry::note("all", "", Some(("a.txt".into(), b"x".to_vec()))).hidden(hide(Of::File)), Entry::note("all", "y", None).hidden(hide(Of::Message))] {
                assert_eq!(post::enter(h, &h.me, &c, e).err().map(|s| s.0).as_deref(), Some(refuse::HIDDEN_NO_JUDGE), "victim: a buyer who sent an address and can never prove when: {what}");
            }
            assert!(ids(h, &c).is_empty(), "nothing is kept: {what}");
        }
    }
    assert!(in_wraps(&sc, &judge).is_empty() && in_wraps(&sc, &seller).is_empty(), "nothing went out");
    for h in [&buyer, &judge] {
        *h.reading.borrow_mut() = sc.reading.clone();
    }
    let name = |r: Result<post::Out, eravon_casepost::host::Said>| r.err().map(|s| s.0).unwrap_or_default();
    assert_eq!(name(post::enter(&buyer, &buyer.me, &c, Entry::note("judge", "x", None).hidden(hide(Of::Message)))), refuse::HIDDEN_LINE);
    assert_eq!(name(post::enter(&judge, &judge.me, &c, Entry::note("all", "x", None).hidden(hide(Of::Message)))), refuse::HIDDEN_LINE);
    assert_eq!(name(post::enter(&buyer, &buyer.me, &c, Entry::note("all", "x", None).hidden(hide(Of::File)))), post::E_ARGS, "words are not hidden as a file");
    assert!(ids(&buyer, &c).is_empty() && ids(&judge, &c).is_empty());
    assert!(post::enter(&buyer, &buyer.me, &c, address()).is_ok(), "the same address goes once a judge accepted");
}

#[test]
fn a_key_handed_over_sends_neither_half() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller, judge) = (sc.host(BUYER), sc.host(SELLER), sc.host(JUDGE));
    set_up(&[&buyer, &seller, &judge]);
    let c = sc.cref();
    let e = post::enter(&buyer, &buyer.me, &c, address()).expect("entered");
    *buyer.current.borrow_mut() = Some(stand::keys::address(&SELLER2));
    let out = post::deliver(&buyer, &buyer.me, &c, &e.id, &InTurn).expect("decided").out();
    assert!(out.handed_over(), "both halves say so: {:?}", out.to);
    assert!(in_wraps(&sc, &seller).is_empty() && in_wraps(&sc, &judge).is_empty(), "victim: a seller sent to an address signed by a key no longer the buyer's");
    let b = post::book_of(&buyer, &buyer.me, &c).expect("the book");
    assert!(b.entries.iter().all(|x| !b.sending(&x.letter.id_hex())), "nothing is left to go on with");
}

fn paper(h: &Mem, c: &CaseRef, ids: &[&str], people: &[&Mem]) -> String {
    let b = post::book_of(h, &h.me, c).expect("the book");
    let letters: Vec<Event> = ids.iter().map(|i| b.entry(i).expect("held").letter.clone()).collect();
    let keys: Vec<[u8; 32]> = letters.iter().map(|e| e.pubkey).collect();
    let people = people.iter().map(|p| transcript::Person { address: p.me.clone(), role: "party".into(), label: String::new() }).collect();
    transcript::render(&transcript::Paper { params: transcript::Params { zone_minutes: 0, made: NOW, line: "group".into(), by: h.me.clone(), people, words: vec![] }, letters, bindings: post::bindings_of(&keys, NOW) }).expect("rendered")
}

#[test]
fn either_party_hands_the_judge_the_very_letter_and_he_ties_it_to_the_stand_in_he_got() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller, judge) = (sc.host(BUYER), sc.host(SELLER), sc.host(JUDGE));
    set_up(&[&buyer, &seller, &judge]);
    let c = sc.cref();
    let go = |h: &Mem, e: Entry| {
        let id = post::enter(h, &h.me, &c, e).expect("entered").id;
        assert!(post::deliver(h, &h.me, &c, &id, &InTurn).expect("sent").out().reached());
        id
    };
    let bytes = b"%PDF the goods".to_vec();
    let said = go(&buyer, address());
    let file = go(&seller, Entry::note("all", "", Some(("a.pdf".into(), bytes.clone()))).hidden(hide(Of::File)));
    let open = go(&buyer, Entry::note("all", "不隐藏的一句", None));
    for h in [&buyer, &seller, &judge] {
        post::pull_all(h, None).expect("pulled");
    }
    let desk = stand::judge::Desk { identity: JUDGE, directory: vec![sc.st.relay.clone()], inbox: vec![sc.st.relay.clone()], files: vec![sc.st.files.clone()], now: NOW };
    let check = |r: &Reading, html: &str, files: &[Vec<u8>]| desk.check(r, html, files);
    for h in [&buyer, &seller] {
        let html = paper(h, &c, &[&said, &file, &open], &[&buyer, &seller]);
        let rows = check(&sc.reading, &html, std::slice::from_ref(&bytes)).expect("the paper verifies");
        let rows = rows.arr().expect("rows");
        let row = |id: &str| rows.iter().find(|r| r.member("id").and_then(|x| x.str()) == Some(id)).expect("the letter's row");
        let of = |id: &str| row(id).member("standIn").and_then(|s| s.member("of")).and_then(|x| x.str()).map(str::to_string);
        let flag = |id: &str, k: &str| row(id).member(k).and_then(|x| x.bool());
        assert_eq!((of(&said).as_deref(), of(&file).as_deref(), of(&open)), (Some("address"), Some("file"), None), "victim: a buyer whose true address the judge cannot tie to what was sent: {rows:?}");
        assert_eq!((flag(&file, "file"), flag(&said, "file")), (Some(true), None));
        assert_eq!((flag(&said, "hadIt"), flag(&open, "hadIt")), (Some(false), Some(true)));
        let other = check(&sc.reading, &html, &[b"another file".to_vec()]).expect("the paper verifies");
        assert_eq!(other.arr().expect("rows").iter().find(|r| r.member("id").and_then(|x| x.str()) == Some(&file)).and_then(|r| r.member("file")).and_then(|x| x.bool()), Some(false), "another file");
        let changed = html.replacen("林小满", "林大满", 1);
        assert_eq!(check(&sc.reading, &changed, &[]).err().map(|r| r.name), Some(refuse::TRANSCRIPT_CHANGED), "victim: the party a changed address is lodged against");
        let unbound = transcript::render(&transcript::Paper { bindings: Vec::new(), ..transcript::read(&html).expect("reads") }).expect("renders");
        assert_eq!(check(&sc.reading, &unbound, &[]).err().map(|r| r.name), Some(refuse::TRANSCRIPT_UNBOUND), "victim: a judge told the record was changed when only a sender's binding is missing");
    }
    let b = post::book_of(&buyer, &buyer.me, &c).expect("the book");
    let signed_again = {
        let l = &b.entry(&said).expect("held").letter;
        let me = Me::of(&buyer, &buyer.me).expect("the key");
        eravon_casepost::event::sign(&me.comm, l.created_at, l.kind, l.tags.clone(), l.content.replace("林小满", "林大满")).expect("signed")
    };
    let jb = post::book_of(&judge, &judge.me, &c).expect("the judge's book");
    let party = |a: &str| a.eq_ignore_ascii_case(&buyer.me) || a.eq_ignore_ascii_case(&seller.me);
    assert!(hidden::held(&jb, &party, &signed_again, &buyer.me).is_none(), "victim: a seller blamed over an address the buyer signed only later");
    assert!(hidden::held(&jb, &party, &b.entry(&said).expect("held").letter, &buyer.me).is_some());
    assert!(!hexs::lower(&hidden::print_of(&signed_again)).is_empty());
}

fn as_a_program(sc: &Scene, verb: &str, more: &[&str]) -> eravon_casepost::json::Value {
    let identity = hexs::lower(&JUDGE);
    let now = NOW.to_string();
    let r = std::process::Command::new(env!("CARGO_BIN_EXE_casepost-stand"))
        .args(["judge", verb, "--identity", &identity, "--directory", &sc.st.relay, "--inbox", &sc.st.relay, "--files", &sc.st.files, "--now", &now])
        .args(more)
        .output()
        .expect("the judge's program runs");
    let said = String::from_utf8_lossy(&r.stdout).trim().to_string();
    println!("JUDGE {verb}: exit {:?} {said}", r.status.code());
    eravon_casepost::json::parse(said.as_bytes()).expect("it answers in JSON")
}

#[test]
fn three_seats_with_the_judge_run_as_a_program_of_its_own() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    set_up(&[&buyer, &seller]);
    let ok = |v: &eravon_casepost::json::Value| v.member("ok").and_then(|x| x.bool());
    assert_eq!(ok(&as_a_program(&sc, "setup", &[])), Some(true));
    let c = sc.cref();
    let a = stand::keys::address;
    let dir = std::env::temp_dir().join(format!("hidden-three-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let put = |name: &str, text: &str| {
        let at = dir.join(name);
        std::fs::write(&at, text).expect("written");
        at.display().to_string()
    };
    let reading = put("reading.json", &format!(r#"{{"case":[31337,"{}","0x11"],"roles":"buyer,seller","parties":["{}","{}"],"seats":[{{"judge":"{}","state":{},"accepted":1}}]}}"#, sc.case.venue, a(&BUYER), a(&SELLER), a(&JUDGE), member::SEATED));

    let id = post::enter(&buyer, &buyer.me, &c, address()).expect("entered").id;
    assert!(post::deliver(&buyer, &buyer.me, &c, &id, &InTurn).expect("sent").out().reached());
    post::pull_all(&seller, None).expect("the seller pulls");
    let whole = post::book_of(&seller, &seller.me, &c).expect("the book").entry(&id).map(|e| e.letter.content.clone());
    println!("SELLER reads: {whole:?}");
    assert_eq!(whole.as_deref(), Some(ADDRESS));
    let seen = as_a_program(&sc, "pull", &["--reading", &reading]);
    let words = eravon_casepost::json::wire(&seen);
    assert!(ok(&seen) == Some(true) && words.contains("Hidden from the judge: address") && !words.contains("林小满") && !words.contains(&id), "victim: a buyer whose address the judge's own program holds: {words}");

    let html = paper(&seller, &c, &[&id], &[&buyer, &seller]);
    let whole = put("transcript.html", &html);
    let told = as_a_program(&sc, "check", &["--reading", &reading, "--transcript", &whole]);
    let row = told.member("answer").and_then(|x| x.arr()).and_then(|x| x.first().cloned()).expect("one letter");
    assert_eq!((row.member("standIn").and_then(|s| s.member("of")).and_then(|x| x.str()), row.member("hadIt").and_then(|x| x.bool())), (Some("address"), Some(false)));
    let changed = put("changed.html", &html.replacen("林小满", "林大满", 1));
    let no = as_a_program(&sc, "check", &["--reading", &reading, "--transcript", &changed]);
    assert_eq!((ok(&no), no.member("name").and_then(|x| x.str())), (Some(false), Some(refuse::TRANSCRIPT_CHANGED)), "victim: a party blamed over one changed character");
    let _ = std::fs::remove_dir_all(&dir);
}
