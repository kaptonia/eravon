use super::bench::{address, case_at, NOW};
use super::bench_live::FLAG;
use super::door_live::{alone, flag, word, Door};
use super::facts;
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::refresh::Cause;
use crate::task::Kind;
use eravon::json::Value;
use eravon_casepost::outbox::Outbox;
use eravon_casepost::post;
use eravon_store::vault::Seat;

const NEXT: [u8; 32] = [0x62; 32];
const RESIGNED: u8 = eravon_casepost::member::RESIGNED;

fn name(test: &str) -> String {
    format!("house::post::seat_live::{test}")
}

fn next_judge() -> String {
    address(&NEXT)
}

fn kept(s: &Door) -> facts::CaseFacts {
    facts::load_case(&s.d.b.data, &s.d.b.me, Some(1), case_at()).expect("the case is kept")
}

fn judges(s: &Door) -> Vec<String> {
    kept(s).members().expect("the members").judges.into_iter().map(|j| j.address).collect()
}

fn read_round(s: &mut Door) {
    s.quiet();
    s.sh.refresh_for(Cause::Period, None);
    s.quiet();
}

fn settles(s: &mut Door, what: &str, done: impl Fn(&Door) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !done(s) {
        assert!(std::time::Instant::now() < end, "{what}: {:?}", kept(s));
        s.frame();
    }
}

fn opened(tag: &str, seat: Seat) -> Door {
    let mut s = Door::open(tag, seat);
    read_round(&mut s);
    settles(&mut s, "the case is read as it stands", |s| kept(s).accepted() == 1);
    s.quiet();
    assert_eq!(judges(&s), vec![s.d.b.chain.judge.clone()], "the first judge sits");
    s
}

fn replaced(s: &Door, accepted: u64) {
    let first = s.d.b.chain.judge.clone();
    s.d.chain.on(|t| t.seats = vec![(first, RESIGNED, 1), (next_judge(), 0, accepted)]);
}

fn handed_to_the_first(s: &mut Door) -> eravon_dispute::outbox::Staged {
    s.sh.post_unlisten();
    let (data, me) = (&s.d.b.data, &s.d.b.me);
    let mut x = eravon_dispute::outbox::stage(data, crate::house::seam::WRITER, NOW, me, case_at(), 1, &kept(s).case_id, b"{}", &Default::default(), &[], None, "").expect("a submission kept here");
    (x.state, x.judge) = (eravon_casepost::outbox::DELIVERED.into(), s.d.b.chain.judge.clone());
    eravon_dispute::outbox::save(data, crate::house::seam::WRITER, NOW, me, &x).expect("kept as delivered");
    s.sh.post_listen();
    x
}

fn follows_the_seat(tag: &str, seat: Seat) {
    let mut s = opened(tag, seat);
    let given = handed_to_the_first(&mut s);
    replaced(&s, 0);
    read_round(&mut s);
    settles(&mut s, "victim: a party whose window still names the judge who resigned", |s| judges(s) == vec![next_judge()]);
    assert_eq!(kept(&s).accepted(), 0, "invited, not yet accepted");
    replaced(&s, NOW);
    read_round(&mut s);
    settles(&mut s, "the judge accepted: the same judge, the same phase, no new event", |s| kept(s).accepted() == NOW);
    let lines = s.ask("message-lines", &[("instance", case_at())]);
    let judge = lines.member("members").and_then(|m| m.as_arr()).and_then(|m| m.iter().find(|x| word(x, "seat") == "judge").cloned()).expect("a judge on the line");
    assert_eq!(word(&judge, "address"), next_judge(), "the command through the desktop says the same judge: {lines:?}");
    settles(&mut s, "victim: a party whose evidence stays with the judge who left while the time to give it runs", |s| {
        let now = eravon_dispute::outbox::list(&s.d.b.data, &s.d.b.me).expect("the submissions").into_iter().find(|x| x.id == given.id).expect("the submission");
        now.state != given.state && !now.why.is_empty()
    });
    let ob = super::ops::Evidence { data: &s.d.b.data, now: NOW, inline: false };
    match ob.reading(&s.d.b.me, &given) {
        eravon_casepost::host::Known::Is((_, judge)) => assert_eq!(judge, next_judge(), "it is sealed again for the judge who sits"),
        _ => panic!("the judge the evidence goes to is known"),
    }
}

#[test]
fn a_new_judge_is_followed_by_the_buyers_window_without_a_letter_sent() {
    if alone(&name("a_new_judge_is_followed_by_the_buyers_window_without_a_letter_sent"), FLAG) {
        follows_the_seat("seat-buyer", Seat::Buyer);
    }
}

#[test]
fn a_new_judge_is_followed_by_the_sellers_window_without_a_letter_sent() {
    if alone(&name("a_new_judge_is_followed_by_the_sellers_window_without_a_letter_sent"), FLAG) {
        follows_the_seat("seat-seller", Seat::Seller);
    }
}

#[test]
fn a_command_run_with_the_desktop_closed_names_the_judge_who_sits_now_or_says_it_could_not_read() {
    if !alone(&name("a_command_run_with_the_desktop_closed_names_the_judge_who_sits_now_or_says_it_could_not_read"), FLAG) {
        return;
    }
    let mut s = opened("seat-one-act", Seat::Buyer);
    s.sh.post_unlisten();
    replaced(&s, 0);
    std::thread::sleep(std::time::Duration::from_millis(5));
    facts::run_again();
    let case = kept(&s).case().expect("a case");
    let sits = |s: &Door, inline: bool| super::ops::members_of(&s.d.b.data, &s.d.b.me, &case, inline).map(|m| m.judges.into_iter().map(|j| (j.address, j.accepted)).collect::<Vec<_>>());
    assert_eq!(sits(&s, false).expect("as kept")[0].0, s.d.b.chain.judge, "nothing has read the chain since");
    assert_eq!(sits(&s, true), Ok(vec![(next_judge(), false)]), "victim: a party whose agent writes to the judge who resigned, or names that address in the book");
    let read = kept(&s).read;
    assert!(sits(&s, true).is_ok() && kept(&s).read == read, "read once in a run");
    let c = super::case_ref(&s.d.b.data, &s.d.b.me, Seat::Buyer, case_at()).expect("the case");
    let session = s.sh.desk.session.fork().expect("open");
    let hide = |s: &Door| {
        let x = super::ops::Sending { s: &session, data: &s.d.b.data, me: &s.d.b.me, now: NOW, inline: true };
        super::ops::enter(&x, &c, "all", "仅给卖家", None, super::hidden::Hiding::As(eravon_casepost::hidden::Of::Message))
    };
    let e = hide(&s).err().expect("victim: a buyer whose words are hidden from a judge who has gone while nobody who sits is told of it");
    assert!(e.starts_with(eravon_casepost::refuse::HIDDEN_NO_JUDGE), "{e}");
    replaced(&s, NOW);
    let id = hide(&s).expect("the judge who sits accepted").id;
    let book = super::ops::book_of(&s.d.b.data, &s.d.b.me, &c).expect("the book");
    let mark = book.entries.iter().rev().map(|e| e.letter.id_hex()).find(|x| *x != id).expect("the mark beside the words");
    assert_eq!(book.entries.len(), 2, "the words and the mark");
    assert!(book.deliveries(&id).iter().all(|d| d.seat != "judge"), "the words go to no judge, old or new");
    assert_eq!(book.deliveries(&mark).iter().filter(|d| d.seat == "judge").map(|d| d.address.clone()).collect::<Vec<_>>(), [next_judge()], "the mark goes to the judge who sits");
    std::thread::sleep(std::time::Duration::from_millis(5));
    facts::run_again();
    s.d.chain.on(|t| t.down = true);
    assert_eq!(sits(&s, true).map_err(|e| e.0), Err(facts::E_CHAIN_UNREAD.to_string()), "victim: a party told an old judge still sits because the chain could not be read");
}

