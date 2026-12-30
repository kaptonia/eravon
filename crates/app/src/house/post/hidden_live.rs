use super::bench::{address, case_at, JUDGE, NOW};
use super::bench_live::FLAG;
use super::door_live::{alone, flag, word, Door};
use super::page::Outgoing;
use eravon::json::Value;
use eravon_casepost::hidden::{self, Before, Hide, Of};
use eravon_casepost::host::InTurn;
use eravon_casepost::post::{self, Entry};
use eravon_store::vault::Seat;

fn name(t: &str) -> String {
    format!("house::post::hidden_live::{t}")
}

fn rows(v: &Value, k: &str) -> Vec<Value> {
    v.member(k).and_then(|x| x.as_arr()).cloned().unwrap_or_default()
}

fn state(v: &Value, seat: &str) -> String {
    rows(v, "to").iter().find(|r| word(r, "seat") == seat).map(|r| word(r, "state")).unwrap_or_default()
}

fn hidden_of(v: &Value) -> Option<(String, Option<bool>)> {
    v.member("hidden").map(|h| (word(h, "of"), flag(h, "content")))
}

fn told(s: &Door, id: &str, seat: &str) -> String {
    s.d.b.book_here().told(id).into_iter().find(|d| d.seat == seat).map(|d| d.state).unwrap_or_default()
}

fn settled(s: &mut Door, id: &str) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while s.d.b.book_here().told(id).iter().any(|d| d.state == post::SENDING) {
        assert!(std::time::Instant::now() < end, "{:?}", s.d.b.book_here().told(id));
        s.frame();
    }
    s.quiet();
}

fn arrive(s: &mut Door) {
    s.d.b.pull_here();
    super::listen::bump();
    s.quiet();
}

fn seller_hides(s: &Door, text: &str, file: Option<(String, Vec<u8>)>) -> String {
    let b = &s.d.b;
    let of = if file.is_some() { Of::File } else { Of::Message };
    let e = Entry::note("all", text, file).hidden(Some(Hide { of, before: Before::default() }));
    let id = post::enter(&b.seller, &b.seller.me, &b.seller.case(), e).expect("entered").id;
    assert!(post::deliver(&b.seller, &b.seller.me, &b.seller.case(), &id, &InTurn).expect("sent").out().reached());
    id
}

