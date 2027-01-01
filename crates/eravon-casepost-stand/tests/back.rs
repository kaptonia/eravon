mod scene;

use eravon_casepost::host::{InTurn, Set};
use eravon_casepost::letter::Line;
use eravon_casepost::member::Reading;
use eravon_casepost::post::{self, Entry};
use scene::stand::tape::{Tape, Way};
use scene::stand::{keys, relay, Knobs};
use scene::{ids, Mem, Scene, BUYER, NOW, SELLER, SELLER2};

const DAY: u64 = 86_400;

fn set_up(who: &[&Mem]) {
    for h in who {
        post::publish(*h, &h.me, &h.set.borrow(), true);
    }
}

fn at(h: &Mem, t: u64) {
    h.now.set(t);
    h.clock.set(t * 1000);
}

fn spoke(sc: &Scene, n: u64) -> Vec<String> {
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    set_up(&[&buyer, &seller]);
    let c = sc.cref();
    (0..n)
        .map(|i| {
            let from = if i % 2 == 0 { &buyer } else { &seller };
            at(from, NOW + i * 2 * DAY);
            post::send(from, &from.me, &c, "all", &format!("line {i}"), None).expect("sent").id
        })
        .collect()
}

fn asks(t: &Tape) -> Vec<String> {
    t.reel().lines.into_iter().flat_map(|l| l.frames).filter(|(w, f)| *w == Way::Heard && f.starts_with("[\"REQ\"") && f.contains("[1059]")).map(|(_, f)| f).collect()
}

#[test]
fn one_who_starts_over_gets_every_letter_since_the_order_opened_in_the_order_they_were_written_and_asks_for_them_once() {
    for most in [None, Some(5)] {
        let tape = Tape::default();
        let sc = Scene::new(Knobs { most, tape: Some(tape.clone()), ..Knobs::default() });
        let sent = spoke(&sc, 20);
        let (now, c) = (NOW + 41 * DAY, sc.cref());
        let over = sc.host(BUYER);
        at(&over, now);
        set_up(&[&over]);
        post::pull_all(&over, None).expect("pulled");
        assert!(ids(&over, &c).len() < 3, "without the time the order opened, only the last days come");
        over.opened.set(Some(NOW));
        post::pull_all(&over, None).expect("pulled");
        assert_eq!(ids(&over, &c), sent, "victim: a buyer who restored on a new device and sees none of what was said before: {most:?}");
        let b = post::book_of(&over, &over.me, &c).expect("the book");
        assert!(b.entries.iter().zip(1..).all(|(e, n)| e.seq == n) && b.next == 21);
        let before = asks(&tape).len();
        assert_eq!(post::pull_all(&over, None).expect("again").kept, 0);
        let again = asks(&tape).split_off(before);
        assert!(again.len() == 1 && !again[0].contains("until"), "victim: a station asked for forty days of letters every minute: {again:?}");
    }
}

#[test]
fn a_station_that_did_not_answer_is_asked_once_it_is_back() {
    let sc = Scene::new(Knobs::default());
    let sent = spoke(&sc, 6);
    let c = sc.cref();
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).expect("a free port").port();
    let late = format!("ws://127.0.0.1:{port}");
    let over = sc.host(BUYER);
    at(&over, NOW + 41 * DAY);
    *over.set.borrow_mut() = Set { on: true, inbox: vec![sc.st.relay.clone(), late.clone()], files: vec![sc.st.files.clone()] };
    set_up(&[&over]);
    over.opened.set(Some(NOW));
    post::pull_all(&over, None).expect("pulled");
    assert_eq!(ids(&over, &c), sent);
    let from = |url: &str| post::mine_of(&over, &over.me).asked_from(url);
    assert_eq!((from(&sc.st.relay), from(&late)), (NOW, NOW + 41 * DAY), "victim: one whose letters stand only at the station that was down that minute");
    relay::start(&Knobs { at: Some(port), ..Knobs::default() }).expect("it is back");
    eravon_casepost::resting::answered(&late);
    post::pull_all(&over, None).expect("pulled");
    assert_eq!(from(&late), NOW);
}

