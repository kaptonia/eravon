use super::bench_live::FLAG;
use super::door_live::{alone, Door};
use crate::house::flows::Flows;
use eravon_literals::constants as k7;
use eravon_store::settings::Flow;
use eravon_store::vault::Seat;
use eravon_wallet::flows::{Row, State};
use eravon_wallet::{ahead as wa, flows as wf};

fn link() -> String {
    crate::house::paylink::ahead_tests::tests::page().link
}

fn name(t: &str) -> String {
    format!("house::post::gone_on_live::{t}")
}

fn swap(me: &str, kind: &str, body: String) -> Flow {
    let mut f = Flow { id: "g1".into(), kind: k7::FLOW_GASLESS.into(), from: 1, to: 1, key: me.into(), began: crate::house::desk::wall_now(), ..Flow::default() };
    f.put(wa::KEEP_FOR, kind);
    f.put(wa::KEEP_ERRAND, &body);
    f
}

fn seen(s: &mut Door, f: &Flow, state: State) {
    let me = s.d.b.me.clone();
    s.sh.desk.sh.flows = Some(Flows { me, rows: Some(Ok(vec![Row { flow: f.clone(), state, ..Row::default() }])), ..Flows::default() });
}

fn on_disk(s: &Door) -> usize {
    wf::read(&s.d.b.data, &s.d.b.me).expect("read").len()
}

#[test]
fn a_list_read_before_the_payment_ended_starts_no_second_payment() {
    if !alone(&name("a_list_read_before_the_payment_ended_starts_no_second_payment"), FLAG) {
        return;
    }
    let mut s = Door::open("gone-on", Seat::Buyer);
    s.quiet();
    let f = swap(&s.d.b.me, crate::house::ahead::FOR_PAY, format!("{{\"link\":\"{}\"}}", link()));
    seen(&mut s, &f, State::Open);
    crate::house::exec::resume_ahead(&mut s.sh);
    assert!(s.sh.desk.sh.paylink.is_none() && s.sh.desk.ahead_tried.is_empty(), "victim: a buyer whose payment is done and whose app opens the link again and pays a second time");
    wf::begin(&s.d.b.data, &s.d.b.me, f.clone()).expect("a record");
    crate::house::exec::resume_ahead(&mut s.sh);
    assert_eq!(s.sh.desk.sh.paylink.as_ref().map(|p| p.link.clone()), Some(link()), "one still to be paid goes on");
    s.quiet();
}

#[test]
fn a_seller_whose_publication_is_done_is_not_told_the_exchange_expired() {
    if !alone(&name("a_seller_whose_publication_is_done_is_not_told_the_exchange_expired"), FLAG) {
        return;
    }
    let mut s = Door::open("gone-on-seller", Seat::Seller);
    s.quiet();
    let f = swap(&s.d.b.me, crate::house::ahead::FOR_POST, "{\"id\":\"p1\",\"pieces\":[]}".into());
    seen(&mut s, &f, State::Filled);
    crate::house::exec::resume_ahead(&mut s.sh);
    assert!(s.sh.desk.ahead_tried.is_empty() && !s.sh.house_in_flight(crate::task::Kind::Goods), "victim: a seller whose product is on sale, told in red that the exchange expired");
    s.quiet();
}

#[test]
fn an_exchange_still_open_is_kept_when_the_payment_waits_for_the_buyer_to_press_again() {
    if !alone(&name("an_exchange_still_open_is_kept_when_the_payment_waits_for_the_buyer_to_press_again"), FLAG) {
        return;
    }
    let mut s = Door::open("gone-on-kept", Seat::Buyer);
    s.quiet();
    let page = crate::house::paylink::ahead_tests::tests::page();
    let body = format!("{{\"attached\":true,\"link\":\"{}\"}}", link());
    let f = swap(&s.d.b.me, crate::house::ahead::FOR_PAY, body);
    wf::begin(&s.d.b.data, &s.d.b.me, f.clone()).expect("a record");
    for (state, left) in [(State::Open, 1), (State::Unsubmitted, 1), (State::Filled, 0)] {
        seen(&mut s, &f, state.clone());
        s.sh.desk.sh.paylink = Some(crate::house::paylink::PayLink { resume: Some("g1".into()), ..page.clone() });
        crate::house::exec::resumed_pay(&mut s.sh);
        assert_eq!(on_disk(&s), left, "{state:?}: victim: a buyer whose live exchange vanishes from the list and who signs a second one by pressing pay again");
    }
    s.quiet();
}

