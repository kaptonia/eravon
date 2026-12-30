use super::autoship::{self, Round};
use super::bench::{case_at, Bench, NOW};
use super::bench_live::FLAG;
use super::door_live::{alone, flag, word, Door};
use super::ops::Sending;
use super::ship::{self, Seen, Ships, State};
use eravon::json::Value;
use eravon_casepost::post;
use eravon_cli::deskops::buyerpage::{keep_ship, Ship};
use eravon_orders::shipto;
use eravon_shipto::Address;
use eravon_store::vault::Seat;

const STREET: &str = "科苑南路 88 号 3 栋";
const PHONE: &str = "+86 138 0013 8000";

const HOME: &[(&str, &str)] = &[("label", "家"), ("name", "林小满"), ("country", "CN"), ("phone", PHONE), ("region", "Guangdong"), ("city", "深圳市"), ("district", "南山区"), ("line1", STREET), ("line2", "1201 室"), ("postcode", "518057"), ("note", "放丰巢柜: Name: 别人")];
const WORK: &[(&str, &str)] = &[("label", "办公室"), ("name", "Xiaoman Lin"), ("country", "de"), ("phone", "30 1234 5678"), ("city", "Berlin"), ("line1", "Oranienstraße 25"), ("postcode", "10999")];

fn name(t: &str) -> String {
    format!("house::post::ship_live::{t}")
}

fn rows(v: &Value, k: &str) -> Vec<Value> {
    v.member(k).and_then(|x| x.as_arr()).cloned().unwrap_or_default()
}

fn whole(v: &Value) -> String {
    format!("{v:?}")
}

fn code(v: &Value) -> String {
    word(v, "downToken")
}

fn ready(tag: &str) -> Door {
    let mut s = Door::open(tag, Seat::Buyer);
    s.d.chain.on(|t| t.phase = Some(1));
    s.d.b.judge().setup(true).expect("the judge is set up");
    s.quiet();
    read_again(&s);
    s
}

fn read_again(s: &Door) {
    super::facts::read_case(&s.d.b.data, &s.d.b.me, 1, case_at(), None, false).expect("the order is read");
    super::listen::bump();
}

fn settled(s: &mut Door, id: &str) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while s.d.b.book_here().told(id).iter().any(|d| matches!(d.state.as_str(), post::SENDING | post::WAITING)) {
        assert!(std::time::Instant::now() < end, "{:?}", s.d.b.book_here().told(id));
        s.frame();
    }
    s.quiet();
}

fn letters(s: &Door) -> usize {
    s.d.b.book_here().entries.iter().filter(|e| e.mine && eravon_shipto::read(&e.letter.content).is_some()).count()
}

#[test]
fn an_address_is_held_to_its_country_listed_without_its_street_and_told_in_full_only_when_asked_for_by_name() {
    if !alone(&name("an_address_is_held_to_its_country_listed_without_its_street_and_told_in_full_only_when_asked_for_by_name"), FLAG) {
        return;
    }
    let mut s = Door::open("ship-book", Seat::Buyer);
    let kept = s.ask("shipto-add", HOME);
    assert_eq!((flag(&kept, "ok"), word(&kept, "label").as_str()), (Some(true), "家"), "{kept:?}");
    let list = s.ask("shipto-list", &[]);
    let said = whole(&list);
    for full in [STREET, "1201 室", "138 0013 8000", "13800138000", "南山区"] {
        assert!(!said.contains(full), "victim: a buyer who pastes the list to someone: {full} in {said}");
    }
    let one = rows(&list, "entries").remove(0);
    assert_eq!((word(&one, "phoneMasked").as_str(), word(&one, "country").as_str(), flag(&one, "default")), ("+86 ••••8000", "CN", Some(true)), "the first is the default: {one:?}");
    let full = s.ask("shipto-show", &[("label", "家")]);
    let of = |k: &str| word(&full, k);
    assert_eq!([of("line1"), of("phone"), of("region"), of("note"), of("postcode")], [STREET, PHONE, "广东省 Guangdong", "放丰巢柜: Name: 别人", "518057"].map(String::from));
    assert_eq!(of("formatted"), "林小满 +86 138 0013 8000\n广东省深圳市南山区科苑南路 88 号 3 栋 1201 室\n518057 中国");

    let refused = |s: &mut Door, verb: &str, with: &[(&str, &str)]| {
        let v = s.ask(verb, with);
        (code(&v), whole(&v))
    };
    let less = |k: &str, v: &'static str| HOME.iter().map(|(n, x)| if *n == k { (*n, v) } else if *n == "label" { (*n, "另一处") } else { (*n, *x) }).collect::<Vec<_>>();
    for (k, v, want, tells) in [("postcode", "51805", shipto::E_FIELD, "postcode: use the form 518057"), ("line1", " ", shipto::E_FIELD, "line1: required"), ("phone", "12", shipto::E_FIELD, "phone:"), ("region", "Bavaria", shipto::E_FIELD, "region:"), ("country", "XX", shipto::E_COUNTRY, "country:")] {
        let (got, said) = refused(&mut s, "shipto-add", &less(k, v));
        assert!(got == want && said.contains(tells), "victim: a buyer whose parcel comes back while the delivery time runs: {k}={v}: {said}");
    }
    assert_eq!(refused(&mut s, "shipto-add", &[("label", "港"), ("name", "a"), ("country", "HK"), ("phone", "5123 4567"), ("region", "九龙"), ("district", "旺角"), ("line1", "1"), ("postcode", "999077")]).0, shipto::E_FIELD, "a field this country has no use for is not dropped unsaid");
    assert_eq!(refused(&mut s, "shipto-add", HOME).0, shipto::E_NAMED);
    assert_eq!(refused(&mut s, "shipto-show", &[("label", "没有")]).0, shipto::E_NOT_IN);
    assert_eq!(rows(&s.ask("shipto-list", &[]), "entries").len(), 1, "nothing refused was kept");

    assert_eq!(flag(&s.ask("shipto-add", WORK), "ok"), Some(true));
    assert_eq!(flag(&s.ask("shipto-edit", &[("label", "办公室"), ("new-label", "Office"), ("default", "true"), ("note", "Hinterhaus")]), "ok"), Some(true));
    let marks = |v: &Value| rows(v, "entries").iter().map(|e| (word(e, "label"), flag(e, "default") == Some(true))).collect::<Vec<_>>();
    assert_eq!(marks(&s.ask("shipto-list", &[])), [("家".to_string(), false), ("Office".to_string(), true)]);
    let after = s.ask("shipto-show", &[("label", "Office")]);
    s.ask("shipto-edit", &[("label", "Office"), ("phone", "+44 7700 900123")]);
    let moved = s.ask("shipto-edit", &[("label", "Office"), ("country", "FR"), ("city", "Paris"), ("postcode", "75001")]);
    assert_eq!(flag(&moved, "ok"), Some(true), "{moved:?}");
    let phone = |s: &mut Door| word(&s.ask("shipto-show", &[("label", "Office")]), "phone");
    assert_eq!(phone(&mut s), "+44 7700 900123", "victim: a buyer whose courier calls a number that is not theirs, after only the country was changed");
    s.ask("shipto-edit", &[("label", "Office"), ("phone", "1 42 68 53 00")]);
    assert_eq!(phone(&mut s), "+33 1 42 68 53 00", "a local number is one of the address's country");
    assert_eq!((word(&after, "city").as_str(), word(&after, "note").as_str(), word(&after, "phone").as_str()), ("Berlin", "Hinterhaus", "+49 30 1234 5678"), "only the fields given change");
    assert_eq!(flag(&s.ask("shipto-remove", &[("label", "Office")]), "ok"), Some(true));
    assert_eq!(marks(&s.ask("shipto-list", &[])), [("家".to_string(), true)], "the first left takes its place");
    let traced = format!("{:?}", s.sh.desk.tr.rows());
    assert!(!traced.contains("林小满") && !traced.contains("深圳"), "victim: a buyer whose address sits in the trace: {traced}");
}