fn names(s: &Door) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = eravon_orders::label::all(&s.d.b.data, &s.d.b.me).expect("the book").into_iter().map(|e| (e.address.to_ascii_lowercase(), e.label)).collect();
    all.sort();
    all
}

fn named(s: &mut Door, to: &str, label: &str) -> Result<String, String> {
    let r = crate::house::exec::run(&mut s.sh, &Act::with(Step::OrderLabel, &[("instance", case_at()), ("to", to), ("label", label)]));
    s.quiet();
    r
}

fn a_name_lands_on_the_address_shown(tag: &str, seat: Seat) {
    let mut s = opened(tag, seat);
    let (me, judge) = (s.d.b.me.to_ascii_lowercase(), s.d.b.chain.judge.to_ascii_lowercase());
    let other = kept(&s).parties.iter().take(2).map(|p| p.to_ascii_lowercase()).find(|p| *p != me).expect("the other party");
    let sorted = |mut v: Vec<(String, String)>| {
        v.sort();
        v
    };
    named(&mut s, &judge, "甲判官").expect("the judge is on the order");
    assert_eq!(names(&s), vec![(judge.clone(), "甲判官".into())], "victim: one who names the judge and finds the name on the other party");
    eravon_orders::label::change(&s.d.b.data, crate::house::seam::WRITER, NOW, &s.d.b.me, eravon_orders::label::Change::Remove { to: &judge }).expect("taken out");
    named(&mut s, &other, "对方甲").expect("the other party is on the order");
    assert_eq!(names(&s), vec![(other.clone(), "对方甲".into())]);
    named(&mut s, &judge, "甲判官").expect("beside a named party");
    named(&mut s, &judge, "判官甲").expect("named again");
    let both = sorted(vec![(other.clone(), "对方甲".into()), (judge.clone(), "判官甲".into())]);
    assert_eq!(names(&s), both, "the other party's name is as it was, letter for letter");
    let no = named(&mut s, "0x00000000000000000000000000000000000000ee", "路人").expect_err("nobody on this order");
    assert!(no.contains(eravon_orders::label::E_NO_ORDER) && names(&s) == both, "refused by name and written on no one else: {no}");
    replaced(&s, NOW);
    read_round(&mut s);
    settles(&mut s, "the next judge sits", |s| judges(s) == vec![next_judge()]);
    named(&mut s, &judge, "前任判官").expect("a judge who left is still one of the order");
    assert_eq!(names(&s), sorted(vec![(other.clone(), "对方甲".into()), (judge.clone(), "前任判官".into())]));
    crate::house::exec::run(&mut s.sh, &Act::with(Step::OrderLabel, &[("instance", case_at()), ("label", "老主顾")])).expect("no address given: the other party, as before");
    assert_eq!(names(&s), sorted(vec![(other, "老主顾".into()), (judge, "前任判官".into())]));
}

#[test]
fn a_name_saved_from_the_buyers_window_lands_on_the_address_the_sheet_shows() {
    if alone(&name("a_name_saved_from_the_buyers_window_lands_on_the_address_the_sheet_shows"), FLAG) {
        a_name_lands_on_the_address_shown("name-buyer", Seat::Buyer);
    }
}

#[test]
fn a_name_saved_from_the_sellers_window_lands_on_the_address_the_sheet_shows() {
    if alone(&name("a_name_saved_from_the_sellers_window_lands_on_the_address_the_sheet_shows"), FLAG) {
        a_name_lands_on_the_address_shown("name-seller", Seat::Seller);
    }
}

#[test]
fn a_judge_or_a_party_that_hands_over_its_key_is_followed_on_the_next_round() {
    if !alone(&name("a_judge_or_a_party_that_hands_over_its_key_is_followed_on_the_next_round"), FLAG) {
        return;
    }
    let mut s = opened("seat-key", Seat::Buyer);
    let (judge, seller) = (s.d.b.chain.judge.clone(), s.d.b.seller.me.clone());
    let other = "0x00000000000000000000000000000000000000e7".to_string();
    s.d.chain.on(|t| t.rekeyed = vec![(judge, next_judge()), (seller, other.clone())]);
    read_round(&mut s);
    settles(&mut s, "victim: a party whose letters still name keys handed over", |s| judges(s) == vec![next_judge()]);
    assert_eq!(kept(&s).members().expect("the members").parties[1].address, other, "a party's key is followed the same way");
}

#[test]
fn a_seat_that_did_not_move_costs_no_question_more_than_an_order_whose_case_is_not_kept() {
    if !alone(&name("a_seat_that_did_not_move_costs_no_question_more_than_an_order_whose_case_is_not_kept"), FLAG) {
        return;
    }
    let mut s = opened("seat-still", Seat::Buyer);
    settles(&mut s, "the case is read from the chain once", |s| kept(s).read > NOW);
    read_round(&mut s);
    let read = kept(&s).read;
    let round = |s: &mut Door| {
        (0..3)
            .map(|_| {
                let was = s.d.chain.on(|t| t.asked);
                read_round(s);
                s.d.chain.on(|t| t.asked) - was
            })
            .min()
    };
    let with = round(&mut s);
    assert_eq!(kept(&s).read, read, "nothing moved: the case is not read again");
    facts::forget_case(&s.d.b.data, &s.d.b.me, 1, case_at());
    assert!(facts::load_case(&s.d.b.data, &s.d.b.me, Some(1), case_at()).is_none());
    read_round(&mut s);
    assert_eq!(with, round(&mut s), "victim: a home whose every round asks its node more for each order it holds");
}

fn to(v: &Value) -> Vec<String> {
    v.member("to").and_then(|t| t.as_arr()).map(|a| a.iter().map(|x| word(x, "address")).collect()).unwrap_or_default()
}