fn lapsed(s: &mut Door, kind: &str, body: String) -> Flow {
    let mut f = swap(&s.d.b.me, kind, body);
    f.put(eravon_wallet::gasless::KEEP_ENDED, "expired");
    wf::begin(&s.d.b.data, &s.d.b.me, f.clone()).expect("a record");
    seen(s, &f, State::Expired);
    f
}

#[test]
fn a_buyer_whose_exchange_lapsed_while_the_app_was_closed_is_told_on_the_pay_page() {
    if !alone(&name("a_buyer_whose_exchange_lapsed_while_the_app_was_closed_is_told_on_the_pay_page"), FLAG) {
        return;
    }
    let mut s = Door::open("lapsed-buyer", Seat::Buyer);
    s.quiet();
    lapsed(&mut s, crate::house::ahead::FOR_PAY, format!("{{\"link\":\"{}\"}}", link()));
    crate::house::exec::resume_ahead(&mut s.sh);
    let asked = s.sh.desk.sh.paylink.clone().expect("the link opens again");
    s.quiet();
    let page = crate::house::paylink::ahead_tests::tests::page();
    s.sh.desk.sh.paylink = Some(crate::house::paylink::PayLink { resume: asked.resume, lapsed: asked.lapsed, ..page });
    crate::house::exec::resumed_pay(&mut s.sh);
    let p = s.sh.desk.sh.paylink.as_ref().expect("the pay page");
    let said = p.paid.as_ref().and_then(|r| r.as_ref().err()).map(|e| e.name.clone());
    assert_eq!((p.link.clone(), said), (link(), Some(wa::E_AHEAD_EXPIRED.to_string())), "victim: a buyer who closed the app after pressing pay, whose exchange lapsed, and who is never told nothing was paid");
    assert_eq!(on_disk(&s), 0, "said once");
    lapsed(&mut s, crate::house::ahead::FOR_PAY, format!("{{\"link\":\"{}&max=2\"}}", link()));
    s.sh.desk.ahead_tried.clear();
    let before = s.sh.desk.sh.toasts.len();
    crate::house::exec::resume_ahead(&mut s.sh);
    assert!(s.sh.desk.sh.toasts.len() == before + 1 && s.sh.desk.sh.toasts.iter().any(|t| t.detail.as_deref() == Some(wa::E_AHEAD_EXPIRED)), "victim: the same buyer, with another payment link open");
    assert_eq!((s.sh.desk.sh.paylink.as_ref().map(|p| p.link.clone()), on_disk(&s)), (Some(link()), 0), "the page in use stays");
    s.quiet();
}

#[test]
fn a_seller_whose_exchange_lapsed_while_the_app_was_closed_is_told_on_the_products_page() {
    if !alone(&name("a_seller_whose_exchange_lapsed_while_the_app_was_closed_is_told_on_the_products_page"), FLAG) {
        return;
    }
    let mut s = Door::open("lapsed-seller", Seat::Seller);
    s.quiet();
    lapsed(&mut s, crate::house::ahead::FOR_POST, "{\"ids\":[\"p1\"]}".into());
    crate::house::exec::resume_ahead(&mut s.sh);
    s.quiet();
    let said = s.sh.desk.sh.seller.goods.as_ref().and_then(|g| g.said.as_ref()).map(|x| x.name.clone()).into_iter().chain(s.sh.desk.sh.toasts.iter().filter_map(|t| t.detail.clone())).any(|n| n.contains(wa::E_AHEAD_EXPIRED));
    assert!(said && on_disk(&s) == 0, "victim: a seller who closed the app after pressing publish, whose product is not on sale and who is not told why: {:?} {:?}", s.sh.desk.sh.seller.goods.as_ref().map(|g| g.said.clone()), s.sh.desk.sh.toasts.iter().map(|t| (t.head.clone(), t.detail.clone())).collect::<Vec<_>>());
}