#[test]
fn a_hidden_message_is_one_message_to_both_parties_and_only_a_mark_to_the_judge() {
    if !alone(&name("a_hidden_message_is_one_message_to_both_parties_and_only_a_mark_to_the_judge"), FLAG) {
        return;
    }
    let mut s = Door::open("hidden-both", Seat::Buyer);
    s.d.chain.on(|t| t.phase = Some(1));
    s.d.b.judge().setup(true).expect("the judge is set up");
    s.quiet();
    let line = [("instance", case_at()), ("line", "all")];
    let sent = s.ask("message-send", &[line[0], line[1], ("text", "门禁码 4471"), ("hidden", "true")]);
    assert_eq!((flag(&sent, "ok"), flag(&sent, "judgeReads"), hidden_of(&sent)), (Some(true), Some(false), Some(("message".into(), Some(true)))), "{sent:?}");
    assert_eq!((state(&sent, "seller").as_str(), state(&sent, "judge").as_str()), ("sending", "waiting"), "the open window answers once it is kept: {sent:?}");
    let id = word(&sent, "id");
    settled(&mut s, &id);
    assert_eq!((told(&s, &id, "seller").as_str(), told(&s, &id, "judge").as_str()), ("delivered", "delivered"));
    let open = s.ask("message-send", &[line[0], line[1], ("text", "不隐藏的一句")]);
    assert_eq!((flag(&open, "judgeReads"), hidden_of(&open)), (Some(true), None), "ordinary words are read by the judge as before: {open:?}");
    settled(&mut s, &word(&open, "id"));

    let judged: Vec<String> = s.d.b.judge().pull(&s.d.b.chain.reading()).expect("the judge pulls").into_iter().map(|k| k.letter.event.content).collect();
    assert_eq!(judged.len(), 2, "{judged:?}");
    assert!(judged.iter().any(|t| t == "不隐藏的一句") && judged.iter().all(|t| !t.contains("4471")), "victim: a buyer who hid a door code from the judge: {judged:?}");
    let mark = judged.iter().find(|t| hidden::read(t).is_some()).expect("a mark");
    assert!(mark.starts_with("发送了一条对判官隐藏的消息(对判官隐藏) Hidden from the judge: message\n指纹 Fingerprint: "), "{mark}");

    let id = seller_hides(&s, "", Some(("设计稿.zip".into(), b"PK the goods".to_vec())));
    arrive(&mut s);
    let list = s.ask("message-list", &line);
    let all = rows(&list, "messages");
    let texts: Vec<(String, String, Option<(String, Option<bool>)>)> = all.iter().filter(|m| word(m, "kind") != "system").map(|m| (word(m, "id"), word(m, "kind"), hidden_of(m))).collect();
    assert_eq!(texts.len(), 3, "victim: a buyer who reads every hidden message twice: {texts:?}");
    assert_eq!(texts.iter().find(|(i, _, _)| *i == id).map(|(_, k, h)| (k.as_str(), h.clone())), Some(("file", Some(("file".into(), Some(true))))));
    let lines = s.ask("message-lines", &line[..1]);
    assert_eq!((lines.member("unread").cloned(), flag(&lines, "judgeAccepted"), flag(&lines, "awaitsDelivery")), (Some(Value::Int(1)), Some(true), Some(true)), "victim: a buyer whose badge says 2 and shows one: {lines:?}");
    let inbox = s.ask("message-inbox", &[]);
    let last = rows(&inbox, "conversations").first().and_then(|c| c.member("last").cloned()).expect("a conversation");
    assert_eq!((word(&last, "say"), word(&last, "kind")), ("设计稿.zip".to_string(), "file".to_string()));
    s.quiet();
    super::listen::poke();
    let now = super::listen::generation();
    s.until("the inbox is read behind the page", |sh| sh.desk.post.inbox_gen.is_some_and(|g| g >= now));
    s.quiet();
    let notes: Vec<String> = s.sh.desk.remind.iter().map(|r| r.say.clone()).collect();
    assert!(notes.len() <= 1 && notes.iter().all(|n| !n.contains("Hidden from")), "one letter, one notice: {notes:?}");
}

#[test]
fn a_mark_whose_content_never_came_says_so_and_is_no_delivery_in_messages() {
    if !alone(&name("a_mark_whose_content_never_came_says_so_and_is_no_delivery_in_messages"), FLAG) {
        return;
    }
    let mut s = Door::open("hidden-lost", Seat::Buyer);
    let words = hidden::write(&hidden::Mark { of: Of::File, print: [7; 32] }, &Before::default()).expect("written");
    post::send(&s.d.b.seller, &s.d.b.seller.me, &s.d.b.seller.case(), "all", &words, None).expect("a mark alone");
    arrive(&mut s);
    let list = s.ask("message-list", &[("instance", case_at()), ("line", "all")]);
    let row = rows(&list, "messages").into_iter().find(|m| word(m, "kind") == "text").expect("the mark is shown");
    assert_eq!(hidden_of(&row), Some(("file".into(), Some(false))), "victim: a buyer the judge believes was sent the goods, and who is not told: {row:?}");
    let inbox = s.ask("message-inbox", &[]);
    let last = rows(&inbox, "conversations").first().and_then(|c| c.member("last").cloned()).expect("a conversation");
    assert_eq!(word(&last, "say"), "发送了文件 · 内容未收到");
    s.quiet();
    let wrote = |s: &Door| super::seller_wrote(&s.d.b.data, &s.d.b.me, case_at(), &s.d.b.seller.me);
    assert!(!wrote(&s), "victim: a buyer sent to Messages for goods that are not there");
    let id = word(&row, "id");
    let paper = s.ask("message-evidence", &[("instance", case_at()), ("messages", &id)]);
    assert_eq!(word(&paper, "downToken"), super::ops::E_NOT_FILE, "a mark proves nothing by itself: {paper:?}");
    seller_hides(&s, "CODE-1", None);
    s.d.b.pull_here();
    super::listen::bump();
    assert!(wrote(&s), "the content came");
}

