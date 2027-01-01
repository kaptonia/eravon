mod scene;

use eravon_casepost::host::{Host, InTurn, Set, Want};
use eravon_casepost::member::{self, Reading, SeatRead};
use eravon_casepost::post::{self, Sent};
use scene::{forget_cards, ids, row_of, stand, stations, Mem, Rec, Scene, BUYER, JUDGE, JUDGE2, NOW, SELLER, SELLER2};

#[test]
fn a_letter_taken_while_another_is_being_sent_is_kept() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let from_seller = post::send(&seller, &seller.me, &c, "all", "卖家先说的一句", None).expect("the seller's letter goes out");
    let mine = post::enter(&buyer, &buyer.me, &c, post::Entry::note("all", "买家同时发的一句", None)).expect("the buyer's letter enters the book");
    *buyer.on_facts.borrow_mut() = Some(Box::new(|h: &Mem| {
        post::pull_all(h, None).expect("a receive round runs while the buyer's letter is between its entry and its rows");
    }));
    let mine = post::deliver(&buyer, &buyer.me, &c, &mine.id, &InTurn).expect("the buyer's letter goes out").out();
    post::pull_all(&buyer, None).expect("the buyer pulls again");
    let kept = ids(&buyer, &c);
    assert!(kept.contains(&from_seller.id), "victim: a buyer whose incoming letter is overwritten by his own send and never fetched again: {kept:?}");
    assert!(kept.contains(&mine.id));
    assert_eq!(row_of(&mine, &seller).state, post::DELIVERED, "the buyer's own rows still land: {:?}", mine.to);
}

fn says_where(h: &Mem) {
    let set = h.set.borrow().clone();
    post::publish(h, &h.me, &set, true);
}

fn at(relay: &str) -> Vec<String> {
    vec![eravon_casepost::file::relay_url(relay).expect("a relay")]
}

#[test]
fn a_copy_for_the_other_place_that_holds_the_same_key_is_owed_until_it_is_taken() {
    let sc = Scene::new(stand::Knobs::default());
    let (here, there, seller) = (sc.host(BUYER), sc.host(BUYER), sc.host(SELLER));
    for h in [&here, &there, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let other = stand::start(&stand::Knobs::default()).expect("another stand");
    stations(&sc, &other.relay);
    here.set.borrow_mut().inbox = at("ws://127.0.0.1:9");
    let entered = post::enter(&here, &here.me, &c, post::Entry::note("all", "云电脑上发的", None)).expect("entered");
    stations(&sc, "ws://127.0.0.1:9");
    post::deliver(&here, &here.me, &c, &entered.id, &InTurn).expect("tried");
    let owed = |h: &Mem| post::book_of(h, &h.me, &c).expect("the book").own;
    assert_eq!(owed(&here), vec![entered.id.clone()], "no station took the copy, and the book says so");
    stations(&sc, &sc.st.relay);
    here.set.borrow_mut().inbox = at(&sc.st.relay);
    post::pull_all(&here, None).expect("the next time it is woken");
    assert!(owed(&here).is_empty(), "it is taken and no longer owed");
    post::pull_all(&there, None).expect("the phone pulls");
    assert!(ids(&there, &c).contains(&entered.id), "victim: a buyer whose agent wrote to the seller and whose own phone never shows it");
}

#[test]
fn two_places_with_one_key_publish_the_relays_of_both_and_a_relay_taken_away_stays_away() {
    let sc = Scene::new(stand::Knobs::default());
    let other = stand::start(&stand::Knobs::default()).expect("another stand");
    let (web, cloud, seller) = (sc.host(BUYER), sc.host(BUYER), sc.host(SELLER));
    web.set.borrow_mut().inbox = at(&other.relay);
    says_where(&web);
    says_where(&seller);
    cloud.now.set(NOW + 3);
    says_where(&cloud);
    let all = |h: &Mem| h.set.borrow().inbox.clone();
    assert!(all(&cloud).contains(&at(&other.relay)[0]) && all(&cloud).contains(&at(&sc.st.relay)[0]), "the second place reads what the first published and keeps both: {:?}", all(&cloud));
    web.now.set(NOW + eravon_casepost::REPUBLISH_AFTER + 5);
    post::pull_all(&web, None).expect("the first place, a day later");
    assert!(all(&web).contains(&at(&sc.st.relay)[0]), "victim: one whose web wallet stops hearing what sellers write because his agent's relays replaced its own: {:?}", all(&web));
    cloud.set.borrow_mut().inbox = at(&sc.st.relay);
    cloud.now.set(NOW + eravon_casepost::REPUBLISH_AFTER + 10);
    says_where(&cloud);
    assert_eq!(all(&cloud), at(&sc.st.relay), "one taken away here is not brought back by what was published before");
}

#[test]
fn a_letter_enters_the_book_at_once_with_every_station_down_and_goes_out_later() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec!["ws://127.0.0.1:9".into()], inbox: vec!["ws://127.0.0.1:9".into()], files: vec![sc.st.files.clone()] }));
    *buyer.set.borrow_mut() = Set { on: true, inbox: vec!["ws://127.0.0.1:9".into()], files: vec![sc.st.files.clone()] };
    let t = std::time::Instant::now();
    let entered = post::enter(&buyer, &buyer.me, &c, post::Entry::note("all", "先入册", None)).expect("the letter enters the book with no station reachable");
    let took = t.elapsed();
    assert!(took < std::time::Duration::from_millis(30), "victim: one who waits on the network to see his own letter: {took:?}");
    assert!(ids(&buyer, &c).contains(&entered.id), "the letter is in the book the moment it is sent");
    assert!(entered.to.iter().all(|d| d.state == post::SENDING), "every row is sending: {:?}", entered.to);
    eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![sc.st.relay.clone()], inbox: vec![sc.st.relay.clone()], files: vec![sc.st.files.clone()] }));
    *buyer.set.borrow_mut() = Set { on: true, inbox: vec![sc.st.relay.clone()], files: vec![sc.st.files.clone()] };
    assert_eq!(post::resume(&buyer, &buyer.me, &InTurn), 1, "victim: one who closed the window right after sending and whose letter stays sending for ever");
    let b = post::book_of(&buyer, &buyer.me, &c).expect("the book");
    assert_eq!(b.deliveries(&entered.id).iter().find(|d| d.address == seller.me).map(|d| d.state.clone()).as_deref(), Some(post::DELIVERED));
    assert!(!b.sending(&entered.id), "nothing is left to resume");
}

