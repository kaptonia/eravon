use super::bench::{alone, case, case_at, NOW, SELLER};
use super::bench_live::FLAG;
use super::evidence_live::Desk;
use crate::house::orders::Key;
use eravon_casepost::post;
use eravon_cli::deskops::autodeliver::{self as ad, Item, Row};
use eravon_goods::draft::Draft;
use eravon_goods::goods::auto::{self, Mode, State};
use eravon_galeed::Value;
use eravon_store::record::Kind;
use eravon_store::vault::Seat;
use eravon_watch::order::{self, Order};

const HASH: &str = "0x7777777777777777777777777777777777777777777777777777777777777777";

fn placed() -> String {
    case_at().to_string()
}

fn name(t: &str) -> String {
    format!("house::post::auto_live::{t}")
}

struct Shop {
    d: Desk,
}

impl Shop {
    fn new(tag: &str) -> Shop {
        let s = Shop { d: Desk::new(tag, Seat::Seller) };
        s.d.chain.on(|t| (t.phase, t.opened, t.placed) = (Some(1), Some(0x30), Some(placed())));
        let (data, me) = (&s.d.b.data, &s.d.b.me);
        let st = eravon_vault::store::open_write(data, "t", NOW).expect("writable");
        let f = |k: &str, v: &str| (k.to_string(), v.to_string());
        st.put(me, Kind::Product, "p1", &[f("draft", "false"), f("version", "1"), f("listed", "true"), f("chainId", "1"), f("termsId", "terms-p1-v1")], &[(eravon_goods::goods::PART_DRAFT.into(), Draft { name: "模板".into(), price: "5".into(), ..Draft::default() }.seal())], NOW).expect("the product");
        st.put(me, Kind::TermsDocument, "terms-p1-v1", &[f("termsHash", HASH)], &[], NOW).expect("its terms");
        drop(st);
        let mut facts = super::facts::load_case(data, me, Some(1), case_at()).expect("the case is kept");
        facts.venue = placed();
        super::facts::keep_case(data, me, &facts).expect("the order's own case");
        s
    }

    fn desk(&self) -> ad::Desk<'_> {
        ad::Desk { data: &self.d.b.data, writer: "t", me: &self.d.b.me, now: NOW }
    }

    fn order(&self, id: &str) {
        let buyer = buyer_key();
        let t = |k: &str, v: &str| (k.to_string(), Value::Str(v.into()));
        let mut m = vec![t("v", "eravon.receipt/1"), t("termsHash", HASH), ("candidate".into(), Value::Int(0)), t("buyerKey", &buyer), t("buyerPayout", &buyer), ("openBy".into(), Value::Int(NOW + 60)), t("prev", &format!("0x{}", "0".repeat(40))), t("sig", "")];
        m.sort_by(|a, b| a.0.cmp(&b.0));
        let none = String::new;
        let o = Order { id: id.into(), case_id: case().case_id, instance: placed(), buyer_key: buyer.clone(), buyer_payout: buyer, verdict: none(), token: none(), need: none(), open_by: NOW + 60, candidate: 0, expiry: 0, state: order::State::Deployed, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: none(), opened: 0, extra: Vec::new() };
        order::save(&self.d.b.data, "t", NOW, &self.d.b.me, &o, &[(order::part_receipt(), eravon_galeed::canon::canonical(&Value::Obj(m)).expect("canonical"))]).expect("the order is kept");
    }

    fn round(&self) -> Vec<Row> {
        let b = &self.d.b;
        let key = Key::of(&b.session, &b.me);
        let ways = crate::house::orders::AutoWays { data: &b.data, addr: &b.me, key: &key };
        super::auto::round(&ad::Round { data: &b.data, writer: "t", me: &b.me, now: NOW, session: &b.session, ways: &ways })
    }

    fn buyer_reads(&self) -> Vec<(String, Option<String>)> {
        self.d.b.pull_seller();
        let books = post::books(&self.d.b.seller, &self.d.b.seller.me).expect("the buyer's books");
        books.iter().flat_map(|b| b.entries.iter()).filter(|e| !e.mine && eravon_casepost::hidden::read(&e.letter.content).is_none()).filter_map(|e| eravon_casepost::letter::read(&e.letter)).map(|l| (l.event.content.clone(), l.blobs.first().map(|b| b.name.clone()))).collect()
    }

    fn judge_reads(&self) -> Vec<String> {
        self.d.b.judge().pull(&self.d.b.chain.reading()).expect("the judge pulls").into_iter().map(|k| k.letter.event.content).collect()
    }

    fn claims(&self) -> usize {
        self.d.chain.sent()
    }

    fn plan(&self, id: &str) -> auto::Plan {
        auto::plan(&self.d.b.data, &self.d.b.me, id).expect("read").expect("a plan")
    }
}