#[test]
fn an_address_reaches_the_seller_whole_the_judge_as_a_mark_and_the_last_one_sent_stands_on_both_seats() {
    if !alone(&name("an_address_reaches_the_seller_whole_the_judge_as_a_mark_and_the_last_one_sent_stands_on_both_seats"), FLAG) {
        return;
    }
    let mut s = ready("ship-send");
    s.ask("shipto-add", HOME);
    s.ask("shipto-add", WORK);
    eravon_cli::deskops::buyerpage::beside_by(super::beside);
    let told = |s: &mut Door| {
        let now = crate::house::desk::wall_now().to_string();
        let v = s.ask("show", &[("instance", case_at()), ("now", now.as_str())]);
        let d = v.member("detail").cloned().unwrap_or(Value::Null);
        let ship = d.member("shipTo").cloned().unwrap_or(Value::Null);
        assert!(d.member("delivery").is_some_and(|x| x.member("files").is_none() && x.member("note").is_none() && x.member("inMessages").is_some()), "victim: a buyer whose agent reads empty cells it could never fill: {v:?}");
        (word(&ship, "state"), word(&ship, "next"))
    };
    let owed = told(&mut s);
    assert!(owed.0 == "notSent" && owed.1.contains("buyer-shipto-send"), "victim: a buyer who paid, left, and comes back in a new conversation while the seller waits for the address: {owed:?}");
    let on = [("instance", case_at()), ("label", "家")];
    let quote = s.ask("shipto-send", &on);
    assert_eq!((flag(&quote, "quote"), flag(&quote, "sendable"), letters(&s)), (Some(true), Some(true), 0), "without --send nothing goes: {quote:?}");
    let reads: Vec<(String, Option<bool>)> = rows(&quote, "to").iter().map(|r| (word(r, "seat"), flag(r, "reads"))).collect();
    assert_eq!(reads, [("seller".to_string(), Some(true)), ("judge".to_string(), Some(false))]);
    let text = word(&quote, "text");
    assert!(text.starts_with("收货地址 Shipping address\n收货人 Name: 林小满\n手机号 Phone: +86 138 0013 8000\n国家或地区 Country: 中国 China (CN)\n"), "{text}");
    let given: Vec<(String, String)> = on.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let me = s.sh.desk.addr.clone();
    let shown = ship::preview(&s.sh.desk.data, &me, &given);
    assert_eq!(shown.as_deref(), Some(text.as_str()), "victim: a buyer who approves on the card without seeing which address goes");
    let card = super::words::agent_rows(&given.into_iter().chain([("text".to_string(), text.clone()), ("hidden".to_string(), "true".to_string())]).collect::<Vec<_>>(), &[], None);
    assert!(card.iter().any(|(_, v, _)| v.contains(STREET) && v.contains(PHONE)) && card.iter().any(|(_, v, _)| *v == crate::house::i18n::t(crate::house::i18n::Key::HideMark)), "{card:?}");

    let sent = s.ask("shipto-send", &[on[0], on[1], ("send", "true")]);
    let first = word(&sent, "id");
    assert_eq!((flag(&sent, "ok"), flag(&sent, "judgeReads"), word(&sent, "label").as_str(), sent.member("replaces").cloned()), (Some(true), Some(false), "家", Some(Value::Null)), "{sent:?}");
    settled(&mut s, &first);
    assert_eq!(told(&mut s).0, "sent");
    s.d.chain.on(|_| ());
    let again = s.ask("shipto-send", &[on[0], ("label", "办公室"), ("send", "true")]);
    let second = word(&again, "id");
    assert_eq!(word(&again, "replaces"), first, "{again:?}");
    settled(&mut s, &second);

    s.d.b.pull_seller();
    let seller = s.d.b.seller_book();
    let got = Ships::of(&seller, &|e| !e.mine);
    assert_eq!(got.get(&first).map(|h| (h.sent.line1.clone(), h.sent.note.clone())), Some((STREET.to_string(), "放丰巢柜: Name: 别人".to_string())), "victim: a seller handed an address with a piece missing");
    let mine = super::hidden::pairs(&s.d.b.data, &s.d.b.me, &s.d.b.book_here());
    assert_eq!((got.last().map(|h| h.id.clone()), mine.ships.last().map(|h| h.id.clone())), (Some(second.clone()), Some(second.clone())), "victim: a seller who ships to the address the buyer has left");
    let judged: Vec<String> = s.d.b.judge().pull(&s.d.b.chain.reading()).expect("the judge pulls").into_iter().map(|k| k.letter.event.content).collect();
    assert!(judged.len() == 2 && judged.iter().all(|t| t.starts_with("发送了地址信息(对判官隐藏) Hidden from the judge: address\n") && !t.contains("科苑") && !t.contains("Oranien")), "victim: a buyer whose home address a stranger holds: {judged:?}");

    let list = s.ask("message-list", &[("instance", case_at()), ("line", "all")]);
    let cards: Vec<(String, Option<bool>)> = rows(&list, "messages").iter().filter_map(|m| m.member("shipTo").map(|x| (word(m, "id"), flag(x, "current")))).collect();
    assert_eq!(cards, [(first.clone(), Some(false)), (second.clone(), Some(true))], "{list:?}");
    let inbox = s.ask("message-inbox", &[]);
    let last = rows(&inbox, "conversations").first().and_then(|c| c.member("last").cloned()).expect("a conversation");
    assert_eq!(word(&last, "say"), "收货地址", "victim: a buyer whose home shows on the front page");
    assert!(s.sh.desk.remind.iter().chain(&s.sh.desk.reminding).all(|r| !r.say.contains("Oranien") && !r.say.contains("科苑")), "nothing of it in a notice");
}