#[test]
fn a_letter_kept_unsent_before_a_key_was_handed_over_is_never_sent_after_it_under_the_new_key() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let before = post::enter(&seller, &seller.me, &c, post::Entry::note("all", "换钥之前存下", None)).expect("kept, not sent");
    let kept_before = post::enter(&seller, &seller.me, &c, post::Entry::note("all", "换钥之前照投", None)).expect("kept, not sent");
    let sent = post::deliver(&seller, &seller.me, &c, &kept_before.id, &InTurn).expect("sent while the key is in office").out();
    assert_eq!(row_of(&sent, &buyer).state, post::DELIVERED, "a letter of the key in office still goes out: {:?}", sent.to);
    let rotated = sc.host(SELLER2);
    let copied: Vec<((String, String, String), Rec)> = seller.kept.borrow().iter().filter(|((o, _, _), _)| *o == seller.me).map(|((_, s, i), r)| ((rotated.me.clone(), s.clone(), i.clone()), r.clone())).collect();
    rotated.kept.borrow_mut().extend(copied);
    *rotated.current.borrow_mut() = Some(rotated.me.clone());
    let out = post::deliver(&rotated, &rotated.me, &c, &before.id, &InTurn).expect("decided").out();
    assert!(out.handed_over(), "victim: a seller told a letter the handed-over key signed was delivered, and a buyer reading it: {:?}", out.to);
    assert!(out.to.iter().all(|d| d.state == post::NOT_CURRENT), "every row, the judge not yet reachable included: {:?}", out.to);
    post::pull_all(&buyer, None).expect("the buyer pulls");
    assert!(!ids(&buyer, &c).contains(&before.id), "nothing reached the buyer");
}