#[test]
fn the_first_letter_after_a_new_judge_is_sealed_to_that_judge_and_is_not_stopped() {
    if !alone(&name("the_first_letter_after_a_new_judge_is_sealed_to_that_judge_and_is_not_stopped"), FLAG) {
        return;
    }
    let mut s = opened("seat-letter", Seat::Buyer);
    replaced(&s, NOW);
    let v = s.ask("message-send", &[("instance", case_at()), ("line", "judge"), ("text", "请看新的说明")]);
    assert_eq!((flag(&v, "ok"), to(&v)), (Some(true), vec![next_judge()]), "victim: a buyer told ok for a letter addressed to the judge who left: {v:?}");
    let id = word(&v, "id");
    settles(&mut s, "the letter leaves", |s| {
        let c = super::case_ref(&s.d.b.data, &s.d.b.me, Seat::Buyer, case_at()).expect("the case");
        super::ops::book_of(&s.d.b.data, &s.d.b.me, &c).expect("the book").deliveries(&id).iter().all(|d| d.state != post::SENDING)
    });
    let c = super::case_ref(&s.d.b.data, &s.d.b.me, Seat::Buyer, case_at()).expect("the case");
    let rows = super::ops::book_of(&s.d.b.data, &s.d.b.me, &c).expect("the book").deliveries(&id);
    assert!(rows.iter().all(|d| d.why.as_deref() != Some(post::WHY_JUDGE_CHANGED)), "{rows:?}");
}

#[test]
fn letters_sent_one_after_another_from_the_window_all_leave_in_order_and_the_window_does_not_wait() {
    if !alone(&name("letters_sent_one_after_another_from_the_window_all_leave_in_order_and_the_window_does_not_wait"), FLAG) {
        return;
    }
    let mut s = opened("seat-quick", Seat::Buyer);
    s.quiet();
    let c = super::case_ref(&s.d.b.data, &s.d.b.me, Seat::Buyer, case_at()).expect("the case");
    let words = ["好", "好", "收到"];
    for w in words {
        let said = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgSend, &[("instance", case_at()), ("line", "all"), ("text", w)]));
        assert!(said.is_ok(), "{said:?}");
    }
    assert!(s.sh.house_in_flight(Kind::Post), "the chain is read behind the window");
    let mine = |s: &Door| -> Vec<String> { super::ops::book_of(&s.d.b.data, &s.d.b.me, &c).expect("the book").entries.iter().filter(|e| e.mine).map(|e| e.letter.content.clone()).collect() };
    settles(&mut s, "victim: a person who says the same word twice and whose second never leaves", |s| mine(s).len() == words.len());
    assert_eq!(mine(&s), words);
}

#[test]
fn a_letter_whose_members_cannot_be_read_is_refused_and_its_words_stay_with_the_writer() {
    if !alone(&name("a_letter_whose_members_cannot_be_read_is_refused_and_its_words_stay_with_the_writer"), FLAG) {
        return;
    }
    let mut s = opened("seat-dark", Seat::Buyer);
    s.quiet();
    s.d.chain.on(|t| t.down = true);
    for w in ["第一句", "第二句"] {
        let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgSend, &[("instance", case_at()), ("line", "all"), ("text", w)]));
    }
    settles(&mut s, "both are answered", |s| s.sh.desk.post.sends.is_empty() && !s.sh.house_in_flight(Kind::PostSend));
    let u = s.sh.desk.post.unsent.first().cloned().expect("the words come back");
    assert_eq!(u.text, "第一句\n第二句", "victim: a person whose words vanish because a node did not answer");
    assert!(!s.sh.desk.post.unsent_said.is_empty(), "and is told why");
}

fn press(s: &mut Door, text: &str) {
    let said = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgSend, &[("instance", case_at()), ("line", "all"), ("text", text)]));
    assert!(said.is_ok(), "{said:?}");
}

fn reopened(s: &mut Door) {
    s.sh.desk.post = Default::default();
    let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgList, &[("instance", case_at()), ("line", "all")]));
    settles(s, "the page is read again", |s| s.sh.desk.post.queued.is_empty() && !s.sh.house_in_flight(Kind::Post));
}

#[test]
fn words_pressed_and_not_entered_are_back_after_the_program_is_opened_again() {
    if !alone(&name("words_pressed_and_not_entered_are_back_after_the_program_is_opened_again"), FLAG) {
        return;
    }
    let mut s = opened("seat-held", Seat::Buyer);
    s.quiet();
    s.d.chain.on(|t| t.down = true);
    for w in ["举证请看第一份\n第二行", "第二句"] {
        press(&mut s, w);
    }
    settles(&mut s, "both are answered", |s| s.sh.desk.post.sends.is_empty() && !s.sh.house_in_flight(Kind::PostSend));
    reopened(&mut s);
    assert_eq!(s.sh.desk.post.unsent.first().map(|u| u.text.clone()), Some("举证请看第一份\n第二行\n第二句".to_string()), "victim: a person who presses send before a deadline, closes the program, and whose words were never sent and are nowhere");
}

#[test]
fn words_on_their_way_are_on_disk_and_in_the_conversation_and_gone_from_disk_once_entered() {
    if !alone(&name("words_on_their_way_are_on_disk_and_in_the_conversation_and_gone_from_disk_once_entered"), FLAG) {
        return;
    }
    let mut s = opened("seat-going", Seat::Buyer);
    s.quiet();
    reopened(&mut s);
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    let kept = || super::held::on_disk(&data, &me).into_iter().map(|o| o.text).collect::<Vec<_>>();
    let shown = |s: &Door| -> Vec<(String, bool)> {
        let l = super::page::listed(&s.sh.desk.post).expect("a list").expect("read");
        super::rows::list(&l, "messages").iter().filter(|m| super::rows::flag(&super::rows::get(m, "from").cloned().unwrap_or(eravon_literals::json::Out::Null), "me")).map(|m| (super::rows::text(m, "text"), super::rows::text(m, "id").starts_with("pressed-"))).collect()
    };
    let before = shown(&s).len();
    press(&mut s, "在途的一句");
    assert_eq!(kept(), ["在途的一句"], "on disk as it is pressed, before any chain is read");
    assert_eq!(shown(&s)[before..], [("在途的一句".to_string(), true)], "victim: a person who pressed send and sees nothing for half a minute");
    settles(&mut s, "it is entered and the list read again", |s| s.sh.desk.post.pressed.is_empty() && !s.sh.house_in_flight(Kind::Post) && !s.sh.house_in_flight(Kind::PostSend));
    assert_eq!(shown(&s)[before..], [("在途的一句".to_string(), false)], "once, as the letter itself");
    assert_eq!(kept(), Vec::<String>::new());
    reopened(&mut s);
    assert_eq!(s.sh.desk.post.unsent, vec![], "a letter entered does not come back to the field");
    s.d.chain.on(|t| t.down = true);
    press(&mut s, "退回的一句");
    settles(&mut s, "it is refused", |s| s.sh.desk.post.unsent.first().is_some());
    assert!(shown(&s)[before..].iter().all(|(w, _)| w != "退回的一句") && kept() == ["退回的一句"]);
    let u = s.sh.desk.post.unsent.pop().expect("back");
    super::page::took(&mut s.sh, &u);
    assert_eq!(kept(), Vec::<String>::new(), "back in the field, it is the writer's again");
}