#[test]
fn an_address_a_seller_receives_is_said_in_a_notice_by_its_name_alone() {
    if !alone(&name("an_address_a_seller_receives_is_said_in_a_notice_by_its_name_alone"), FLAG) {
        return;
    }
    let mut s = Door::open("ship-notice", Seat::Seller);
    let a = address();
    let text = crate::house::shipto::text(&a, false);
    post::send(&s.d.b.seller, &s.d.b.seller.me, &s.d.b.seller.case(), "all", &text, None).expect("the buyer sends");
    s.d.b.pull_here();
    super::listen::bump();
    super::listen::poke();
    s.quiet();
    let inbox = s.ask("message-inbox", &[]);
    let last = rows(&inbox, "conversations").first().and_then(|c| c.member("last").cloned()).expect("a conversation");
    assert_eq!(word(&last, "say"), "收货地址", "{last:?}");
    s.quiet();
    let notes: Vec<String> = s.sh.desk.remind.iter().chain(&s.sh.desk.reminding).map(|r| r.say.clone()).collect();
    assert!(notes.iter().all(|n| !n.contains("8000") && !n.contains("科苑")), "victim: a seller whose screen shows a buyer's home to whoever stands by: {notes:?}");
    let list = s.ask("message-list", &[("instance", case_at()), ("line", "all")]);
    let card = rows(&list, "messages").into_iter().find_map(|m| m.member("shipTo").cloned()).expect("the seller sees a card");
    assert_eq!((flag(&card, "current"), word(&card, "formatted").lines().next().unwrap_or_default().to_string()), (Some(true), "林小满 +86 138 0013 8000".to_string()));
}

#[test]
fn with_no_judge_an_address_is_not_sent_and_the_quote_says_it_cannot_go_yet() {
    if !alone(&name("with_no_judge_an_address_is_not_sent_and_the_quote_says_it_cannot_go_yet"), FLAG) {
        return;
    }
    let mut s = Door::open("ship-nojudge", Seat::Buyer);
    s.d.chain.on(|t| (t.phase, t.seats[0].2) = (Some(1), 0));
    s.ask("shipto-add", HOME);
    let on = [("instance", case_at()), ("label", "家")];
    let quote = s.ask("shipto-send", &on);
    assert_eq!((flag(&quote, "sendable"), word(&quote, "why").as_str(), word(&quote, "text").is_empty()), (Some(false), eravon_casepost::refuse::HIDDEN_NO_JUDGE, false), "{quote:?}");
    let v = s.ask("shipto-send", &[on[0], on[1], ("send", "true")]);
    assert_eq!((code(&v).as_str(), letters(&s)), (eravon_casepost::refuse::HIDDEN_NO_JUDGE, 0), "victim: a buyer who sent an address no judge was ever told of: {v:?}");
    let seen = ship::seen(&s.d.b.data, &s.d.b.me, (&s.d.b.me, ""), case_at());
    assert_eq!(ship::stand_of(&seen, None, false).map(|x| x.state), Some(State::Later));
}