#[test]
fn a_letter_sealed_to_the_key_before_and_never_fetched_is_read_after_the_key_was_changed() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller, c) = (sc.host(BUYER), sc.host(SELLER), sc.cref());
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let before = post::send(&buyer, &buyer.me, &c, "all", "收货地址在这里", None).expect("sent");
    assert!(before.to.iter().any(|d| d.seat == "seller" && d.state == post::DELIVERED), "it stands at the station: {:?}", before.to);

    let rotated = sc.host(SELLER2);
    let moved: Vec<((String, String, String), Rec)> = seller.kept.borrow().iter().map(|((_, s, i), r)| ((rotated.me.clone(), s.clone(), i.clone()), r.clone())).collect();
    rotated.kept.borrow_mut().extend(moved);
    let after = Reading { current: vec![(stand::keys::address(&SELLER), stand::keys::address(&SELLER2))], ..sc.reading.clone() };
    *rotated.reading.borrow_mut() = after.clone();
    *buyer.reading.borrow_mut() = after;
    rotated.now.set(NOW + 30 * 86_400);
    post::pull_all(&rotated, None).expect("a pull with the new key alone, as a version before made it");
    assert!(!ids(&rotated, &c).contains(&before.id), "the new key does not open it");

    *rotated.formers.borrow_mut() = vec![SELLER];
    let got = post::pull_all(&rotated, None).expect("the seller pulls after the change");
    assert!(got.kept == 1 && ids(&rotated, &c).contains(&before.id), "victim: a seller who changed the key before fetching and never sees where to ship, while the buyer reads delivered");
    assert_eq!(post::pull_all(&rotated, None).expect("again").kept, 0, "once, not every round");
    let stood = post::since(&rotated, &rotated.me, &sc.st.relay);
    assert_eq!(stood, NOW + 30 * 86_400, "the key before is caught up too and is not asked from the start again");

    let late = post::send(&seller, &seller.me, &c, "all", "旧钥签的", None);
    let _ = late;
    post::pull_all(&rotated, None).expect("pulls");
    assert_eq!(ids(&rotated, &c).len(), 1, "what a handed-over key signs is still not taken as this seat's word");
}

#[test]
fn a_letter_waits_for_facts_read_after_it_was_pressed_and_a_handed_over_key_sends_nothing() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let e = post::enter(&buyer, &buyer.me, &c, post::Entry::note("all", "等新事实", None)).expect("entered");
    buyer.fresh.set(false);
    assert!(matches!(post::deliver(&buyer, &buyer.me, &c, &e.id, &InTurn), Ok(Sent::Pending(_))), "victim: one whose letter goes out on facts older than the press");
    assert!(buyer.asked.borrow().iter().any(|w| matches!(w, Want::Current(_) | Want::Case(_))), "the host is asked to read them");
    buyer.fresh.set(true);
    *buyer.current.borrow_mut() = Some(stand::keys::address(&SELLER2));
    let done = post::deliver(&buyer, &buyer.me, &c, &e.id, &InTurn).expect("decided").out();
    assert!(done.handed_over(), "victim: the other side reading a letter from a key its owner already handed over: {:?}", done.to);
    post::pull_all(&seller, None).expect("the seller pulls");
    assert!(!ids(&seller, &c).contains(&e.id), "nothing reached the seller");
}

#[test]
fn receiving_is_switched_only_by_the_key_in_office_and_a_notice_no_station_took_is_said() {
    let knobs = stand::Knobs::default();
    let refuse = knobs.refuse_to.clone();
    let sc = Scene::new(knobs);
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let closed = |h: &Mem| post::book_of(h, &h.me, &c).expect("the book").closed;
    *buyer.current.borrow_mut() = Some(stand::keys::address(&SELLER2));
    let e = post::receiving(&buyer, &buyer.me, &c, false).err().map(|s| s.0);
    assert_eq!(e.as_deref(), Some(post::E_NOT_CURRENT), "victim: one who handed the key over elsewhere and is told no relay took the notice");
    assert!(!closed(&buyer) && ids(&buyer, &c).is_empty(), "victim: one told the switch failed while it had changed");
    *buyer.current.borrow_mut() = None;
    buyer.fresh.set(false);
    let e = post::receiving(&buyer, &buyer.me, &c, false).err().map(|s| s.0);
    assert_eq!(e.as_deref(), Some(eravon_casepost::host::UNREAD), "a key in office not read yet switches nothing");
    assert!(!closed(&buyer) && buyer.asked.borrow().iter().any(|w| matches!(w, Want::Current(_))), "the host is asked to read it");
    buyer.fresh.set(true);
    let key = eravon_casepost::hexs::lower(&eravon_casepost::book::Me::of(&seller, &seller.me).expect("the seller's messaging key").key);
    *refuse.lock().unwrap_or_else(|p| p.into_inner()) = vec![key];
    let s = post::receiving(&buyer, &buyer.me, &c, false).expect("the key in office closes receiving");
    let told = s.told.out();
    assert!(s.book.closed && closed(&buyer), "the switch changed");
    assert!(!told.reached() && told.to.iter().any(|d| d.state == post::FAILED), "victim: one whose closing no one was told of, shown nothing: {:?}", told.to);
    refuse.lock().unwrap_or_else(|p| p.into_inner()).clear();
    let s = post::receiving(&buyer, &buyer.me, &c, true).expect("reopened");
    assert!(!s.book.closed && s.told.out().reached(), "the reopening reaches the seller");
}