#[test]
fn a_key_handed_over_elsewhere_twice_is_told_so_on_the_judges_line_too() {
    if !alone(&name("a_key_handed_over_elsewhere_twice_is_told_so_on_the_judges_line_too"), FLAG) {
        return;
    }
    let mut s = opened("seat-old", Seat::Buyer);
    s.sh.post_unlisten();
    let me = s.d.b.me.clone();
    let (first, last) = ("0x00000000000000000000000000000000000000f1".to_string(), "0x00000000000000000000000000000000000000f3".to_string());
    let mut f = kept(&s);
    f.parties = f.parties.iter().map(|p| if *p == me { first.clone() } else { p.clone() }).collect();
    f.current = f.current.iter().map(|(k, v)| if *k == me { (first.clone(), me.clone()) } else { (k.clone(), v.clone()) }).collect();
    s.d.chain.on(|t| {
        t.party = Some(first.clone());
        t.rekeyed = vec![(first.clone(), last.clone()), (me.clone(), last)];
    });
    for (line, again) in [("judge", false), ("all", false), ("judge", true), ("all", true)] {
        if again {
            facts::read_case(&s.d.b.data, &me, 1, case_at(), None, false).expect("the case read again after both changes");
        } else {
            facts::keep_case(&s.d.b.data, &me, &f).expect("the case read while this key was in office");
        }
        let v = s.ask("message-send", &[("instance", case_at()), ("line", line), ("text", "旧钥还想发")]);
        assert_eq!((flag(&v, "ok"), word(&v, "downToken")), (Some(false), post::E_NOT_CURRENT.into()), "victim: a person whose key was handed over on another machine and who is told the order is not theirs: {line} {again} {v:?}");
        assert!(v.member("id").is_none() && s.d.b.book_here().entries.is_empty(), "victim: one whose machine keeps a letter that never stood: {line} {v:?}");
    }
}

#[test]
fn a_reading_begun_earlier_that_lands_later_does_not_take_the_place_of_the_newer_one() {
    if !alone(&name("a_reading_begun_earlier_that_lands_later_does_not_take_the_place_of_the_newer_one"), FLAG) {
        return;
    }
    let mut s = opened("seat-late", Seat::Buyer);
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.sh.post_unlisten();
    let first = kept(&s).read;
    std::thread::sleep(std::time::Duration::from_millis(5));
    let at = |phase: u64, read: u64| facts::CaseFacts { phase, read, ..kept(&s) };
    for f in [at(1, first + 1), at(3, first + 3), at(1, first + 2)] {
        facts::keep_case(&data, &me, &f).expect("kept");
    }
    assert_eq!((kept(&s).phase, kept(&s).read), (3, first + 3), "victim: a buyer whose order was refunded, whose machine goes back to an older reading and looks up the chain for it again");
    facts::keep_case(&data, &me, &at(4, first + 3)).expect("kept");
    assert_eq!(kept(&s).phase, 4, "one as new takes its place");
    facts::keep_case(&data, &me, &at(3, u64::MAX)).expect("kept");
    facts::keep_case(&data, &me, &at(5, first + 4)).expect("kept");
    assert_eq!(kept(&s).phase, 5, "victim: one whose clock once ran ahead, whose every later reading is thrown away");
}

#[test]
fn a_reading_with_events_and_one_without_keep_the_newest_of_each_whatever_order_they_land_in() {
    if !alone(&name("a_reading_with_events_and_one_without_keep_the_newest_of_each_whatever_order_they_land_in"), FLAG) {
        return;
    }
    let mut s = opened("seat-halves", Seat::Buyer);
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.sh.post_unlisten();
    let had = kept(&s);
    let done = |f: &facts::CaseFacts| f.events.iter().any(|e| e.name == "DeliveryClaimed");
    assert!(!done(&had) && had.ev_read > 0);
    std::thread::sleep(std::time::Duration::from_millis(5));
    for (scan_began, scan_first) in [(1, true), (1, false), (2, true), (2, false)] {
        facts::forget_case(&data, &me, had.chain, &had.venue);
        facts::keep_case(&data, &me, &had).expect("kept");
        let plain_began = 3 - scan_began;
        let plain = facts::CaseFacts { phase: 10 + plain_began, read: had.read + plain_began, ..had.clone() };
        let mut scan = facts::CaseFacts { phase: 10 + scan_began, read: had.read + scan_began, ev_read: had.read.max(had.ev_read) + scan_began, block: had.block + 2, ..had.clone() };
        scan.events.push(facts::Ev { name: "DeliveryClaimed".into(), block: had.block + 1, at: NOW, tx: format!("0x{}", "d9".repeat(32)), log: 0, args: Vec::new() });
        let both = if scan_first { [&scan, &plain] } else { [&plain, &scan] };
        both.iter().for_each(|f| facts::keep_case(&data, &me, f).expect("kept"));
        let k = kept(&s);
        assert_eq!((k.phase, k.read), (12, had.read + 2), "the case is what the later reading saw (scan began {scan_began}, landed first {scan_first})");
        assert!(done(&k) && (k.block, k.ev_read) == (scan.block, scan.ev_read), "victim: a buyer waiting for the delivery that was just found and thrown away (scan began {scan_began}, landed first {scan_first})");
    }
    let mut near = facts::CaseFacts { ev_read: kept(&s).ev_read + 1, block: kept(&s).block - 2, ..had.clone() };
    near.events = had.events.clone();
    facts::keep_case(&data, &me, &near).expect("kept");
    assert!(done(&kept(&s)), "victim: the same buyer, when a node one block behind answers the next look");
}

fn left_by_a_move_out(s: &Door, former: &str, had: u128) -> u128 {
    let w = crate::house::orders::wire_on(&s.d.b.data, &s.d.b.me, 1).expect("a wire");
    s.d.chain.on(|t| t.natives = vec![(former.to_string(), had)]);
    let mut sent = 0u128;
    let mut post = |p: &eravon_cli::former::Post<'_>| -> eravon_cli::fault::R<eravon_cli::former::Went> {
        sent = p.value.parse().expect("an amount");
        Ok(eravon_cli::former::Went { tx: format!("0x{:064x}", 1), value: p.value.to_string() })
    };
    let _a = eravon_chain::action::open(None);
    let m = eravon_cli::former::run(&w, former, &s.d.b.me, &[], true, &eravon_cli::send::Opts::default(), &mut post, &|| true);
    assert!(m.stop.is_none() && sent > 0, "the former key's coin goes to the key in office: {:?}", m.stop);
    let (base, tip) = (1_000_000_000u128, 100_000_000u128);
    had - sent - 21_000 * (base + tip)
}