fn buyer_key() -> String {
    super::bench::address(&SELLER)
}

fn state(r: &[Row]) -> Vec<(State, String)> {
    r.iter().map(|r| (r.state, r.why.clone())).collect()
}

#[test]
fn an_order_opened_after_it_was_set_up_is_sent_whole_then_claimed_once() {
    if !alone(&name("an_order_opened_after_it_was_set_up_is_sent_whole_then_claimed_once"), FLAG) {
        return;
    }
    let s = Shop::new("auto-same");
    s.d.b.judge().setup(true).expect("the judge is set up");
    s.order("before");
    s.desk().text("p1", "谢谢购买,说明见附件。").expect("a text");
    s.desk().files("p1", vec![("模板.zip".into(), b"PK template".to_vec()), ("read-me.txt".into(), b"hello".to_vec())], true).expect("two files");
    s.desk().mode("p1", Mode::Same).expect("on");
    assert!(s.round().is_empty() && s.buyer_reads().is_empty(), "victim: a buyer served by hand who is served again");
    s.order("o1");
    s.d.chain.on(|t| t.seats[0].2 = 0);
    assert!(s.round().is_empty(), "nothing goes out before the judge accepts");
    s.d.chain.on(|t| t.seats[0].2 = 1);
    assert_eq!(state(&s.round()), vec![(State::Claimed, String::new())]);
    let got = s.buyer_reads();
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(got.iter().any(|(t, f)| t == "谢谢购买,说明见附件。" && f.is_none()) && got.iter().any(|(_, f)| f.as_deref() == Some("模板.zip")), "{got:?}");
    let told = s.judge_reads();
    assert_eq!(told.iter().filter_map(|t| eravon_casepost::hidden::read(t)).map(|m| m.of.word()).collect::<Vec<_>>().len(), 3, "{told:?}");
    assert!(told.len() == 3 && told.iter().all(|t| !t.contains("谢谢购买") && !t.contains("模板")), "victim: a seller of digital goods whose judge holds every code sold, with no dispute: {told:?}");
    assert_eq!(s.claims(), 1);
    let kept = eravon_dispute::outbox::list(&s.d.b.data, &s.d.b.me).expect("kept for the judge");
    let listed: Vec<String> = eravon_evidence::sheet::check(&kept[0].manifest_bytes).expect("the list reads").files.iter().map(|f| f.name().to_string()).collect();
    assert_eq!((kept.len(), listed.len()), (1, 3), "{listed:?}");
    assert!(listed.contains(&"delivery.txt".to_string()) && kept[0].plain.iter().any(|(n, _, b)| n == "file-1.zip" && b == b"PK template"), "victim: a seller in a dispute whose judge never gets what was delivered");
    assert!(s.round().is_empty(), "a delivered order is left alone");
    let (data, me) = (&s.d.b.data, &s.d.b.me);
    let done = eravon_deliver::deliver::delivery(data, me, &order::load(data, me, "o1").expect("the order")).expect("the delivery is kept");
    assert_eq!(done.note, ad::NOTE);
    let out = std::path::Path::new(data).with_extension("saved");
    let saved = ad::save_originals(data, me, "o1", &done, out.to_str().expect("a path")).expect("saved");
    assert_eq!((saved.len(), std::fs::read(out.join("file-1.zip")).expect("the file")), (3, b"PK template".to_vec()), "victim: a seller who asks for what was delivered and gets nothing");
    let _ = std::fs::remove_dir_all(&out);
    assert_eq!((s.claims(), s.buyer_reads().len()), (1, 3));
}