#[test]
fn one_who_no_longer_holds_a_seat_is_refused_and_leaves_no_letter() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, judge) = (sc.host(BUYER), sc.host(JUDGE));
    for h in [&buyer, &judge] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let a = |k: &[u8; 32]| stand::keys::address(k);
    let seats = vec![SeatRead { judge: a(&JUDGE), state: member::RESIGNED, accepted: 1 }, SeatRead { judge: a(&JUDGE2), state: member::SEATED, accepted: 1 }];
    let swapped = Reading { seats, ..judge.reading.borrow().clone() };
    *judge.reading.borrow_mut() = swapped;
    let e = post::send(&judge, &judge.me, &c, "all", "离席之后说的话", None).err().map(|s| s.0);
    assert_eq!(e.as_deref(), Some(eravon_casepost::refuse::NOT_MEMBER));
    assert!(ids(&judge, &c).is_empty(), "victim: a former judge whose own machine keeps a letter that never stood");
    let e = post::receiving(&judge, &judge.me, &c, false).err().map(|s| s.0);
    assert_eq!(e.as_deref(), Some(eravon_casepost::refuse::NOT_MEMBER));
    assert!(!post::book_of(&judge, &judge.me, &c).is_ok_and(|b| b.closed), "told it was refused, the switch stays");
    assert!(post::send(&buyer, &buyer.me, &c, "all", "在席的照发", None).is_ok());
}

#[test]
fn a_letter_that_arrives_while_the_chain_cannot_be_read_is_kept_and_taken_once_it_is_read() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let sent = post::send(&seller, &seller.me, &c, "all", "节点不通时到的信", None).expect("sent");
    buyer.unread.set(true);
    post::pull_all(&buyer, None).expect("the buyer pulls while the chain cannot be read");
    assert!(!ids(&buyer, &c).contains(&sent.id), "not judged without members");
    assert!(!post::mine_of(&buyer, &buyer.me).wait.is_empty(), "the letter waits");
    buyer.unread.set(false);
    post::pull_all(&buyer, None).expect("the buyer pulls once the chain reads");
    assert!(ids(&buyer, &c).contains(&sent.id), "victim: a buyer who never sees a letter that arrived while the node was down");

    let stranger = sc.host(JUDGE2);
    post::publish(&stranger, &stranger.me, &stranger.set.borrow(), true);
    *stranger.reading.borrow_mut() = Reading { parties: vec![stand::keys::address(&BUYER), stand::keys::address(&JUDGE2)], ..sc.reading.clone() };
    let odd = post::send(&stranger, &stranger.me, &c, "all", "读成而不是成员", None).expect("sent by one who is not a member here");
    post::pull_all(&buyer, None).expect("the buyer pulls");
    assert!(!ids(&buyer, &c).contains(&odd.id), "a letter from one the chain says is not a member is dropped");
    assert!(post::mine_of(&buyer, &buyer.me).wait.is_empty(), "and nothing is left waiting");
}