fn a_round(s: &Door, prior: Option<crate::house::book::Book>) -> crate::house::refresh::Pass {
    let (data, me) = (&s.d.b.data, &s.d.b.me);
    let table = eravon_chain::endpoints::Table::new(1, vec![s.d.chain.url.clone()]).expect("a table");
    let plan = crate::house::refresh::plan(&s.sh.desk.session, data, me, crate::house::shell::Seat::Seller, crate::house::refresh::Cause::Start, None, NOW, crate::house::Ticket::standing()).expect("a plan");
    crate::house::refresh::run(&table, plan, prior)
}

#[test]
fn a_seat_whose_former_key_keeps_what_its_own_move_out_left_still_reads_its_orders() {
    if !alone(&name("a_seat_whose_former_key_keeps_what_its_own_move_out_left_still_reads_its_orders"), FLAG) {
        return;
    }
    let mut s = opened("seat-dust", Seat::Seller);
    s.quiet();
    let former = "0x00000000000000000000000000000000000000f7".to_string();
    eravon_vault::store::change_identity(&s.d.b.data, &s.d.b.me, |t| t.former = vec![former.clone()]).expect("a former key");
    let dust = left_by_a_move_out(&s, &former, 5_000_000_000_000_000);
    assert!(dust > 0);
    s.d.chain.on(|t| {
        t.natives = vec![(former.clone(), dust)];
        t.methods.clear();
    });
    let first = a_round(&s, None);
    assert!(first.failed.is_none() && first.keep, "victim: a seller who changed keys and whose every refresh fails, no order read and no way to deliver: {:?}", first.failed);
    let book = first.book.expect("a book");
    assert!(book.states.iter().any(|x| x.instance.eq_ignore_ascii_case(case_at())), "the order on its way is read: {:?}", book.states.iter().map(|x| &x.instance).collect::<Vec<_>>());
    let again = a_round(&s, None);
    assert!(again.failed.is_none() && again.keep, "opened again: {:?}", again.failed);
    let asked: std::collections::BTreeSet<String> = s.d.chain.on(|t| t.methods.iter().cloned().collect());
    let beside = |m: &str| m.ends_with("_getLogs") || m.contains("trace");
    let unknown: Vec<&String> = asked.iter().filter(|m| eravon_chain::recall::method_of(m).is_none() && !beside(m)).collect();
    assert!(unknown.is_empty(), "a page asks only what the kept book knows: {unknown:?}");
    let w = crate::house::orders::wire_on(&s.d.b.data, &s.d.b.me, 1).expect("a wire");
    let formers = |n: u128| {
        s.d.chain.on(|t| t.natives = vec![(former.clone(), n)]);
        let _a = eravon_chain::action::open(None);
        eravon_wallet::balance::formers(&w, &s.d.b.data, &s.d.b.me, &[]).len()
    };
    assert_eq!((formers(dust), formers(5_000_000_000_000_000)), (0, 1), "what a move out leaves is not listed; what can be moved is");
}

#[test]
fn a_window_one_of_whose_nodes_gives_nothing_reads_on_each_time_it_is_opened_beside_the_case_reads() {
    if !alone(&name("a_window_one_of_whose_nodes_gives_nothing_reads_on_each_time_it_is_opened_beside_the_case_reads"), FLAG) {
        return;
    }
    let mut s = opened("seat-cold", Seat::Seller);
    s.quiet();
    s.sh.commit_settings(|st| if let Some(c) = st.chain_mut(1) { c.nodes.push("http://127.0.0.1:9".into()) }).expect("a second node");
    let case = kept(&s).case().expect("a case");
    for round in 0..8 {
        eravon_chain::read::forget_checked();
        let began = std::time::Instant::now();
        facts::ask(&s.d.b.data, &s.d.b.me, &eravon_casepost::host::Want::Case(case.clone()));
        std::thread::sleep(std::time::Duration::from_millis(round * 3));
        s.sh.refresh_for(Cause::Period, None);
        s.quiet();
        assert!(began.elapsed() < std::time::Duration::from_secs(40), "round {round}");
        assert!(matches!(facts::fact_of(&s.d.b.data, &s.d.b.me, &case, 0, false), eravon_casepost::host::Known::Is(_)), "round {round}");
    }
    assert!(s.sh.desk.sh.on(1).is_some_and(|o| o.sync.table == crate::house::shell::Table::Ready), "victim: a seller whose window stands still on old orders within a minute of opening, one of the nodes limited");
}

#[test]
fn a_proof_and_a_sign_in_asked_through_the_desktop_wait_for_the_person_whatever_the_setting_and_are_answered_with_their_own() {
    if !alone(&name("a_proof_and_a_sign_in_asked_through_the_desktop_wait_for_the_person_whatever_the_setting_and_are_answered_with_their_own"), FLAG) {
        return;
    }
    let mut s = Door::open("web-door", Seat::Buyer);
    s.quiet();
    let me = s.d.b.me.to_ascii_lowercase();
    let back = eravon_terms::form::b64url_encode(b"https://market.example/p");
    let tail = format!("n=0123456789abcdef&x={}&back={back}", NOW + 600);
    for (verb, link) in [("address-prove", format!("eravon://prove?a={me}&u=me&{tail}")), ("login-sign", format!("eravon://login?{tail}"))] {
        let now = NOW.to_string();
        let args = [("link", link.as_str()), ("wait", "60"), ("now", now.as_str())];
        let told = s.put(verb, &args);
        s.until("the card stands", |sh| crate::house::approve::awaiting(sh).is_some());
        assert!(!told.done(), "victim: a person whose machine signs a stranger's sign-in because a script asked: {verb}");
        let q = crate::house::approve::awaiting(&s.sh).cloned().expect("waiting");
        let a = crate::house::web::asked(&s.sh, &q.verb, &q.args).expect("its own card");
        assert_eq!((a.site.as_str(), a.address.as_str(), a.login), ("market.example", me.as_str(), verb == "login-sign"));
        crate::house::approve::approve(&mut s.sh);
        let v = s.answered(told);
        assert_eq!((flag(&v, "ok"), word(&v, "address"), word(&v, "site")), (Some(true), me.clone(), "market.example".into()), "{v:?}");
        assert!(word(&v, "back").starts_with("https://market.example/p?eravon_status=") && word(&v, "sig").len() == 132, "{v:?}");
        let told = s.put(verb, &args);
        s.until("the card stands", |sh| crate::house::approve::awaiting(sh).is_some());
        crate::house::approve::decline(&mut s.sh);
        assert_eq!(s.refused(told), "E_APP_DENIED", "declined, nothing is signed");
    }
}