#[test]
fn a_round_cut_off_anywhere_gives_the_same_unit_once() {
    if !alone(&name("a_round_cut_off_anywhere_gives_the_same_unit_once"), FLAG) {
        return;
    }
    let s = Shop::new("auto-each");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.desk().units("p1", ad::lines("AAA-1\nBBB-2\n\nAAA-1\n"), true).map(|(x, same)| assert_eq!((x.left(), same), (2, 1))).expect("two units");
    s.desk().mode("p1", Mode::Each).expect("on");
    s.order("o1");
    let took = auto::take(&data, "t", &me, NOW, "p1", "o1").expect("taken").expect("a unit");
    assert_eq!(took.text, "AAA-1");
    let mut p = auto::Plan { order: "o1".into(), group: "p1".into(), state: State::Sending, at: NOW, messages: auto::messages_of(&took), ..Default::default() };
    p.messages[0].after = Some(0);
    auto::save_plan(&data, "t", &me, NOW, &p).expect("the unit is fixed");
    let c = super::case_ref(&data, &me, Seat::Seller, &placed()).expect("the case");
    let x = super::ops::Sending { s: &s.d.b.session, data: &data, me: &me, now: NOW, inline: true };
    let entered = super::ops::enter(&x, &c, "all", "AAA-1", None, super::hidden::Hiding::As(eravon_casepost::hidden::Of::Message)).expect("entered, and the process ends before its number is written down");
    assert_eq!(state(&s.round()), vec![(State::Claimed, String::new())]);
    assert_eq!(s.plan("o1").messages[0].id, entered.id, "the message already in the book is the one sent");
    assert_eq!(s.buyer_reads(), vec![("AAA-1".to_string(), None)], "victim: a buyer handed two codes, or a seller who lost one");
    let x = auto::load(&data, &me, "p1").expect("read");
    assert_eq!((x.left(), x.used(), x.cap()), (1, 1, Some(2)));
}

#[test]
fn a_buyer_without_messages_is_waited_for_and_nothing_is_claimed_until_it_reaches_them() {
    if !alone(&name("a_buyer_without_messages_is_waited_for_and_nothing_is_claimed_until_it_reaches_them"), FLAG) {
        return;
    }
    let s = Shop::new("auto-wait");
    let b = &s.d.b;
    s.desk().units("p1", vec![Item::Text("KEY".into())], true).expect("one unit");
    s.desk().mode("p1", Mode::Each).expect("on");
    s.order("o1");
    let off = eravon_casepost::host::Set { on: false, ..b.seller.set.clone() };
    b.seller.later.set(1);
    let told = post::publish(&b.seller, &b.seller.me, &off, true);
    assert!(told.iter().all(|(_, ok)| *ok));
    assert_eq!(state(&s.round()), vec![(State::Waiting, super::auto::NOT_SET_UP.to_string())]);
    assert_eq!((s.claims(), auto::load(&b.data, &b.me, "p1").expect("read").left()), (0, 1), "victim: a seller whose delivery was claimed while the buyer had nothing");
    b.seller.later.set(2);
    let told = post::publish(&b.seller, &b.seller.me, &b.seller.set, true);
    assert!(told.iter().all(|(_, ok)| *ok));
    b.refusing(&[b.seller_key()]);
    assert_eq!(s.round()[0].state, State::Sending, "no relay takes it: not claimed");
    assert_eq!(s.claims(), 0);
    b.refusing(&[]);
    assert_eq!(state(&s.round()), vec![(State::Claimed, String::new())]);
    assert_eq!((s.buyer_reads(), s.claims()), (vec![("KEY".to_string(), None)], 1));
}