#[test]
fn a_resend_reaches_one_who_set_up_later_one_whose_station_came_back_and_one_who_changed_keys() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller, judge) = (sc.host(BUYER), sc.host(SELLER), sc.host(JUDGE));
    let a = stand::keys::address;
    post::publish(&buyer, &buyer.me, &buyer.set.borrow(), true);
    let c = sc.cref();
    let sent = post::send(&buyer, &buyer.me, &c, "all", "签发时卖家与判官都还没开通", None).expect("sent");
    assert_eq!(row_of(&sent, &seller).state, post::NONE, "{:?}", sent.to);
    post::publish(&seller, &seller.me, &seller.set.borrow(), true);
    let again = post::resend(&buyer, &buyer.me, &c, &sent.id, Some(&seller.me), &InTurn).expect("resent").out();
    assert_eq!(row_of(&again, &seller).state, post::DELIVERED, "victim: a seller who set up after the letter went out and never gets it: {:?}", again.to);
    post::pull_all(&seller, None).expect("the seller pulls");
    assert!(ids(&seller, &c).contains(&sent.id), "the seller reads the very letter, signed as it was");

    post::publish(&judge, &judge.me, &judge.set.borrow(), true);
    forget_cards(&buyer);
    stations(&sc, "ws://127.0.0.1:9");
    let blocked = post::send(&buyer, &buyer.me, &c, "all", "签发时目录站不通", None).expect("sent");
    let jr = blocked.to.iter().find(|d| d.seat == "judge").cloned().expect("the judge's row");
    assert_eq!((jr.state.as_str(), jr.why.as_deref()), (post::FAILED, Some("directoryDown")), "victim: one who goes to look at the judge's relay while it is the directory that is down: {:?}", blocked.to);
    stations(&sc, &sc.st.relay);
    let back = post::resend(&buyer, &buyer.me, &c, &blocked.id, Some(&judge.me), &InTurn).expect("resent").out();
    assert_eq!(back.to.iter().find(|d| d.seat == "judge").map(|d| d.state.as_str()), Some(post::DELIVERED), "victim: a judge whose station was down when the letter went out: {:?}", back.to);

    let rotated = sc.host(SELLER2);
    post::publish(&rotated, &rotated.me, &rotated.set.borrow(), true);
    forget_cards(&buyer);
    stations(&sc, "ws://127.0.0.1:9");
    let before = post::send(&buyer, &buyer.me, &c, "all", "卖家换钥之前签发", None).expect("sent");
    assert!(before.to.iter().any(|d| d.seat == "seller" && d.state != post::DELIVERED), "{:?}", before.to);
    stations(&sc, &sc.st.relay);
    *buyer.reading.borrow_mut() = Reading { current: vec![(a(&SELLER), a(&SELLER2))], ..sc.reading.clone() };
    let same = buyer.reading.borrow().clone();
    *rotated.reading.borrow_mut() = same;
    let moved = post::resend(&buyer, &buyer.me, &c, &before.id, None, &InTurn).expect("resent").out();
    let to_new = moved.to.iter().find(|d| d.seat == "seller").expect("the seller's row");
    assert_eq!((to_new.address.as_str(), to_new.state.as_str()), (a(&SELLER2).as_str(), post::DELIVERED), "victim: a seller who changed identity keys and is told the judge changed: {:?}", moved.to);
    post::pull_all(&rotated, None).expect("the rotated seller pulls");
    assert!(ids(&rotated, &c).contains(&before.id), "the seller reads it at the new key");

    forget_cards(&buyer);
    stations(&sc, "ws://127.0.0.1:9");
    let to_old_judge = post::send(&buyer, &buyer.me, &c, "all", "判官换人之前签发", None).expect("sent");
    stations(&sc, &sc.st.relay);
    let swapped = Reading { seats: vec![SeatRead { judge: a(&JUDGE), state: member::RESIGNED, accepted: 1 }, SeatRead { judge: a(&JUDGE2), state: member::SEATED, accepted: 1 }], ..buyer.reading.borrow().clone() };
    *buyer.reading.borrow_mut() = swapped;
    let changed = post::resend(&buyer, &buyer.me, &c, &to_old_judge.id, None, &InTurn).expect("resent").out();
    let jr = changed.to.iter().find(|d| d.seat == "judge").expect("the judge's row");
    assert_eq!((jr.state.as_str(), jr.why.as_deref()), (post::STOPPED, Some(post::WHY_JUDGE_CHANGED)), "victim: a new judge reading what was said before the seat was his: {:?}", changed.to);
}

#[test]
fn each_send_reads_the_switch_from_the_directory_and_none_from_a_kept_card() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let first = post::send(&seller, &seller.me, &c, "all", "买家开着收件", None).expect("sent");
    assert_eq!(row_of(&first, &buyer).state, post::DELIVERED, "{:?}", first.to);
    assert!(post::mine_of(&seller, &seller.me).card(&buyer.me, seller.stamp()).is_some(), "the buyer's card is kept within its ten minutes");

    buyer.set.borrow_mut().on = false;
    buyer.now.set(NOW + 60);
    post::publish(&buyer, &buyer.me, &buyer.set.borrow(), true);
    let closed = post::send(&seller, &seller.me, &c, "all", "买家关了收件之后", None).expect("sent");
    assert_eq!(row_of(&closed, &buyer).state, post::OFF, "victim: a buyer who closed receiving and is written to within ten minutes, and a seller told delivered: {:?}", closed.to);
    post::pull_all(&buyer, None).expect("the buyer pulls");
    assert!(!ids(&buyer, &c).contains(&closed.id), "nothing reached the buyer's inbox");

    buyer.set.borrow_mut().on = true;
    buyer.now.set(NOW + 120);
    post::publish(&buyer, &buyer.me, &buyer.set.borrow(), true);
    let reopened = post::send(&seller, &seller.me, &c, "all", "买家又开了收件", None).expect("sent");
    assert_eq!(row_of(&reopened, &buyer).state, post::DELIVERED, "victim: a buyer who opened receiving again and is answered off from a kept card: {:?}", reopened.to);
    post::pull_all(&buyer, None).expect("the buyer pulls");
    assert!(ids(&buyer, &c).contains(&reopened.id), "the buyer reads it");

    assert!(post::mine_of(&seller, &seller.me).card(&buyer.me, seller.stamp()).is_some(), "a card is kept");
    stations(&sc, "ws://127.0.0.1:9");
    let down = post::send(&seller, &seller.me, &c, "all", "目录站不通", None).expect("sent");
    let r = row_of(&down, &buyer);
    assert_eq!((r.state.as_str(), r.why.as_deref()), (post::FAILED, Some("directoryDown")), "victim: one who closed receiving and is written to on a kept card while the directory is down: {:?}", down.to);
    stations(&sc, &sc.st.relay);
    let back = post::resend(&seller, &seller.me, &c, &down.id, Some(&buyer.me), &InTurn).expect("resent").out();
    assert_eq!(row_of(&back, &buyer).state, post::DELIVERED, "sent once the directory answers: {:?}", back.to);
}