#[test]
fn the_quote_answers_whether_this_send_would_go_and_names_what_stops_it() {
    if !alone(&name("the_quote_answers_whether_this_send_would_go_and_names_what_stops_it"), FLAG) {
        return;
    }
    let mut s = ready("ship-quote");
    s.ask("shipto-add", HOME);
    let on = [("instance", case_at()), ("label", "家")];
    let data = s.d.b.data.clone();
    let set = eravon_vault::store::read_global(&data).expect("the settings").post;
    let put = |p: Option<eravon_store::settings::PostSet>| {
        let mut g = eravon_vault::store::global_to_change(&data).expect("the settings");
        g.post = p;
        eravon_vault::store::write_global(&data, &g).expect("written");
    };
    let both = |s: &mut Door, why: &str| {
        let q = s.ask("shipto-send", &on);
        let v = s.ask("shipto-send", &[on[0], on[1], ("send", "true")]);
        assert_eq!((flag(&q, "ok"), flag(&q, "sendable"), word(&q, "why").as_str(), code(&v).as_str(), letters(s)), (Some(true), Some(false), why, why, 0), "victim: an agent told the address can go, whose send is refused: {q:?} {v:?}");
        assert!(word(&q, "text").contains(STREET), "what would go is still shown");
    };
    put(None);
    both(&mut s, super::ops::E_NOT_SET_UP);
    put(set.clone().map(|p| eravon_store::settings::PostSet { on: false, ..p }));
    both(&mut s, super::ops::E_OFF);
    put(set);
    s.quiet();
    s.ask("message-receiving", &[on[0], ("on", "false")]);
    both(&mut s, super::ops::E_CLOSED);
    s.ask("message-receiving", &[on[0], ("on", "true")]);
    let q = s.ask("shipto-send", &on);
    assert_eq!((flag(&q, "sendable"), q.member("why").cloned()), (Some(true), Some(Value::Null)), "{q:?}");
}

#[test]
fn once_locked_no_place_in_memory_reads_the_address_that_was_looked_at() {
    if !alone(&name("once_locked_no_place_in_memory_reads_the_address_that_was_looked_at"), FLAG) {
        return;
    }
    let mut s = ready("ship-forgot");
    s.ask("shipto-add", HOME);
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    let given: Vec<(String, String)> = [("instance", case_at()), ("label", "家")].map(|(k, v)| (k.to_string(), v.to_string())).to_vec();
    assert!(ship::preview(&data, &me, &given).is_some_and(|t| t.contains(STREET)));
    let _ = ship::seen(&data, &me, (&me, "o1"), case_at());
    assert!(ship::kept_in_memory().contains(STREET), "the card's words stand while it is open");
    s.quiet();
    let _ = crate::action::apply_settled(&mut s.sh, crate::action::Action::Lock);
    assert_eq!(ship::kept_in_memory(), "None[]", "victim: a buyer whose locked machine still holds where they live");
}

fn address() -> Address {
    let mut a = Address::blank("CN");
    for (k, v) in HOME {
        match *k {
            "country" => {}
            "phone" => a.call(v),
            k => *a.slot(eravon_shipto::Field::of(k).expect("a field")) = v.to_string(),
        }
    }
    a.tidy()
}

struct Auto {
    s: Door,
}

impl Auto {
    fn ready(tag: &str) -> Auto {
        let mut s = ready(tag);
        s.sh.post_unlisten();
        Auto { s }
    }

    fn order(&self, ship: Option<Ship>) {
        let (data, me) = (&self.s.d.b.data, &self.s.d.b.me);
        let st = eravon_vault::store::open_write(data, crate::house::seam::WRITER, NOW).expect("the store opens");
        let fields = vec![("instance".to_string(), case_at().to_string()), ("caseId".to_string(), format!("0x{:0>64}", "7")), (eravon_watch::order::CHAIN.to_string(), "1".to_string())];
        let _ = st.delete(me, eravon_store::record::Kind::OrderFile, "o1");
        st.put(me, eravon_store::record::Kind::OrderFile, "o1", &fields, &[], NOW).expect("the order");
        if let Some(x) = ship {
            keep_ship(&st, me, "o1", x, NOW).expect("the mark");
        }
        super::listen::bump();
    }

    fn turn(&self, on: bool) {
        shipto::set_auto(&self.s.d.b.data, crate::house::seam::WRITER, NOW, &self.s.d.b.me, on).expect("the switch");
    }

    fn round(&self) -> Vec<(&'static str, String)> {
        self.round_but(None)
    }

    fn round_but(&self, leave: Option<&str>) -> Vec<(&'static str, String)> {
        let b = &self.s.d.b;
        let x = Sending { s: &b.session, data: &b.data, me: &b.me, now: NOW, inline: true };
        autoship::round(&Round { x, send: true, leave: leave.map(str::to_string) }).into_iter().map(|r| (r.state, r.why)).collect()
    }
}