#[test]
fn after_the_key_changed_an_old_letter_to_the_key_before_takes_its_place_and_is_seen_as_new() {
    for unread_first in [false, true] {
        let sc = Scene::new(Knobs::default());
        let (buyer, seller, c) = (sc.host(BUYER), sc.host(SELLER), sc.cref());
        set_up(&[&buyer, &seller]);
        let say = |t: u64, text: &str| {
            at(&buyer, t);
            post::send(&buyer, &buyer.me, &c, "all", text, None).expect("sent").id
        };
        let first = say(NOW + DAY, "the first");
        at(&seller, NOW + 2 * DAY);
        post::pull_all(&seller, None).expect("pulled");
        let missed = say(NOW + 5 * DAY, "where to ship");
        let moved: Vec<_> = seller.kept.borrow().iter().filter(|((_, _, n), _)| n != post::SELF_ID).map(|((_, s, i), r)| ((keys::address(&SELLER2), s.clone(), i.clone()), r.clone())).collect();
        let rotated = sc.host(SELLER2);
        rotated.kept.borrow_mut().extend(moved);
        let after = Reading { current: vec![(keys::address(&SELLER), keys::address(&SELLER2))], ..sc.reading.clone() };
        *buyer.reading.borrow_mut() = after.clone();
        *rotated.reading.borrow_mut() = after;
        *rotated.formers.borrow_mut() = vec![SELLER];
        at(&rotated, NOW + 40 * DAY);
        set_up(&[&rotated]);
        let last = say(NOW + 40 * DAY, "the last");
        post::pull_all(&rotated, None).expect("pulled");
        post::mark_read(&rotated, &rotated.me, &c, &Line::Group, None).expect("read");
        assert_eq!(ids(&rotated, &c), [first.clone(), last.clone()]);
        rotated.opened.set(Some(NOW));
        rotated.fresh.set(!unread_first);
        post::pull_all(&rotated, None).expect("pulled");
        if unread_first {
            assert!(!ids(&rotated, &c).contains(&missed) && post::mine_of(&rotated, &rotated.me).wait.iter().any(|w| w.back), "it waits for the chain");
            rotated.fresh.set(true);
            assert_eq!(post::rejudge(&rotated), 1);
        }
        assert_eq!(ids(&rotated, &c), [first.clone(), missed.clone(), last.clone()], "victim: a seller who changed the key and never sees where to ship");
        let b = post::book_of(&rotated, &rotated.me, &c).expect("the book");
        assert_eq!(b.read_of(&Line::Group), 1, "what came in is not taken for read");
    }
}

#[test]
fn letters_brought_back_to_an_order_closed_for_messages_are_not_answered_one_by_one() {
    let sc = Scene::new(Knobs::default());
    let (buyer, seller, c) = (sc.host(BUYER), sc.host(SELLER), sc.cref());
    set_up(&[&buyer, &seller]);
    post::receiving(&seller, &seller.me, &c, false).expect("closed");
    for i in 0..3 {
        at(&buyer, NOW + i * DAY);
        let id = post::enter(&buyer, &buyer.me, &c, Entry::note("all", "while closed", None)).expect("entered").id;
        post::deliver(&buyer, &buyer.me, &c, &id, &InTurn).expect("sent");
    }
    at(&seller, NOW + 30 * DAY);
    let mut m = post::mine_of(&seller, &seller.me);
    (m.since, m.marks) = (NOW + 30 * DAY, Vec::new());
    m.seen.clear();
    post::save_mine(&seller, &seller.me, &m).expect("the machine's own record starts over");
    seller.opened.set(Some(NOW));
    let had = ids(&seller, &c).len();
    post::pull_all(&seller, None).expect("pulled");
    assert_eq!(ids(&seller, &c).len(), had, "victim: a buyer sent the same notice once for every letter of a month ago");
}