#[test]
fn a_consent_asked_through_the_desktop_goes_as_a_send_does_and_waits_on_its_own_card_when_sends_queue() {
    if !alone(&name("a_consent_asked_through_the_desktop_goes_as_a_send_does_and_waits_on_its_own_card_when_sends_queue"), FLAG) {
        return;
    }
    let mut s = Door::open("consent-door", Seat::Buyer);
    s.ready_to_send();
    s.quiet();
    let me = s.d.b.me.to_ascii_lowercase();
    let back = eravon_terms::form::b64url_encode(b"https://market.example/broker");
    let link = |by: &str| format!("eravon://consent?c=1&a={me}&r=0x{}&b=0x{}&back={back}", "d1".repeat(32), by.repeat(32));
    let sent = s.d.chain.sent();
    let now = NOW.to_string();
    let now = now.as_str();
    let v = s.ask("consent-send", &[("link", &link("d2")), ("wait", "60"), ("now", now)]);
    assert_eq!((flag(&v, "ok"), word(&v, "from"), s.d.chain.sent()), (Some(true), me.clone(), sent + 1), "sent at once, as any other send is: {v:?}");
    assert!(word(&v, "back").ends_with(&format!("eravon_status=consent_sent&eravon_tx={}", word(&v, "tx"))), "{v:?}");
    assert!(eravon_wallet::tx::list(&s.d.b.data, &me).expect("the list").iter().any(|x| x.hash == word(&v, "tx") && x.kind == "consent"), "victim: a broker who cannot find what a command sent");
    s.queue_only();
    let l = link("d3");
    let told = s.put("consent-send", &[("link", &l), ("wait", "60"), ("now", now)]);
    s.until("its card has its fee", |sh| crate::house::approve::awaiting(sh).is_some() && sh.desk.web_consent.as_ref().is_some_and(|u| u.fee.is_some()));
    assert!(!told.done() && s.d.chain.sent() == sent + 1, "nothing goes before the person agrees");
    let q = crate::house::approve::awaiting(&s.sh).cloned().expect("waiting");
    let (asked, held) = crate::house::consent::asked(&s.sh, &q.verb, &q.args).expect("its own card");
    let shown = crate::house::consent::shown(&s.sh, &asked);
    assert_eq!((asked.site.as_str(), held.address.as_str(), asked.by.as_str(), shown.ready), ("market.example", me.as_str(), format!("0x{}", "d3".repeat(32)).as_str(), true));
    crate::house::approve::approve(&mut s.sh);
    let v = s.answered(told);
    assert_eq!((flag(&v, "ok"), s.d.chain.sent()), (Some(true), sent + 2), "{v:?}");
    let l = link("d4");
    let told = s.put("consent-send", &[("link", &l), ("wait", "60"), ("now", now)]);
    s.until("the card stands", |sh| crate::house::approve::awaiting(sh).is_some());
    crate::house::approve::decline(&mut s.sh);
    assert_eq!((s.refused(told), s.d.chain.sent()), ("E_APP_DENIED".to_string(), sent + 2), "declined, nothing is sent");
}

fn paying(tag: &str) -> Door {
    let mut s = Door::open(tag, Seat::Buyer);
    s.ready_to_send();
    crate::house::paylink::by_link::tests::stand(true);
    s
}

fn orders(v: &Value) -> Vec<(String, String, String)> {
    v.member("orders").and_then(|o| o.as_arr()).map(|a| a.iter().map(|x| (word(x, "instance"), word(x, "payTx"), word(x, "state"))).collect()).unwrap_or_default()
}

fn row(k: u64) -> (String, String, String) {
    (format!("0x{k:040x}"), format!("0xa{k}"), "opened".into())
}

#[test]
fn a_link_paid_through_the_door_is_answered_with_its_own_orders_and_leaves_the_windows_page_alone() {
    if !alone(&name("a_link_paid_through_the_door_is_answered_with_its_own_orders_and_leaves_the_windows_page_alone"), FLAG) {
        return;
    }
    let mut s = paying("pay-door");
    let link = crate::house::paylink::by_link::tests::link();
    let page = crate::house::paylink::PayLink { link: "eravon://theirs".into(), page: 9_000_001, count: 4, ..Default::default() };
    s.sh.desk.sh.paylink = Some(page);
    let quote = s.ask("link-pay", &[("link", &link)]);
    assert_eq!((flag(&quote, "ok"), word(&quote, "total"), quote.member("orders").is_none()), (Some(true), "5".into(), true), "a price is asked and nothing is paid: {quote:?}");
    let one = s.ask("link-pay", &[("link", &link), ("send", "true")]);
    assert_eq!((flag(&one, "ok"), orders(&one)), (Some(true), vec![row(1)]), "victim: a script that pays a link through the desktop and is refused: {one:?}");
    s.ready_to_send();
    let two = s.ask("link-pay", &[("link", &link), ("count", "2"), ("send", "true")]);
    assert_eq!((flag(&two, "ok"), orders(&two)), (Some(true), vec![row(1), row(2)]), "{two:?}");
    let live = s.sh.desk.sh.paylink.as_ref().expect("the window's page stays");
    assert_eq!((live.link.as_str(), live.count, live.paid.is_none()), ("eravon://theirs", 4, true), "victim: a person whose open payment page is replaced by a script's");
    let bad = s.ask("link-pay", &[("link", &link), ("count", "0")]);
    assert_eq!(word(&bad, "downToken"), eravon_cli::deskops::launch::E_COUNT_FORM, "{bad:?}");
}

#[test]
fn a_link_paid_through_the_door_while_the_window_is_paying_is_refused_by_name() {
    if !alone(&name("a_link_paid_through_the_door_while_the_window_is_paying_is_refused_by_name"), FLAG) {
        return;
    }
    let mut s = paying("pay-busy");
    let link = crate::house::paylink::by_link::tests::link();
    s.sh.desk.acting = Some(Step::PlPay);
    let (go, wait) = std::sync::mpsc::channel::<()>();
    assert!(s.sh.house_spawn(Kind::PayLink, crate::house::desk::Site::Page, crate::house::flow::Ask::Asked, move |_| {
        let _ = wait.recv();
        crate::house::landed::Landed::Sync(None, None)
    }));
    s.sh.desk.acting = None;
    let v = s.ask("link-pay", &[("link", &link), ("send", "true")]);
    let _ = go.send(());
    assert_eq!((flag(&v, "ok"), word(&v, "downToken")), (Some(false), "E_IN_FLIGHT".into()), "{v:?}");
}