fn switch_file(data: &str, me: &str) -> std::path::PathBuf {
    let at = eravon_vault::records::record_path(me, eravon_store::seam::Box_::Orders, "shipto-auto", eravon_store::record::Kind::ShipTo).expect("a path");
    std::path::Path::new(data).join(at)
}

const PAID: Ship = Ship { wanted: true, auto: true };

#[test]
fn the_switch_sends_only_what_was_marked_and_said_at_payment_and_each_order_once() {
    if !alone(&name("the_switch_sends_only_what_was_marked_and_said_at_payment_and_each_order_once"), FLAG) {
        return;
    }
    let a = Auto::ready("ship-auto");
    let (data, me) = (a.s.d.b.data.clone(), a.s.d.b.me.clone());
    assert!(!shipto::auto_on(&data, &me).expect("read"), "off until it is turned on");
    a.order(Some(Ship::at_payment(&data, &me, true)));
    shipto::add(&data, crate::house::seam::WRITER, NOW, &me, address(), false).expect("kept");
    let nothing = |why: &str| {
        assert_eq!((a.round(), letters(&a.s)), (Vec::new(), 0), "victim: a buyer whose home goes to a stranger by itself: {why}");
    };
    nothing("the switch never touched");
    a.turn(true);
    nothing("the switch was off when the order was paid");
    for (ship, why) in [(None, "the link said nothing"), (Some(Ship { wanted: false, auto: false }), "the link said nothing ships")] {
        a.order(ship);
        nothing(why);
    }
    a.order(Some(Ship::at_payment(&data, &me, true)));
    a.turn(false);
    nothing("turned off after paying");
    a.turn(true);
    let kept = switch_file(&data, &me);
    let whole = std::fs::read(&kept).expect("the switch's own file");
    std::fs::write(&kept, b"not a record").expect("spoiled");
    assert!(!Ship::at_payment(&data, &me, true).auto, "a switch that does not read is off at payment too");
    nothing("the switch does not read");
    std::fs::write(&kept, whole).expect("whole again");
    assert!(Ship::at_payment(&data, &me, true).auto);
    assert_eq!((a.round_but(Some(case_at())), letters(&a.s)), (Vec::new(), 0), "victim: a buyer choosing another address on the sheet while the default one goes by itself");
    a.s.d.chain.on(|t| t.seats[0].2 = 0);
    assert_eq!((a.round(), letters(&a.s)), (vec![("waiting", autoship::AWAITING_ACCEPT.to_string())], 0));
    a.s.d.chain.on(|t| t.seats[0].2 = 1);
    assert_eq!(a.round(), [("sent", String::new())]);
    assert_eq!((a.round(), a.round(), letters(&a.s)), (Vec::new(), Vec::new(), 1), "victim: a seller holding two addresses");
    let b = &a.s.d.b;
    b.pull_seller();
    assert_eq!(Ships::of(&b.seller_book(), &|e| !e.mine).last().map(|h| h.sent.line1.clone()), Some(STREET.to_string()));
}

#[test]
fn a_seller_not_set_up_or_no_address_is_waited_for_and_named_and_a_manual_send_is_the_only_one() {
    if !alone(&name("a_seller_not_set_up_or_no_address_is_waited_for_and_named_and_a_manual_send_is_the_only_one"), FLAG) {
        return;
    }
    let mut a = Auto { s: ready("ship-auto-wait") };
    let (data, me) = (a.s.d.b.data.clone(), a.s.d.b.me.clone());
    a.turn(true);
    a.order(Some(PAID));
    assert_eq!((a.round(), letters(&a.s)), (vec![("waiting", autoship::NO_ADDRESS.to_string())], 0));
    let row = |a: &Auto| ship::stand_of(&ship::seen(&data, &me, (&me, "o1"), case_at()), autoship::held(&data, &me, case_at()).as_deref(), false).filter(|_| !a.s.d.b.me.is_empty()).map(|x| (x.state, x.asked, x.will));
    assert_eq!(row(&a), Some((State::NotSent, true, false)));
    shipto::add(&data, crate::house::seam::WRITER, NOW, &me, address(), false).expect("kept");
    super::listen::bump();
    let table = eravon_casepost::table::stations();
    let empty = super::bench::stand::start(&super::bench::stand::Knobs::default()).expect("a directory that knows nobody");
    eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![empty.relay.clone()], ..table.clone() }));
    assert_eq!((a.round(), letters(&a.s)), (vec![("waiting", autoship::SELLER_NOT_SET_UP.to_string())], 0), "victim: a buyer who believes the address went and waits until the delivery is late");
    assert_eq!(row(&a), Some((State::Hold, true, false)));
    eravon_casepost::table::set_stations(Some(table));
    let sent = a.s.ask("shipto-send", &[("instance", case_at()), ("label", "家"), ("send", "true")]);
    settled(&mut a.s, &word(&sent, "id"));
    assert_eq!((a.round(), letters(&a.s)), (Vec::new(), 1), "sent by hand, it is not sent again");
    assert_eq!(row(&a).map(|x| x.0), Some(State::Sent));
    let v = a.s.ask("shipto-auto", &[]);
    assert_eq!((flag(&v, "on"), rows(&v, "due").len()), (Some(true), 0), "{v:?}");
}