#[test]
fn before_a_judge_accepts_nothing_hidden_is_kept_and_a_seller_file_is_hidden_by_default_once_delivery_is_due() {
    if !alone(&name("before_a_judge_accepts_nothing_hidden_is_kept_and_a_seller_file_is_hidden_by_default_once_delivery_is_due"), FLAG) {
        return;
    }
    let mut s = Door::open("hidden-gate", Seat::Seller);
    let at = s.d.b.root.join("成品.zip");
    std::fs::write(&at, b"PK").expect("a file");
    let at = at.display().to_string();
    let line = [("instance", case_at()), ("line", "all")];
    s.d.chain.on(|t| (t.phase, t.seats[0].2) = (Some(1), 0));
    for (verb, more) in [("message-send", ("text", "x")), ("message-send-file", ("file", at.as_str()))] {
        let v = s.ask(verb, &[line[0], line[1], more, ("hidden", "true")]);
        assert_eq!(word(&v, "downToken"), eravon_casepost::refuse::HIDDEN_NO_JUDGE, "victim: a party who can never prove what was sent: {v:?}");
    }
    assert!(s.d.b.book_here().entries.is_empty(), "nothing is kept");
    let plain = s.ask("message-send-file", &[line[0], line[1], ("file", &at)]);
    assert_eq!((flag(&plain, "ok"), flag(&plain, "judgeReads")), (Some(true), Some(true)), "no judge yet: a file goes as it always did: {plain:?}");
    s.d.chain.on(|t| t.seats[0].2 = 1);
    let usual = s.ask("message-send-file", &[line[0], line[1], ("file", &at)]);
    assert_eq!((flag(&usual, "judgeReads"), hidden_of(&usual)), (Some(false), Some(("file".into(), Some(true)))), "victim: a seller whose goods reach the judge unasked: {usual:?}");
    let told = s.ask("message-send-file", &[line[0], line[1], ("file", &at), ("hidden", "false")]);
    assert_eq!(flag(&told, "judgeReads"), Some(true), "said outright, it is shown: {told:?}");
    let words = s.ask("message-send", &[line[0], line[1], ("text", "快好了")]);
    assert_eq!(flag(&words, "judgeReads"), Some(true), "words are not hidden by default: {words:?}");
    let private = s.ask("message-send", &[line[0], ("line", "judge"), ("text", "x"), ("hidden", "true")]);
    assert_eq!(word(&private, "downToken"), eravon_casepost::refuse::HIDDEN_LINE, "{private:?}");
    let odd = s.ask("message-send", &[line[0], line[1], ("text", "x"), ("hidden", "yes")]);
    assert_eq!(flag(&odd, "ok"), Some(false), "{odd:?}");
    assert_ne!(address(&JUDGE), s.d.b.me);
}

