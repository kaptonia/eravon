use super::bench::{address, case, case_at, Bench, Chain, Peer, NOW, SELLER};
use super::bench_live::FLAG;
use super::door_live::{alone, Door};
use super::evidence_live::Desk;
use super::{facts, ops};
use eravon_casepost::host::{Shelf, Store};
use eravon_casepost::post;
use eravon_store::vault::Seat;

const DAY: u64 = 86_400;

fn name(t: &str) -> String {
    format!("house::post::back_live::{t}")
}

fn talked_for_forty_days(b: &Bench) -> Vec<String> {
    let before = b.other_device();
    (0..20u64)
        .map(|i| {
            let from = if i % 2 == 0 { &before } else { &b.seller };
            from.ago.set((40 - i * 2) * DAY);
            let sent = post::send(from, &from.me, &from.case(), "all", &format!("line {i}"), None).expect("sent");
            assert!(sent.reached(), "{:?}", sent.to);
            sent.id
        })
        .collect()
}

fn order_kept(data: &str, me: &str) {
    let st = eravon_vault::store::open_write(data, crate::house::seam::WRITER, NOW).expect("the store opens");
    let fields = vec![("instance".to_string(), case_at().to_string()), ("caseId".to_string(), case().case_id), (eravon_watch::order::CHAIN.to_string(), "1".to_string())];
    st.put(me, eravon_store::record::Kind::OrderFile, "o1", &fields, &[], NOW).expect("the order's file came with the restore");
}

fn ids(b: &Bench) -> Vec<String> {
    b.book_here().entries.iter().map(|e| e.letter.id_hex()).collect()
}

fn listed_on_a_restored_home(tag: &str, all: bool) {
    let d = Desk::new(tag, Seat::Buyer);
    d.chain.on(|t| t.begun = Some(NOW - 40 * DAY));
    facts::forget_case(&d.b.data, &d.b.me, 1, case_at());
    order_kept(&d.b.data, &d.b.me);
    let sent = talked_for_forty_days(&d.b);
    let x = super::page::Ask { s: d.b.session.fork().expect("open"), data: d.b.data.clone(), me: d.b.me.clone(), seat: Seat::Buyer, now: NOW, one_act: true, live: false, pulled_once: std::sync::OnceLock::new() };
    if all {
        super::page::inbox(&x).expect("the inbox");
    }
    let list = super::page::list(&x, &d.b.case(), "all", 0, 200, false, None).expect("the messages of the order");
    let listed: Vec<String> = super::rows::list(&list, "messages").iter().map(|m| super::rows::text(m, "id")).filter(|i| sent.contains(i)).collect();
    assert_eq!(listed, sent, "victim: a buyer who restored on a new machine, asks for the messages and sees two days of forty");
}

#[test]
fn a_command_on_a_restored_home_lists_every_message_since_the_order_opened_as_they_were_written() {
    if alone(&name("a_command_on_a_restored_home_lists_every_message_since_the_order_opened_as_they_were_written"), FLAG) {
        listed_on_a_restored_home("back-one", false);
    }
}

#[test]
fn the_inbox_of_a_restored_home_takes_in_every_message_since_each_order_opened() {
    if alone(&name("the_inbox_of_a_restored_home_takes_in_every_message_since_each_order_opened"), FLAG) {
        listed_on_a_restored_home("back-all", true);
    }
}

#[test]
fn an_older_order_read_while_the_window_is_open_brings_its_messages_with_it() {
    if !alone(&name("an_older_order_read_while_the_window_is_open_brings_its_messages_with_it"), FLAG) {
        return;
    }
    let mut s = Door::open("back-open", Seat::Buyer);
    s.d.chain.on(|t| t.begun = Some(NOW - 40 * DAY));
    let sent = talked_for_forty_days(&s.d.b);
    s.quiet();
    assert!(ids(&s.d.b).len() < 4, "the line that stands open hears the last days alone");
    facts::forget_case(&s.d.b.data, &s.d.b.me, 1, case_at());
    facts::ask(&s.d.b.data, &s.d.b.me, &eravon_casepost::host::Want::Case(case()));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while ids(&s.d.b) != sent {
        assert!(std::time::Instant::now() < end, "victim: a buyer who set up first, brought the order's file in later and never sees what was said before: {:?}", ids(&s.d.b).len());
        s.frame();
    }
}