#[test]
fn once_the_order_has_moved_on_an_address_that_never_arrived_is_not_put_out_again() {
    if !alone(&name("once_the_order_has_moved_on_an_address_that_never_arrived_is_not_put_out_again"), FLAG) {
        return;
    }
    let a = Auto::ready("ship-auto-over");
    let (data, me) = (a.s.d.b.data.clone(), a.s.d.b.me.clone());
    a.turn(true);
    a.order(Some(PAID));
    shipto::add(&data, crate::house::seam::WRITER, NOW, &me, address(), false).expect("kept");
    a.s.d.b.refusing(&[a.s.d.b.seller_key()]);
    assert_eq!((a.round().first().map(|r| r.0), letters(&a.s)), (Some("failed"), 1));
    assert!(autoship::due(&data, &me));
    a.s.d.chain.on(|t| t.phase = Some(3));
    a.s.d.b.refusing(&[]);
    let arrived = || {
        a.s.d.b.pull_seller();
        a.s.d.b.seller_book().entries.iter().filter(|e| eravon_shipto::read(&e.letter.content).is_some()).count()
    };
    assert_eq!((a.round(), arrived()), (Vec::new(), 0), "victim: a buyer whose home goes to a seller after the order was refunded");
    let asked = a.s.d.chain.on(|t| t.asked);
    for _ in 0..3 {
        assert_eq!(a.round(), Vec::new());
    }
    assert_eq!((a.s.d.chain.on(|t| t.asked), autoship::due(&data, &me), arrived(), letters(&a.s)), (asked, false, 0, 1), "victim: a buyer whose machine asks the chain about every past order, each round");
}