#[test]
fn with_the_units_gone_no_order_opens_and_the_waiting_one_is_served_once_more_are_added() {
    if !alone(&name("with_the_units_gone_no_order_opens_and_the_waiting_one_is_served_once_more_are_added"), FLAG) {
        return;
    }
    let s = Shop::new("auto-out");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.desk().units("p1", vec![Item::Text("ONE".into())], true).expect("one unit");
    s.desk().mode("p1", Mode::Each).expect("on");
    assert_eq!(eravon_watch::limit::full(&data, &me, HASH), None);
    auto::take(&data, "t", &me, NOW, "p1", "elsewhere").expect("taken");
    s.order("o1");
    assert_eq!(eravon_watch::limit::full(&data, &me, HASH), Some((eravon_watch::limit::AUTO_OUT, eravon_watch::limit::AUTO_OUT_SAYS)), "victim: a buyer whose order opened with nothing left to give");
    assert_eq!(state(&s.round()), vec![(State::Out, String::new())]);
    assert_eq!((ad::spent(&data, &me), s.claims()), (vec!["p1".to_string()], 0));
    s.desk().units("p1", vec![Item::Text("TWO".into())], true).expect("one more");
    assert_eq!(state(&s.round()), vec![(State::Claimed, String::new())]);
    assert_eq!(s.buyer_reads(), vec![("TWO".to_string(), None)]);
    assert_eq!(eravon_watch::limit::full(&data, &me, HASH), None);
}

#[test]
fn an_order_still_waiting_when_the_mode_changes_counts_among_those_the_units_must_serve() {
    if !alone(&name("an_order_still_waiting_when_the_mode_changes_counts_among_those_the_units_must_serve"), FLAG) {
        return;
    }
    let s = Shop::new("auto-mode");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.desk().text("p1", "SAME").expect("a text");
    s.desk().mode("p1", Mode::Same).expect("on");
    s.order("o1");
    s.desk().units("p1", ad::lines("A\nB"), true).expect("two units");
    s.desk().mode("p1", Mode::Each).expect("one for each order");
    let x = auto::load(&data, &me, "p1").expect("read");
    let served = ad::due(&data, &me).iter().filter(|(o, _)| o.id == "o1").count() as u64;
    assert_eq!((served, x.cap()), (1, Some(2)), "victim: the last buyer of two units, who paid and gets nothing because the order already waiting took one");
    s.desk().mode("p1", Mode::Off).expect("off");
    s.desk().mode("p1", Mode::Each).expect("on again");
    let x = auto::load(&data, &me, "p1").expect("read");
    assert_eq!((ad::due(&data, &me).len(), x.cap()), (0, Some(3)), "one left to the seller by hand takes no unit");
}

#[test]
fn orders_that_ended_without_a_unit_leave_every_unit_for_the_ones_that_wait() {
    if !alone(&name("orders_that_ended_without_a_unit_leave_every_unit_for_the_ones_that_wait"), FLAG) {
        return;
    }
    let s = Shop::new("auto-ended");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.desk().text("p1", "SAME").expect("a text");
    s.desk().mode("p1", Mode::Same).expect("on");
    let late = NOW - 1;
    for (id, phase, accepted, window) in [("refunded-before-a-judge", 8, 0, None), ("delivered-by-hand", 2, 1, None), ("past-its-delivery-time", 1, 1, Some(late))] {
        s.order(id);
        s.d.chain.on(|t| (t.phase, t.seats[0].2, t.window) = (Some(phase), accepted, window));
        assert!(s.round().is_empty() && auto::plan(&data, &me, id).expect("read").is_none(), "{id}: nothing is written for it");
    }
    s.order("waits");
    s.desk().units("p1", ad::lines("A\nB\nC"), true).expect("three units");
    s.desk().mode("p1", Mode::Each).expect("one for each order");
    let left = |x: &auto::Settings| x.cap().expect("held to its units") as i64 - eravon_watch::limit::taken(&data, &me, "p1") as i64;
    assert_eq!(left(&auto::load(&data, &me, "p1").expect("read")), 2, "victim: a buyer who paid in full and whose order never opens, with the units still in the seller's hands");
    assert_eq!(eravon_watch::limit::full(&data, &me, HASH), None);
    s.d.chain.on(|t| (t.phase, t.seats[0].2, t.window) = (Some(1), 0, None));
    assert!(s.round().is_empty());
}