#[test]
fn a_seller_who_changed_the_key_gets_the_letter_the_key_before_never_fetched() {
    if !alone(&name("a_seller_who_changed_the_key_gets_the_letter_the_key_before_never_fetched"), FLAG) {
        return;
    }
    let stand = super::bench::stand::start(&Default::default()).expect("the local stand listens");
    eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![stand.relay.clone()], inbox: vec![stand.relay.clone()], files: vec![stand.files.clone()] }));
    const PHRASE: &str = "test test test test test test test test test test test junk";
    let data = eravon_vault::testing::fresh();
    let old = eravon_vault::onboard::land(&data, eravon_vault::onboard::Mode::First, Seat::Seller, "k", false, eravon_vault::onboard::Source::Words(PHRASE), super::bench::PIN, None, None, NOW - 40 * DAY).expect("a seller").address.to_ascii_lowercase();
    let mut s = eravon_vault::session::Session::locked(&data);
    s.unlock(super::bench::PIN).expect("unlocked");
    ops::write_set(&data, NOW - 40 * DAY, |p| {
        (p.on, p.inbox, p.files) = (true, vec![stand.relay.clone()], vec![stand.files.clone()]);
        Ok(())
    })
    .expect("messages are set up");
    let up = |s: &eravon_vault::session::Session, me: &str, now: u64| {
        let h = ops::laid(Some(s), &data, now, false);
        use eravon_casepost::host::Host as _;
        assert!(post::publish(&h, me, &h.set().expect("set up"), true).iter().any(|(_, ok)| *ok));
    };
    up(&s, &old, NOW - 40 * DAY);
    let chain = |seller: &str| std::rc::Rc::new(Chain { parties: std::cell::RefCell::new(vec![address(&SELLER), seller.to_string()]), judge: address(&super::bench::JUDGE), committed: Default::default(), phase: std::cell::RefCell::new(1) });
    let buyer = Peer::with(SELLER, eravon_casepost::host::Set { on: true, inbox: vec![stand.relay.clone()], files: vec![stand.files.clone()] }, chain(&old));
    buyer.ago.set(39 * DAY);
    post::publish(&buyer, &buyer.me, &buyer.set, true);
    let id = post::send(&buyer, &buyer.me, &buyer.case(), "all", "where to ship", None).expect("sent").id;

    let (new, _) = eravon_vault::accounts::next_words(&s, &old).expect("a new key");
    eravon_vault::accounts::hand_over(&data, &new).expect("handed over");
    let carried = eravon_vault::store::read_identity(&data, &old).unwrap_or_default();
    eravon_vault::store::change_identity(&data, &new, |t| t.take_over(&old, &carried)).expect("the record taken over");
    let mut s = eravon_vault::session::Session::locked(&data);
    s.unlock(super::bench::PIN).expect("unlocked");
    let st = eravon_dispute::host::Kept { data: &data, writer: crate::house::seam::WRITER, now: NOW };
    let _ = st.delete(&new, Shelf::Post, post::SELF_ID);
    let opened = facts::Ev { name: "Opened".into(), block: 1, at: NOW - 40 * DAY, tx: "0x1".into(), log: 0, args: Vec::new() };
    let f = facts::CaseFacts { chain: 1, venue: case_at().into(), case_id: case().case_id, roles: "buyer,seller".into(), parties: vec![buyer.me.clone(), old.clone()], seats: vec![eravon_casepost::member::SeatRead { judge: address(&super::bench::JUDGE), state: eravon_casepost::member::SEATED, accepted: 1 }], current: vec![(old.clone(), new.clone())], phase: 1, events: vec![opened], block: 1, read: u64::MAX, ev_read: 1 };
    facts::keep_case(&data, &new, &f).expect("the order as read under the new key");
    up(&s, &new, NOW);
    let h = ops::laid(Some(&s), &data, NOW, false);
    post::pull_all(&h, None).expect("pulled");
    let book = post::book_of(&h, &new, &post::CaseRef { case: case(), title: String::new(), seat: "seller".into() }).expect("the book");
    assert!(book.entries.iter().any(|e| e.letter.id_hex() == id), "victim: a seller who changed the key forty days on and never learns where to ship: {} entries", book.entries.len());
    eravon_casepost::table::set_stations(None);
}