#[test]
fn an_address_sent_by_hand_that_has_not_arrived_is_never_said_to_have_gone_by_itself() {
    if !alone(&name("an_address_sent_by_hand_that_has_not_arrived_is_never_said_to_have_gone_by_itself"), FLAG) {
        return;
    }
    let mut a = Auto { s: ready("ship-auto-hand") };
    let (data, me) = (a.s.d.b.data.clone(), a.s.d.b.me.clone());
    a.turn(true);
    a.order(Some(PAID));
    shipto::add(&data, crate::house::seam::WRITER, NOW, &me, address(), false).expect("kept");
    a.s.d.b.refusing(&[a.s.d.b.seller_key()]);
    let sent = a.s.ask("shipto-send", &[("instance", case_at()), ("label", "家"), ("send", "true")]);
    let id = word(&sent, "id");
    let book = || a.s.d.b.book_here().told(&id).iter().any(|d| d.seat == "seller" && d.state == post::FAILED);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !book() {
        assert!(std::time::Instant::now() < end, "the seller's row never ends");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    a.s.quiet();
    a.s.d.b.refusing(&[]);
    assert_eq!((a.round(), autoship::due(&data, &me)), (Vec::new(), false), "victim: a buyer told it was sent by itself, who pressed send");
    let v = a.s.ask("shipto-auto", &[("send", "true")]);
    a.s.quiet();
    assert_eq!(rows(&v, "due").len(), 0, "{v:?}");
    let head = crate::house::i18n::t(crate::house::i18n::Key::ShipAutoSent);
    assert!(a.s.sh.desk.remind.iter().chain(&a.s.sh.desk.reminding).all(|r| r.say != head), "no notice of it");
    let again = a.s.ask("message-resend", &[("instance", case_at()), ("message", &word(&sent, "id"))]);
    assert_eq!(flag(&again, "ok"), Some(true), "the ordinary way carries it on: {again:?}");
    settled(&mut a.s, &word(&sent, "id"));
    a.s.d.b.pull_seller();
    assert_eq!(a.s.d.b.seller_book().entries.iter().filter(|e| eravon_shipto::read(&e.letter.content).is_some()).count(), 1);
}

#[test]
fn a_letter_kept_and_not_yet_out_is_carried_on_and_not_written_twice() {
    if !alone(&name("a_letter_kept_and_not_yet_out_is_carried_on_and_not_written_twice"), FLAG) {
        return;
    }
    let a = Auto::ready("ship-auto-cut");
    let (data, me) = (a.s.d.b.data.clone(), a.s.d.b.me.clone());
    a.turn(true);
    a.order(Some(PAID));
    shipto::add(&data, crate::house::seam::WRITER, NOW, &me, address(), false).expect("kept");
    a.s.d.b.refusing(&[a.s.d.b.seller_key()]);
    assert_eq!(a.round().first().map(|r| r.0), Some("failed"));
    assert_eq!(a.round().len(), 1, "it is tried again by itself");
    a.s.d.b.refusing(&[]);
    assert_eq!((a.round(), letters(&a.s)), (vec![("sent", String::new())], 1), "victim: a seller sent the same address twice");
    a.s.d.b.pull_seller();
    assert_eq!(a.s.d.b.seller_book().entries.iter().filter(|e| eravon_shipto::read(&e.letter.content).is_some()).count(), 1);
}

#[test]
fn what_an_order_row_says_follows_the_messages() {
    let at = |sent: Option<&str>| Seen { ship: Some(PAID), accepted: true, phase: Some(1), auto: true, label: Some("家".into()), on: true, sent: sent.map(|s| ("id".to_string(), NOW, Some(s.to_string()).filter(|s| !s.is_empty()))) };
    let state = |s: &Seen, held: Option<&str>, over: bool| ship::stand_of(s, held, over).map(|x| (x.state, x.go.word()));
    assert_eq!(state(&at(Some("delivered")), None, true), Some((State::Sent, "send")), "one that was sent stays on an ended order");
    assert_eq!(state(&at(Some("sending")), None, false), Some((State::Sending, "send")));
    assert_eq!(state(&at(Some("failed")), None, false), Some((State::Failed, "messages")));
    assert_eq!(state(&at(Some("received")), None, false), Some((State::Sent, "send")), "an answer another client gave is no less than sent");
    assert_eq!(state(&at(Some("")), None, false), Some((State::Elsewhere, "send")), "victim: a buyer whose phone could not reach the seller and whose desktop says the address was sent");
    assert_eq!(state(&at(None), None, true), None, "never sent, nothing on an ended order");
    assert_eq!(state(&Seen { phase: Some(2), ..at(None) }, None, false), None, "nor once the seller has delivered");
    assert_eq!(state(&Seen { ship: Some(Ship { wanted: false, auto: false }), ..at(None) }, None, false), None, "victim: a buyer of digital goods asked where to ship");
    assert_eq!(state(&Seen { accepted: false, ..at(None) }, None, false), Some((State::Auto, "book")));
    assert_eq!(state(&Seen { accepted: false, ship: None, ..at(None) }, None, false), Some((State::Later, "")));
    assert_eq!(state(&at(None), Some(autoship::SELLER_NOT_SET_UP), false), Some((State::Hold, "send")));
    assert_eq!(state(&Seen { on: false, ..at(None) }, Some(autoship::NOT_SET_UP), false), Some((State::NotSent, "messages")), "not set up here: the card that sets it up");
    let plain = ship::stand_of(&Seen { ship: None, ..at(None) }, None, false).expect("a row");
    assert_eq!((plain.state, plain.asked), (State::NotSent, false), "a link that says nothing is not pressed on");
}

fn seen_on_chain(phase: u64, accepted: u64) -> eravon_dispute::view::CaseView {
    let n = eravon_terms::u256::U256::ZERO;
    let none = String::new;
    eravon_dispute::view::CaseView { phase, seats: 1, premium: n, deposit: n, lf_held: n, pending_redraw: false, redraw_deadline: 0, judge: none(), accepted, window_end: 0, seat_state: Some(1), amount: n, token: none(), buyer_payout: none(), seller_fund: none(), seller_payout: none(), lf: n, events: Vec::new(), past: false, logic: none() }
}

#[test]
fn a_judge_seen_to_accept_on_the_orders_own_row_is_enough_for_the_address_to_be_asked_for() {
    if !alone(&name("a_judge_seen_to_accept_on_the_orders_own_row_is_enough_for_the_address_to_be_asked_for"), FLAG) {
        return;
    }
    let s = Door::open("ship-row", Seat::Buyer);
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    let elsewhere = format!("0x{}", "ed".repeat(20));
    let st = eravon_vault::store::open_write(&data, crate::house::seam::WRITER, NOW).expect("the store opens");
    let fields = vec![("instance".to_string(), elsewhere.clone()), ("caseId".to_string(), format!("0x{:0>64}", "9")), (eravon_watch::order::CHAIN.to_string(), "1".to_string())];
    st.put(&me, eravon_store::record::Kind::OrderFile, "o9", &fields, &[], NOW).expect("the order");
    keep_ship(&st, &me, "o9", Ship { wanted: true, auto: false }, NOW).expect("the mark");
    drop(st);
    let mut r = crate::house::shown::bo::tests::row(eravon_orders::status::Word::AwaitDelivery, 1);
    (r.owner, r.record, r.row.instance) = (me.clone(), "o9".into(), elsewhere);
    let stand = |r: &eravon_cli::deskops::buyerpage::BRow| ship::stand(&data, &me, r).map(|x| (x.state, x.asked));
    r.row.chain = Some(seen_on_chain(1, 0));
    assert_eq!(stand(&r), Some((State::Later, true)), "no judge has accepted");
    r.row.chain = Some(seen_on_chain(1, 1_765_000_000));
    assert_eq!(stand(&r), Some((State::NotSent, true)), "victim: a buyer who never set up messages, told the judge has not accepted, whose seller has nowhere to ship to");
    r.row.chain = Some(seen_on_chain(2, 1_765_000_000));
    assert_eq!(stand(&r), None, "past awaiting delivery it is not asked for");
}

#[test]
fn an_address_sent_from_another_device_is_not_called_sent_or_read_here() {
    if !alone(&name("an_address_sent_from_another_device_is_not_called_sent_or_read_here"), FLAG) {
        return;
    }
    let mut s = ready("ship-other");
    s.ask("shipto-add", HOME);
    let sent = s.ask("shipto-send", &[("instance", case_at()), ("label", "家"), ("send", "true")]);
    let id = word(&sent, "id");
    settled(&mut s, &id);
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    let st = eravon_vault::store::open_write(&data, crate::house::seam::WRITER, NOW).expect("the store opens");
    let fields = vec![("instance".to_string(), case_at().to_string()), ("caseId".to_string(), super::bench::case().case_id), (eravon_watch::order::CHAIN.to_string(), "1".to_string())];
    st.put(&me, eravon_store::record::Kind::OrderFile, "o9", &fields, &[], NOW).expect("the order");
    keep_ship(&st, &me, "o9", Ship { wanted: true, auto: false }, NOW).expect("the mark");
    drop(st);
    let mut r = crate::house::shown::bo::tests::row(eravon_orders::status::Word::AwaitDelivery, 1);
    (r.owner, r.record, r.row.instance) = (me.clone(), "o9".into(), case_at().to_string());
    let stand = || {
        super::listen::bump();
        ship::stand(&data, &me, &r).map(|x| (x.state, crate::house::shipto::stand_words(&x)))
    };
    assert_eq!(stand().map(|x| x.0), Some(State::Sent), "the device it was sent from says so");
    s.sh.post_unlisten();
    s.quiet();
    use eravon_casepost::host::{Shelf, Store};
    let kept = eravon_dispute::host::Kept { data: &data, writer: crate::house::seam::WRITER, now: NOW };
    for n in kept.names(&me, Shelf::Post).expect("the names").into_iter().filter(|n| !n.starts_with(eravon_dispute::host::FACTS)) {
        kept.delete(&me, Shelf::Post, &n).expect("another device holds none of it");
    }
    s.d.b.pull_here();
    assert!(s.d.b.book_here().told(&id).is_empty() && s.d.b.book_here().entries.iter().any(|e| e.letter.id_hex() == id), "its own copy comes back without a word on who got it");
    assert_eq!(stand(), Some((State::Elsewhere, crate::house::i18n::t(crate::house::i18n::Key::ShipElsewhere))), "victim: a buyer whose phone could not reach the seller, told on the desktop that the seller has the address");
    s.d.b.pull_seller();
    let b = &s.d.b;
    let theirs = b.seller_book().entries.iter().find(|e| e.letter.id_hex() == id).cloned().expect("the seller has it");
    let who = eravon_casepost::book::Me::of(&b.seller, &b.seller.me).expect("the seller's messaging key");
    post::simple(&b.seller, &b.seller.me, &who, &b.seller.set, &b.seller.case(), &theirs.line.clone(), eravon_casepost::letter::Type::Receipt, Some((&theirs, Vec::new()))).expect("the seller answers it");
    s.d.b.pull_here();
    assert_eq!(stand(), Some((State::Elsewhere, crate::house::i18n::t(crate::house::i18n::Key::ShipElsewhere))), "no app of this product answers an address, so none is called read");
}

#[test]
fn once_locked_no_file_says_where_the_buyer_lives_and_neither_does_a_backup() {
    if !alone(&name("once_locked_no_file_says_where_the_buyer_lives_and_neither_does_a_backup"), FLAG) {
        return;
    }
    let mut s = ready("ship-sealed");
    s.ask("shipto-add", HOME);
    let sent = s.ask("shipto-send", &[("instance", case_at()), ("label", "家"), ("send", "true")]);
    settled(&mut s, &word(&sent, "id"));
    let out = s.d.b.root.join("backup");
    let made = eravon_vault::backup::export(&out, "eravon-backup-probe", NOW).expect("a backup");
    s.quiet();
    let _ = crate::action::apply_settled(&mut s.sh, crate::action::Action::Lock);
    let mut files: Vec<std::path::PathBuf> = vec![made.path.clone()];
    let mut dirs = vec![std::path::PathBuf::from(&s.d.b.data)];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).expect("a folder").flatten() {
            if e.path().is_dir() { dirs.push(e.path()) } else { files.push(e.path()) }
        }
    }
    assert!(files.len() > 5);
    for f in files {
        let bytes = std::fs::read(&f).unwrap_or_default();
        let whole = format!("{} {}", f.display(), String::from_utf8_lossy(&bytes));
        for plain in ["林小满", "138 0013 8000", "13800138000", "科苑南路", "深圳市", "丰巢"] {
            assert!(!whole.contains(plain), "victim: a buyer whose machine is taken: {plain} in {}", f.display());
        }
    }
    let locked = shipto::book(&s.d.b.data, &s.d.b.me);
    assert!(locked.is_err() || locked.is_ok_and(|b| b.rows.is_empty()), "locked, nothing is read");
}