#[test]
fn orders_nobody_looked_at_since_they_ended_take_no_product_down_and_are_counted_right_by_the_next_round() {
    if !alone(&name("orders_nobody_looked_at_since_they_ended_take_no_product_down_and_are_counted_right_by_the_next_round"), FLAG) {
        return;
    }
    let s = Shop::new("auto-unseen");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.desk().text("p1", "SAME").expect("a text");
    s.desk().mode("p1", Mode::Same).expect("on");
    s.d.chain.on(|t| (t.phase, t.seats[0].2) = (Some(8), 0));
    (1..=3).for_each(|n| s.order(&format!("old-{n}")));
    s.desk().units("p1", ad::lines("A\nB"), true).expect("two units");
    s.desk().mode("p1", Mode::Each).expect("one for each order");
    let group = || eravon_goods::goods::limit::groups(&data, &me).expect("read").into_iter().find(|l| l.group == "p1").expect("the product");
    assert!(!group().revocable().is_empty() && eravon_watch::limit::taken(&data, &me, "p1") >= group().cap, "the three look as if each still took one");
    assert!(!eravon_watch::limit::due(&data, &me, &group()), "victim: a seller whose product is taken off the chain because of orders that ended long ago");
    assert!(s.round().is_empty());
    let x = auto::load(&data, &me, "p1").expect("read");
    assert_eq!((x.cap(), eravon_watch::limit::taken(&data, &me, "p1"), eravon_watch::limit::full(&data, &me, HASH)), (Some(5), 3, None));
}

#[test]
fn what_a_round_saw_and_did_not_get_to_write_holds_no_sold_out_product_on_sale() {
    if !alone(&name("what_a_round_saw_and_did_not_get_to_write_holds_no_sold_out_product_on_sale"), FLAG) {
        return;
    }
    let s = Shop::new("auto-cut");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.desk().text("p1", "SAME").expect("a text");
    s.desk().mode("p1", Mode::Same).expect("on");
    s.order("o1");
    s.desk().units("p1", ad::lines("A"), true).expect("one unit");
    s.desk().mode("p1", Mode::Each).expect("one for each order");
    let group = || eravon_goods::goods::limit::groups(&data, &me).expect("read").into_iter().find(|l| l.group == "p1").expect("the product");
    let due = || eravon_watch::limit::due(&data, &me, &group());
    let before = auto::load(&data, &me, "p1").expect("read");
    assert_eq!((before.ask.clone(), due()), (vec!["o1".to_string()], false), "the one waiting has not been looked at");
    assert_eq!(state(&s.round()), vec![(State::Claimed, String::new())]);
    let left_at = |ask: &[&str]| {
        auto::change::<eravon_goods::goods::Fault>(&data, "t", &me, NOW, "p1", |x| {
            x.ask = ask.iter().map(|a| a.to_string()).collect();
            Ok(())
        })
        .expect("as the round that was cut off left it");
    };
    left_at(&["o1"]);
    assert!(s.round().is_empty(), "its plan is over: no later round looks at it");
    assert!(due(), "victim: a buyer who pays for a sold-out product whose only order was delivered in a round that never wrote it down");
    left_at(&["no-such-order"]);
    assert!(due(), "victim: the same buyer, with the record of an order gone");
    s.order("elsewhere");
    let mut far = order::load(&data, &me, "elsewhere").expect("the order");
    far.case_id = format!("0x{}", "5".repeat(64));
    let other = |k: &str, v: &str| (k.to_string(), Value::Str(v.into()));
    let mut m = vec![other("v", "eravon.receipt/1"), other("termsHash", &format!("0x{}", "8".repeat(64))), ("candidate".into(), Value::Int(0)), other("buyerKey", &buyer_key()), other("buyerPayout", &buyer_key()), ("openBy".into(), Value::Int(NOW + 60)), other("prev", &format!("0x{}", "0".repeat(40))), other("sig", "")];
    m.sort_by(|a, b| a.0.cmp(&b.0));
    order::save(&data, "t", NOW, &me, &far, &[(order::part_receipt(), eravon_galeed::canon::canonical(&Value::Obj(m)).expect("canonical"))]).expect("kept");
    left_at(&["elsewhere"]);
    assert!(due(), "victim: the same buyer, with an order whose terms are of no version of this product");
    s.order("torn");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    eravon_vault::store::open_write(&data, "t", NOW).expect("writable").put(&me, Kind::Payload, "autosent-torn", &[f("order", "torn"), f("group", "p1"), f("state", "sending")], &[("plan.json".into(), b"{\"messages\":[".to_vec())], NOW).expect("a torn plan");
    left_at(&["torn"]);
    assert!(due(), "victim: the same buyer, with a plan on disk that no round can read");
    s.order("waits");
    left_at(&["waits"]);
    assert!(!due(), "victim: a seller whose product is taken off the chain because of an order nobody has looked at");
}