fn list_again(s: &mut Door) {
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.sh.desk.sh.flows = Some(crate::house::flows::load(&data, &me, false, false, crate::house::desk::wall_now(), None));
}

fn told(s: &Door) -> usize {
    s.sh.desk.sh.toasts.iter().filter(|t| t.detail.as_deref() == Some(wa::E_AHEAD_EXPIRED)).count()
}

fn ends(s: &mut Door, f: &Flow) {
    wf::change(&s.d.b.data, &s.d.b.me, &f.id, |x| x.put(eravon_wallet::gasless::KEEP_ENDED, "expired")).expect("the exchange lapses");
    list_again(s);
}

#[test]
fn an_exchange_that_lapsed_is_kept_until_someone_can_be_told() {
    if !alone(&name("an_exchange_that_lapsed_is_kept_until_someone_can_be_told"), FLAG) {
        return;
    }
    let mut s = Door::open("lapsed-later", Seat::Buyer);
    s.quiet();
    lapsed(&mut s, crate::house::ahead::FOR_PAY, format!("{{\"link\":\"{}&max=2\"}}", link()));
    let page = crate::house::paylink::ahead_tests::tests::page();
    s.sh.desk.sh.paylink = Some(page);
    let (go, wait) = std::sync::mpsc::channel::<()>();
    assert!(s.sh.house_spawn(crate::task::Kind::PayLink, crate::house::desk::Site::Page, crate::house::flow::Ask::Asked, move |_| {
        let _ = wait.recv();
        crate::house::landed::Landed::Sync(None, None)
    }));
    for _ in 0..2 {
        list_again(&mut s);
        crate::house::exec::resume_ahead(&mut s.sh);
        assert_eq!((told(&s), on_disk(&s)), (0, 1), "victim: a buyer paying for something else when the list was read, never told the other payment was not made");
    }
    let _ = go.send(());
    s.quiet();
    assert!(s.sh.desk.sh.go(crate::house::seller::Leave::Seat(crate::house::shell::Seat::Seller)));
    list_again(&mut s);
    crate::house::exec::resume_ahead(&mut s.sh);
    assert_eq!((told(&s), on_disk(&s)), (0, 1), "victim: a buyer who opened the app on the seller seat and is never told on the buyer seat");
    assert!(s.sh.desk.sh.go(crate::house::seller::Leave::Seat(crate::house::shell::Seat::Buyer)));
    list_again(&mut s);
    crate::house::exec::resume_ahead(&mut s.sh);
    assert_eq!((told(&s), on_disk(&s)), (1, 0), "told once, and gone then");
    list_again(&mut s);
    crate::house::exec::resume_ahead(&mut s.sh);
    assert_eq!(told(&s), 1);
    s.quiet();
}