#[test]
fn words_that_come_back_keep_whether_they_were_hidden_and_never_join_words_that_were_not() {
    if !alone(&name("words_that_come_back_keep_whether_they_were_hidden_and_never_join_words_that_were_not"), FLAG) {
        return;
    }
    let mut s = Door::open("hidden-held", Seat::Buyer);
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    let o = |text: &str, hidden: bool| Outgoing { instance: case_at().into(), line: "all".into(), text: text.into(), hidden: Some(hidden) };
    for x in [o("甲", true), o("乙", false), o("丙", true)] {
        super::held::hold(&data, &me, NOW, &x).expect("held");
    }
    s.sh.desk.post = Default::default();
    super::page::back(&mut s.sh, case_at());
    assert_eq!(s.sh.desk.post.unsent, vec![o("甲\n丙", true), o("乙", false)], "victim: a buyer who pressed send with the judge kept out, closes the program, and presses again with the judge reading");
    let first = s.sh.desk.post.unsent.remove(0);
    super::page::took(&mut s.sh, &first);
    assert_eq!(super::held::left(&data, &me, case_at()), vec![o("乙", false)], "taking the hidden words leaves the others on disk");
    super::page::kept_words(&mut s.sh, o("丁", true), Some("E_MSG_HIDDEN_NO_JUDGE: x"));
    assert_eq!(s.sh.desk.post.unsent, vec![o("乙", false), o("丁", true)]);
    assert!(s.sh.desk.post.unsent_said.contains("判官尚未接单"), "{}", s.sh.desk.post.unsent_said);
    super::page::kept_words(&mut s.sh, o("戊", false), None);
    assert_eq!(s.sh.desk.post.unsent, vec![o("乙", false), o("丁", true)], "victim: a buyer whose words that came back are gone because another message went out");
    let shown = crate::house::handset::shown_out(&s.sh, "post");
    s.sh.desk.post.instance = case_at().into();
    let here = crate::house::handset::shown_out(&s.sh, "post");
    assert_eq!((super::rows::text(&shown, "unsent"), super::rows::text(&here, "unsent"), super::rows::flag(&here, "unsentHidden")), (String::new(), "乙".to_string(), false));
    s.sh.desk.post.stand_on(case_at(), "judge");
    let judge = crate::house::handset::shown_out(&s.sh, "post");
    assert_eq!((super::rows::text(&judge, "unsent"), super::rows::text(&judge, "unsentSaid")), (String::new(), String::new()), "victim: a buyer on the phone whose hidden words stand in the judge's own box");
    s.sh.desk.post.stand_on(case_at(), "all");
    s.quiet();
    s.d.chain.on(|t| t.down = true);
    let again = |s: &mut Door, more: &[(&str, &str)]| {
        let args = [&[("instance", case_at()), ("line", "all")], more].concat();
        let _ = crate::house::exec::run(&mut s.sh, &crate::house::act::Act::with(crate::house::action::Action::MsgSend, &args));
    };
    s.sh.desk.post.unsent = vec![o("丁", true)];
    again(&mut s, &[("text", "丁,补一句"), ("hidden", "true"), ("back", "丁"), ("back-hidden", "true")]);
    assert_eq!(s.sh.desk.post.unsent, vec![], "victim: a buyer on the phone who edits what came back and finds the old words there again");
    s.until("it is refused", |sh| !sh.desk.post.unsent.is_empty());
    assert_eq!(s.sh.desk.post.unsent, vec![o("丁,补一句", true)], "and it is still hidden");
}

#[test]
fn a_file_goes_public_only_when_the_order_was_read_and_no_first_miss_on_the_chain_counts_as_a_reading() {
    if !alone(&name("a_file_goes_public_only_when_the_order_was_read_and_no_first_miss_on_the_chain_counts_as_a_reading"), FLAG) {
        return;
    }
    let mut s = Door::open("hidden-first-miss", Seat::Seller);
    s.d.chain.on(|t| t.phase = Some(1));
    let at = s.d.b.root.join("成品.zip");
    std::fs::write(&at, b"PK").expect("a file");
    let at = at.display().to_string();
    let with = [("instance", case_at()), ("line", "all"), ("file", at.as_str()), ("text", "成品在这里")];
    s.quiet();
    s.sh.post_unlisten();
    s.d.chain.on(|t| (t.down, t.asked) = (true, 0));
    assert!(super::facts::read_case(&s.d.b.data, &s.d.b.me, 1, case_at(), None, false).is_err());
    s.d.chain.on(|t| (t.down, t.misses) = (false, t.asked));
    let missed = s.ask("message-send-file", &with);
    assert_eq!(s.d.chain.on(|t| t.misses), 0, "the first read met the miss");
    assert_eq!(word(&missed, "downToken"), super::ops::E_CHAIN_UNREAD, "victim: a seller whose goods the judge gets because one request to a node was lost: {missed:?}");
    assert!(s.d.b.book_here().entries.is_empty(), "nothing is kept");
    let back = s.sh.desk.post.unsent.clone();
    assert_eq!(back.iter().map(|u| (u.text.as_str(), u.hidden)).collect::<Vec<_>>(), [("成品在这里", Some(true))], "what was not settled comes back hidden");
    let sent = s.ask("message-send-file", &with);
    assert_eq!((flag(&sent, "judgeReads"), hidden_of(&sent)), (Some(false), Some(("file".into(), Some(true)))), "{sent:?}");
}