#[test]
fn an_order_delivered_by_hand_gives_its_place_back_even_when_the_round_that_saw_it_was_cut_off() {
    if !alone(&name("an_order_delivered_by_hand_gives_its_place_back_even_when_the_round_that_saw_it_was_cut_off"), FLAG) {
        return;
    }
    let s = Shop::new("auto-cut-hand");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.desk().units("p1", ad::lines("ONE"), true).expect("one unit");
    s.desk().mode("p1", Mode::Each).expect("on");
    auto::take(&data, "t", &me, NOW, "p1", "sold-before").expect("taken");
    s.order("o1");
    assert_eq!(state(&s.round()), vec![(State::Out, String::new())]);
    let was = auto::load(&data, &me, "p1").expect("read");
    s.d.chain.on(|t| t.phase = Some(2));
    assert_eq!(state(&s.round()), vec![(State::Closed, String::new())], "the seller delivered it by hand");
    let whole = auto::load(&data, &me, "p1").expect("read");
    auto::change::<eravon_goods::goods::Fault>(&data, "t", &me, NOW, "p1", |x| {
        *x = was.clone();
        Ok(())
    })
    .expect("as the round that was cut off left it");
    assert!(s.round().is_empty());
    assert_eq!(auto::load(&data, &me, "p1").expect("read").cap(), whole.cap(), "victim: a buyer who paid in full and whose order never opens, with a unit still in the seller's hands");
}

#[test]
fn a_claim_still_on_its_way_is_not_sent_again() {
    if !alone(&name("a_claim_still_on_its_way_is_not_sent_again"), FLAG) {
        return;
    }
    let s = Shop::new("auto-claim");
    s.desk().text("p1", "HELLO").expect("a text");
    s.desk().mode("p1", Mode::Same).expect("on");
    s.order("o1");
    s.d.chain.hold();
    let r = s.round();
    assert_eq!((r[0].state, r[0].why.as_str()), (State::Sent, super::auto::PENDING));
    let r = s.round();
    assert_eq!((r[0].state, r[0].why.as_str(), s.claims()), (State::Sent, super::auto::PENDING, 1), "victim: a seller who paid twice for one claim");
    s.d.chain.mine();
    s.d.chain.on(|t| t.phase = Some(2));
    assert_eq!(state(&s.round()), vec![(State::Claimed, String::new())]);
    assert_eq!((s.claims(), s.buyer_reads().len()), (1, 1));
}

#[test]
fn a_claim_one_node_alone_says_was_reverted_is_not_sent_again_and_one_the_only_node_says_it_of_is() {
    if !alone(&name("a_claim_one_node_alone_says_was_reverted_is_not_sent_again_and_one_the_only_node_says_it_of_is"), FLAG) {
        return;
    }
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let s = Shop::new("auto-one-reverted");
    s.desk().text("p1", "HELLO").expect("a text");
    s.desk().mode("p1", Mode::Same).expect("on");
    s.order("o1");
    s.d.chain.hold();
    assert_eq!((s.round()[0].state, s.claims()), (State::Sent, 1));
    let tx = s.plan("o1").tx;
    s.d.chain.on(|t| t.reverted.push(tx.clone()));
    s.d.chain.mine();
    let nodes = |more: &[&str]| {
        let all: Vec<String> = std::iter::once(s.d.chain.url.clone()).chain(more.iter().map(|x| x.to_string())).collect();
        eravon_vault::store::write_endpoints(&s.d.b.data, &s.d.b.me, &all).expect("the nodes");
    };
    nodes(&["http://127.0.0.1:9"]);
    let r = s.round();
    assert_eq!((r[0].state, r[0].why.as_str(), s.claims(), s.plan("o1").tx == tx), (State::Sent, super::auto::PENDING, 1, true), "victim: a seller whose claim one node is wrong about and who pays to send it again");
    nodes(&[]);
    s.round();
    assert_eq!(s.claims(), 2, "the only node of the table says it: sent again");
}