#[test]
fn asking_for_a_refund_reads_the_stage_of_the_case_and_none_of_its_records() {
    if !alone(&name("asking_for_a_refund_reads_the_stage_of_the_case_and_none_of_its_records"), FLAG) {
        return;
    }
    let d = super::evidence_live::Desk::new("refund-stage", Seat::Buyer);
    let (data, me) = (&d.b.data, &d.b.me);
    let w = crate::house::orders::wire_on(data, me, 1).expect("a wire");
    let _a = eravon_chain::action::open(None);
    let case = facts::load_case(data, me, Some(1), case_at()).expect("the case").case_id;
    let asked = |f: &dyn Fn() -> Result<(), (String, String)>| {
        d.chain.on(|t| t.logs.clear());
        let got = f();
        (got, d.chain.on(|t| t.logs.len()))
    };
    let (stage, n) = asked(&|| eravon_dispute::refund::dispute_open(&crate::house::orders::sw(&w), case_at(), &case));
    assert!(stage.is_err_and(|(n, _)| n == "E_DISPUTE_WINDOW"), "this case is past asking");
    assert_eq!(n, 0, "victim: a buyer whose refund is refused because a node will not hand over the records of a case, and the window runs out");
    let (_, n) = asked(&|| eravon_cli::after_company::refund_fee(&w, case_at(), &case, me).map(|_| ()));
    assert_eq!(n, 0, "nor does the fee need them");
}

#[test]
fn a_refund_whose_second_transaction_would_be_refused_sends_no_fee_first() {
    if !alone(&name("a_refund_whose_second_transaction_would_be_refused_sends_no_fee_first"), FLAG) {
        return;
    }
    let d = super::evidence_live::Desk::new("refund-two", Seat::Buyer);
    let (data, me) = (&d.b.data, &d.b.me);
    let w = crate::house::orders::wire_on(data, me, 1).expect("a wire");
    let case_id = facts::load_case(data, me, Some(1), case_at()).expect("the case").case_id;
    let other = format!("0x{}", "0d".repeat(20));
    d.chain.on(|t| (t.phase, t.fee, t.paid, t.stage_buyer) = (Some(2), 900, vec![(me.to_ascii_lowercase(), 5_000)], Some(other)));
    let ask = || {
        let _a = eravon_chain::action::open(None);
        let sw = crate::house::orders::sw(&w);
        let v = eravon_dispute::view::case_now(&sw, case_at(), &case_id).expect("the case reads");
        let c = eravon_after::act::Case { instance: case_at().into(), case_id: case_id.clone(), buyer_key: me.clone(), token: v.token.clone(), seller: address(&super::bench::SELLER), access: eravon_after::act::Access::Key, pack: None, chain: Some(v), handed: false };
        let by = eravon_after::act::By { s: &d.b.session, me, writer: "t", still: &|| true };
        eravon_after::act::dispute(&w, &by, &c)
    };
    let refused = ask().expect_err("the refund itself is another key's to ask");
    assert!(refused.detail.contains("NotCurrent"), "{refused:?}");
    assert_eq!(d.chain.sent(), 0, "victim: a buyer whose court fee went to an account that then refuses the refund");
    d.chain.on(|t| t.stage_buyer = None);
    let went = ask();
    assert_eq!(d.chain.sent(), 2, "both pass the gate: the fee, then the refund: {went:?}");
}

#[test]
fn a_case_kept_at_an_address_its_id_does_not_derive_is_not_taken_from_the_shelf() {
    if !alone(&name("a_case_kept_at_an_address_its_id_does_not_derive_is_not_taken_from_the_shelf"), FLAG) {
        return;
    }
    let d = super::evidence_live::Desk::new("kept-stray", Seat::Buyer);
    let (data, me) = (&d.b.data, &d.b.me);
    let mut f = facts::load_case(data, me, Some(1), case_at()).expect("the case");
    f.venue = format!("0x{}", "aa".repeat(20));
    facts::keep_case(data, me, &f).expect("kept as an older version did");
    assert!(facts::load_case(data, me, Some(1), &f.venue).is_none() && facts::load_case(data, me, None, &f.venue).is_none(), "victim: one upgrading with a forged case on the shelf that says who may write to them");
    assert!(facts::load_case(data, me, Some(1), case_at()).is_some());
    let was = format!("0x{}", "ab".repeat(20));
    d.chain.on(|t| (t.placed, t.former) = (Some(f.venue.clone()), Some(was.clone())));
    let w = crate::house::orders::wire_on(data, me, 1).expect("a wire");
    let sw = crate::house::orders::sw(&w);
    let _a = eravon_chain::action::open(None);
    let own = format!("0x{}", "41".repeat(32));
    for (what, at, case) in [
        ("the standard's code under a number of its own", &f.venue, &own),
        ("the standard's code under a real case's number", &f.venue, &f.case_id),
        ("the former standard's code under a number of its own", &was, &own),
        ("the former standard's code under a real case's number", &was, &f.case_id),
    ] {
        assert!(matches!(eravon_dispute::view::post_read(&sw, at, case), Ok(None)), "{what}; victim: one whose machine asks the node again and again about a letter from an account that is no case");
        let row = eravon_dispute::view::case_if_deployed(&sw, at, case, 0);
        assert_eq!(row.map(|v| v.is_some()).map_err(|(n, _)| n), Err("E_A1_CODEHASH".to_string()), "{what}; victim: one whose order list shows what a forged account says of itself");
    }
    assert!(matches!(eravon_dispute::view::post_read(&sw, case_at(), &f.case_id), Ok(Some(_))));
    assert!(matches!(eravon_dispute::view::case_if_deployed(&sw, case_at(), &f.case_id, 0), Ok(Some(_))));
}