#[test]
fn a_letter_put_while_a_live_line_is_open_is_heard_without_asking_again() {
    let sc = Scene::new(stand::Knobs::default());
    let (buyer, seller) = (sc.host(BUYER), sc.host(SELLER));
    for h in [&buyer, &seller] {
        post::publish(h, &h.me, &h.set.borrow(), true);
    }
    let c = sc.cref();
    let me = eravon_casepost::book::Me::of(&seller, &seller.me).expect("the seller's key");
    let mut live = eravon_casepost::relay::Live::open(&sc.st.relay, post::live_filter(&[me.comm], NOW), vec![me.comm], NOW).expect("a live line");
    let caught = live.take(std::time::Duration::from_secs(5)).expect("the stored letters and the end of them");
    assert!(caught.contains(&eravon_casepost::relay::Heard::CaughtUp), "{caught:?}");
    let sent = post::send(&buyer, &buyer.me, &c, "all", "推过去的一句", None).expect("sent");
    let t = std::time::Instant::now();
    let mut wraps = Vec::new();
    while wraps.is_empty() && t.elapsed() < std::time::Duration::from_secs(5) {
        for h in live.take(std::time::Duration::from_millis(250)).expect("the line holds") {
            if let eravon_casepost::relay::Heard::Wrap(e) = h {
                wraps.push(e);
            }
        }
    }
    let took = t.elapsed();
    live.close();
    assert!(!wraps.is_empty() && took < std::time::Duration::from_millis(500), "victim: one who waits a polling round for the other side's words: {took:?}");
    assert_eq!(post::take_pushed(&seller, wraps).expect("judged"), 1);
    assert!(ids(&seller, &c).contains(&sent.id));
}

#[test]
fn a_silent_file_server_costs_its_floor_and_every_refusal_is_named() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a silent server");
    let silent_url = format!("http://127.0.0.1:{}", silent.local_addr().expect("a port").port());
    let held: std::sync::Arc<std::sync::Mutex<Vec<std::net::TcpStream>>> = Default::default();
    let h2 = held.clone();
    std::thread::spawn(move || {
        for s in silent.incoming().flatten() {
            if let Ok(mut g) = h2.lock() {
                g.push(s);
            }
        }
    });
    let closed = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let closed_url = format!("http://127.0.0.1:{}", closed.local_addr().expect("a port").port());
    drop(closed);
    let good = stand::start(&stand::Knobs::default()).expect("a working file server");
    let sk = [0x55u8; 32];
    let t = std::time::Instant::now();
    let one = eravon_casepost::book::put_file("a.txt", b"hello", &[silent_url.clone(), good.files.clone()], &sk, NOW);
    assert!(one.is_ok(), "the second server takes it: {:?}", one.err());
    assert!(t.elapsed() < eravon_casepost::blossom::put_within(16) + std::time::Duration::from_secs(5), "victim: one who waits two minutes on a file server that never answers: {:?}", t.elapsed());
    let both = eravon_casepost::book::put_file("a.txt", b"hello", &[closed_url.clone(), silent_url.clone()], &sk, NOW).expect_err("both fail");
    assert!(both.detail.contains(&closed_url) && both.detail.contains(&silent_url), "victim: one told only of the first server and thinking the second was never tried: {}", both.detail);
}