#[test]
fn one_delivered_by_hand_meanwhile_is_left_alone() {
    if !alone(&name("one_delivered_by_hand_meanwhile_is_left_alone"), FLAG) {
        return;
    }
    let s = Shop::new("auto-hand");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    s.desk().units("p1", vec![Item::Text("ONE".into())], true).expect("one unit");
    s.desk().mode("p1", Mode::Each).expect("on");
    auto::take(&data, "t", &me, NOW, "p1", "elsewhere").expect("taken");
    s.order("o1");
    assert_eq!(state(&s.round()), vec![(State::Out, String::new())]);
    s.d.chain.on(|t| t.phase = Some(2));
    assert_eq!(state(&s.round()), vec![(State::Closed, String::new())], "the seller delivered it by hand");
    s.desk().units("p1", vec![Item::Text("TWO".into())], true).expect("one more");
    s.d.chain.on(|t| t.phase = Some(1));
    assert!(s.round().is_empty(), "victim: a buyer served by hand who is also sent a code");
    assert_eq!((s.claims(), s.buyer_reads().len(), auto::load(&data, &me, "p1").expect("read").left()), (0, 0, 1));
    s.desk().mode("p1", Mode::Off).expect("off");
    s.order("o2");
    assert!(s.round().is_empty(), "off sends nothing");
}

#[test]
fn a_case_on_the_test_contract_that_goes_no_further_here_takes_no_unit_and_sends_nothing() {
    if !alone(&name("a_case_on_the_test_contract_that_goes_no_further_here_takes_no_unit_and_sends_nothing"), FLAG) {
        return;
    }
    let s = Shop::new("auto-trial");
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    let trial = eravon_literals::constants::TRIAL_SEPOLIA;
    let mut case_id = [0u8; 32];
    case_id[31] = 7;
    let at = eravon_standard::chain::instance_at(trial.logic, &case_id).to_ascii_lowercase();
    eravon_vault::store::found_home(&data, &me, trial.chain_id, true).expect("a test home");
    eravon_vault::store::change_home(&data, &me, |h| {
        eravon_vault::chains::set_nodes(h, trial.chain_id, vec![s.d.chain.url.clone()]);
        for c in h.chains.iter_mut() {
            c.log_indexes.clear();
            c.log_indexes_seeded.clear();
        }
    })
    .expect("the stub is the node");
    let mut facts = super::facts::load_case(&data, &me, Some(1), &placed()).expect("the case is kept");
    (facts.chain, facts.venue, facts.read, facts.ev_read) = (trial.chain_id, at.clone(), u64::MAX, u64::MAX);
    super::facts::keep_case(&data, &me, &facts).expect("the members read here");
    s.d.chain.on(|t| (t.placed, t.trial) = (None, Some(at.clone())));
    s.desk().units("p1", vec![Item::Text("KEY".into())], true).expect("one unit");
    s.desk().mode("p1", Mode::Each).expect("on");
    s.order("o1");
    let mut o = order::load(&data, &me, "o1").expect("the order");
    o.instance = at.clone();
    o.set_chain(trial.chain_id);
    order::save(&data, "t", NOW, &me, &o, &[]).expect("kept");
    let c = super::case_ref(&data, &me, Seat::Seller, &at).expect("the case");
    assert!(super::ops::members_of(&data, &me, &c.case, true).is_ok(), "who is in the case reads here");
    eravon_literals::constants::set_past_switch(false);
    assert!(s.round().is_empty());
    assert_eq!((s.claims(), s.buyer_reads().len(), auto::load(&data, &me, "p1").expect("read").left()), (0, 0, 1), "victim: a seller whose code is used up, or handed out, on a case this app does not go on with");
}