#[test]
fn an_order_pasted_for_an_account_that_is_no_case_stands_in_the_list_with_nothing_the_account_says() {
    use eravon_watch::order::{self, Order, State};
    if !alone(&name("an_order_pasted_for_an_account_that_is_no_case_stands_in_the_list_with_nothing_the_account_says"), FLAG) {
        return;
    }
    let d = super::evidence_live::Desk::new("list-stray", Seat::Seller);
    let (data, me) = (&d.b.data, &d.b.me);
    let real = facts::load_case(data, me, Some(1), case_at()).expect("the case").case_id;
    let own = format!("0x{}", "41".repeat(32));
    let (now, was) = (format!("0x{}", "aa".repeat(20)), format!("0x{}", "ab".repeat(20)));
    d.chain.on(|t| (t.placed, t.former) = (Some(now.clone()), Some(was.clone())));
    let read = |at: &str, case: &str| {
        let none = String::new;
        let mut o = Order { id: "kept".into(), case_id: case.into(), instance: at.into(), buyer_key: format!("0x{}", "33".repeat(20)), buyer_payout: none(), verdict: "RECEIPT_BOUND".into(), token: none(), need: "1000".into(), open_by: NOW + 60, candidate: 0, expiry: NOW + 600, state: State::Deployed, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: "paste".into(), opened: 0x30, extra: Vec::new() };
        o.set_chain(1);
        order::save(data, "t", NOW, me, &o, &[]).expect("kept");
        let w = crate::house::orders::wire_on(data, me, 1).expect("a wire");
        let _a = eravon_chain::action::open(None);
        let t = eravon_orders::table::table_at(data, me, eravon_scan::scan::Side::Seller, &crate::house::orders::sw(&w), NOW).expect("the list");
        let row = t.rows.iter().find(|r| r.instance.eq_ignore_ascii_case(at)).expect("the order is in the list");
        (row.status.as_ref().map(|s| s.word).map_err(|(n, _)| n.clone()), row.chain.is_some())
    };
    for (what, at, case) in [
        ("the standard's code under a number of its own", &now, &own),
        ("the standard's code under a real case's number", &now, &real),
        ("the former standard's code under a number of its own", &was, &own),
        ("the former standard's code under a real case's number", &was, &real),
    ] {
        assert_eq!(read(at, case), (Err("E_A1_CODEHASH".to_string()), false), "{what}; victim: a seller whose list shows a sale as paid and open on the word of an account that is no case");
    }
    let (status, chain) = read(case_at(), &real);
    assert!(status.is_ok() && chain, "the case itself is read: {status:?}");
}

#[test]
fn showing_an_order_from_the_command_line_reads_its_records_from_the_block_the_case_opened_in() {
    if !alone(&name("showing_an_order_from_the_command_line_reads_its_records_from_the_block_the_case_opened_in"), FLAG) {
        return;
    }
    let d = super::evidence_live::Desk::new("show-from", Seat::Buyer);
    let (data, block) = (d.b.data.clone(), 1_000_000);
    d.chain.on(|t| (t.opened, t.mined) = (Some(block), block + 100));
    let now = NOW.to_string();
    let flags = eravon_cli::shared::Flags::named(&[("instance", case_at()), ("data", &data), ("writer", "t"), ("now", &now), ("passcode", super::bench::PIN)]);
    let v = eravon_cli::buyer::run("show", &flags).expect("shown");
    let said = String::from_utf8_lossy(&eravon_literals::json::write(&v)).into_owned();
    assert!(said.contains("\"history\":[{") && said.contains("Opened"), "{said}");
    let from: Vec<u64> = d.chain.on(|t| t.logs.iter().filter(|b| b.contains(case_at())).filter_map(|b| b.split("\"fromblock\":\"0x").nth(1)?.split('"').next().and_then(|x| u64::from_str_radix(x, 16).ok())).collect());
    let w = crate::house::orders::wire_on(&data, &d.b.me, 1).expect("a wire");
    let first = eravon_chain::read::instance_from(&w.table, block);
    assert!(!from.is_empty() && first > 0 && from.iter().all(|b| *b >= first), "victim: a buyer with no log index whose order is refused because its records are asked for from the chain's first block: {from:?}, opened at {block}");
}

#[test]
fn a_delivery_claimed_and_not_yet_in_a_block_is_kept_for_the_judge() {
    if !alone("house::post::seat_live::a_delivery_claimed_and_not_yet_in_a_block_is_kept_for_the_judge", FLAG) {
        return;
    }
    let mut s = Door::open("claim-held", Seat::Seller);
    let (case, me) = (format!("0x{:0>64}", "7"), s.d.b.me.clone());
    let at = {
        use eravon_literals::constants as c;
        use eravon_terms::derive as d;
        d::create2(c::PUBLIC_DEPLOYER, &eravon_standard::order::b32_of("case", &case).expect("a case id"), &d::keccak(&d::initcode(c::STANDARD_TABLE.logic))).to_ascii_lowercase()
    };
    s.d.chain.on(|t| (t.phase, t.placed) = (Some(1), Some(at.clone())));
    s.d.chain.hold();
    let work = s.d.b.root.join("work");
    std::fs::create_dir_all(&work).expect("a folder");
    std::fs::write(work.join("work.txt"), b"the work").expect("a file");
    s.ready_to_send();
    let said = s.ask("claim", &[("address", &me), ("instance", &at), ("case", &case), ("manifest-dir", &work.display().to_string()), ("send", "true"), ("wait", "1"), ("now", &NOW.to_string())]);
    assert_eq!(s.d.chain.sent(), 1, "one transaction left: {said:?}");
    let kept = eravon_dispute::outbox::list(&s.d.b.data, &s.d.b.me).expect("the outbox");
    assert_eq!(kept.iter().map(|x| (x.from.as_str(), x.state.as_str())).collect::<Vec<_>>(), vec![("delivery", "held")], "victim: a seller whose claim was slow to land, and whose files never reach the judge once it is disputed: {said:?}");
}

#[test]
fn a_delivery_kept_at_signing_goes_to_the_judge_only_once_the_chain_took_the_claim() {
    if !alone("house::post::seat_live::a_delivery_kept_at_signing_goes_to_the_judge_only_once_the_chain_took_the_claim", FLAG) {
        return;
    }
    let mut s = opened("claim-judged", Seat::Seller);
    let work = s.d.b.root.join("work");
    std::fs::create_dir_all(&work).expect("a folder");
    std::fs::write(work.join("work.txt"), b"the work").expect("a file");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    let (items, origins) = eravon_dispute::evidence::items("", None, None, Some(&work.display().to_string())).expect("the files");
    let sheet = eravon_dispute::evidence::sheet_for(items, origins, &me, case_at(), &kept(&s).case_id, 1, &format!("0x{}", "ee".repeat(20)), None).expect("a manifest");
    let held = eravon_dispute::seal::held(&sheet.origins, &sheet.bytes).expect("the originals read");
    let x = eravon_dispute::outbox::hold_delivery(&data, crate::house::seam::WRITER, NOW, &me, case_at(), 1, &kept(&s).case_id, &held).expect("held as it is signed");
    let now = |s: &Door| eravon_dispute::outbox::list(&s.d.b.data, &s.d.b.me).expect("the outbox").into_iter().find(|y| y.id == x.id).expect("the record");
    for _ in 0..2 {
        read_round(&mut s);
        s.quiet();
    }
    assert_eq!((now(&s).state.as_str(), now(&s).why.as_str()), ("held", ""), "victim: a judge handed a delivery the chain never took");
    s.d.chain.on(|t| t.claims.push(x.manifest.clone()));
    let end = std::time::Instant::now() + std::time::Duration::from_secs(40);
    while now(&s).state == "held" {
        assert!(std::time::Instant::now() < end, "victim: a seller whose claim landed late and whose files never leave for the judge: {:?}", now(&s).why);
        read_round(&mut s);
    }
}