#[test]
fn the_judge_waiting_to_be_told_reads_so_on_every_face_and_is_no_failure() {
    if !alone(&name("the_judge_waiting_to_be_told_reads_so_on_every_face_and_is_no_failure"), FLAG) {
        return;
    }
    let mut s = Door::open("hidden-waits", Seat::Buyer);
    s.d.b.judge().setup(true).expect("the judge is set up");
    s.d.b.refusing(&[s.d.b.seller_key()]);
    s.quiet();
    let line = [("instance", case_at()), ("line", "all")];
    let v = s.ask("message-send", &[line[0], line[1], ("text", "门禁码"), ("hidden", "true")]);
    let id = word(&v, "id");
    settled(&mut s, &id);
    assert_eq!((told(&s, &id, "seller").as_str(), told(&s, &id, "judge").as_str()), ("failed", "waiting"), "{v:?}");
    let list = s.ask("message-list", &line);
    let row = rows(&list, "messages").into_iter().find(|m| word(m, "text") == "门禁码").expect("kept");
    let to = rows(row.member("delivery").expect("its delivery"), "to");
    let judge = to.iter().find(|r| word(r, "seat") == "judge").expect("the judge's row");
    assert_eq!((word(judge, "line").as_str(), word(judge, "said").as_str(), flag(judge, "resend"), flag(judge, "hard")), ("卖家收到后再告知判官", "", Some(false), Some(false)), "victim: a buyer told the judge could not be reached: {judge:?}");
    assert!(s.d.b.judge().pull(&s.d.b.chain.reading()).expect("pulled").is_empty(), "the judge is not told yet");
    s.d.b.refusing(&[]);
    let again = s.ask("message-resend", &[line[0], ("message", &id)]);
    assert_eq!(flag(&again, "ok"), Some(true), "{again:?}");
    settled(&mut s, &id);
    assert_eq!((told(&s, &id, "seller").as_str(), told(&s, &id, "judge").as_str()), ("delivered", "delivered"));
}

#[test]
fn while_the_other_party_is_away_no_round_asks_the_chain_for_the_judges_half() {
    if !alone(&name("while_the_other_party_is_away_no_round_asks_the_chain_for_the_judges_half"), FLAG) {
        return;
    }
    let d = super::evidence_live::Desk::new("hidden-idle", Seat::Buyer);
    let (data, me) = (d.b.data.clone(), d.b.me.clone());
    d.b.refusing(&[d.b.seller_key()]);
    let c = super::case_ref(&data, &me, Seat::Buyer, case_at()).expect("the case");
    let x = super::ops::Sending { s: &d.b.session, data: &data, me: &me, now: NOW, inline: true };
    let e = super::ops::enter(&x, &c, "all", "门禁码", None, super::hidden::Hiding::As(Of::Message)).expect("kept");
    let o = super::ops::deliver(&x, &c, &e.id).expect("tried").out();
    assert_eq!(o.to.iter().map(|r| (r.seat.as_str(), r.state.as_str())).collect::<Vec<_>>(), [("seller", post::FAILED), ("judge", post::WAITING)]);
    let asked = d.chain.on(|t| t.asked);
    let home = super::ops::Home { inline: true, ..super::ops::laid(Some(&d.b.session), &data, NOW, true) };
    for _ in 0..5 {
        assert_eq!(post::resume(&home, &me, &InTurn), 0);
    }
    assert_eq!(d.chain.on(|t| t.asked), asked, "victim: a buyer whose machine asks the chain every round while the seller is away");
    d.b.refusing(&[]);
    let again = super::ops::resend(&x, &c, &e.id, None).expect("resent").sent.out();
    assert!(again.to.iter().all(|r| r.seat == "judge" || r.done()), "{:?}", again.to);
}