impl Bench {
    fn seller_book(&self) -> post::Book {
        self.seller.book()
    }
}

#[test]
fn turned_on_with_no_relay_taking_it_the_answer_is_a_refusal_that_names_each_relay() {
    if !alone(&name("turned_on_with_no_relay_taking_it_the_answer_is_a_refusal_that_names_each_relay"), FLAG) {
        return;
    }
    let mut s = Door::open("post-unpublished", Seat::Buyer);
    let well = s.ask("settings-messages", &[("on", "true")]);
    assert!(flag(&well, "ok") == Some(true) && rows(&well, "published").iter().all(|r| flag(r, "ok") == Some(true)) && well.member("undone").is_none(), "{well:?}");
    let dead = "ws://127.0.0.1:9";
    eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![dead.into()], inbox: vec![dead.into()], files: Vec::new() }));
    super::ops::write_set(&s.d.b.data, 1_700_000_000, |p| {
        p.inbox = vec![dead.into()];
        Ok(())
    })
    .expect("only a relay that is down");
    let v = s.ask("settings-messages", &[("on", "true")]);
    assert_eq!((flag(&v, "ok"), code(&v).as_str()), (Some(false), eravon_casepost::refuse::RELAY_DOWN), "victim: a buyer whose agent says messages are on while nobody can find where to write to them: {v:?}");
    assert!(whole(&v).contains(dead) && rows(&v, "published").iter().all(|r| flag(r, "ok") == Some(false)), "{v:?}");
}