#[test]
fn an_exchange_still_open_when_the_app_opened_and_lapsed_later_is_told_too() {
    if !alone(&name("an_exchange_still_open_when_the_app_opened_and_lapsed_later_is_told_too"), FLAG) {
        return;
    }
    let mut s = Door::open("lapsed-while-open", Seat::Buyer);
    s.quiet();
    let page = crate::house::paylink::ahead_tests::tests::page();
    let f = swap(&s.d.b.me, crate::house::ahead::FOR_PAY, format!("{{\"attached\":true,\"link\":\"{}\"}}", link()));
    for on_the_page in [true, false] {
        wf::begin(&s.d.b.data, &s.d.b.me, f.clone()).expect("a record");
        seen(&mut s, &f, State::Open);
        s.sh.desk.sh.paylink = None;
        s.sh.desk.ahead_tried.clear();
        crate::house::exec::resume_ahead(&mut s.sh);
        s.quiet();
        assert_eq!(s.sh.desk.ahead_tried, vec!["g1".to_string()], "the link is open and waits for the buyer to press");
        s.sh.desk.sh.paylink = Some(page.clone());
        assert!(s.sh.desk.sh.go(crate::house::seller::Leave::Page(Some(if on_the_page { crate::house::seller::Page::PayLink } else { crate::house::seller::Page::Orders }))));
        let before = told(&s);
        ends(&mut s, &f);
        crate::house::exec::resume_ahead(&mut s.sh);
        let said = s.sh.desk.sh.paylink.as_ref().and_then(|p| p.paid.as_ref()).and_then(|r| r.as_ref().err()).map(|e| e.name.clone());
        let want = if on_the_page { (Some(wa::E_AHEAD_EXPIRED.to_string()), 0) } else { (None, 1) };
        assert_eq!((said, told(&s) - before), want, "on the page {on_the_page}: victim: a buyer who comes back to an exchange still open, waits, and is never told it lapsed with nothing paid");
        assert_eq!(on_disk(&s), 0);
    }
    s.quiet();
}

#[test]
fn a_lapsed_exchange_whose_link_opens_no_more_is_still_told_to_the_buyer() {
    if !alone(&name("a_lapsed_exchange_whose_link_opens_no_more_is_still_told_to_the_buyer"), FLAG) {
        return;
    }
    let mut s = Door::open("lapsed-torn", Seat::Buyer);
    s.quiet();
    lapsed(&mut s, crate::house::ahead::FOR_PAY, format!("{{\"link\":\"{}\"}}", link()));
    crate::house::exec::resume_ahead(&mut s.sh);
    s.quiet();
    let asked = s.sh.desk.sh.paylink.clone();
    let page = crate::house::paylink::ahead_tests::tests::page();
    let bad = crate::house::seller::Said::bad(crate::house::paylink::NOT_LISTING, String::new());
    if let Some(p) = asked.filter(|p| p.resume.is_some()) {
        s.sh.desk.sh.paylink = Some(crate::house::paylink::PayLink { resume: p.resume, lapsed: p.lapsed, opened: Some(Err(bad)), ..page });
        crate::house::exec::resumed_pay(&mut s.sh);
    }
    assert_eq!((told(&s), on_disk(&s)), (1, 0), "victim: a buyer whose link opens no more, shown only that the link is bad");
    s.quiet();
}

#[test]
fn a_lapsed_exchange_whose_job_reads_no_more_is_still_told_to_the_seller() {
    if !alone(&name("a_lapsed_exchange_whose_job_reads_no_more_is_still_told_to_the_seller"), FLAG) {
        return;
    }
    let mut s = Door::open("lapsed-torn-seller", Seat::Seller);
    s.quiet();
    lapsed(&mut s, crate::house::ahead::FOR_RESTOCK, "{}".into());
    crate::house::exec::resume_ahead(&mut s.sh);
    assert_eq!((told(&s), on_disk(&s)), (1, 0), "victim: a seller whose restock was never sent and who is told nothing");
    s.quiet();
}

#[test]
fn a_seller_whose_exchange_lapsed_after_it_was_taken_up_is_told() {
    if !alone(&name("a_seller_whose_exchange_lapsed_after_it_was_taken_up_is_told"), FLAG) {
        return;
    }
    let mut s = Door::open("lapsed-seller-later", Seat::Seller);
    s.quiet();
    let f = lapsed(&mut s, crate::house::ahead::FOR_POST, "{\"ids\":[\"p1\"]}".into());
    s.sh.desk.ahead_tried = vec![f.id.clone()];
    list_again(&mut s);
    crate::house::exec::resume_ahead(&mut s.sh);
    s.quiet();
    let said = s.sh.desk.sh.seller.goods.as_ref().and_then(|g| g.said.as_ref()).is_some_and(|x| x.name.contains(wa::E_AHEAD_EXPIRED));
    assert!((said || told(&s) == 1) && on_disk(&s) == 0, "victim: a seller whose exchange outlived a lock and then lapsed, whose product is not on sale and who is told nothing");
}
