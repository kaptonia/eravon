use super::bench::{alone, case, INSTANCE, NOW, SELLER};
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
    let logic = eravon_literals::constants::STANDARD_TABLE.logic;
    let mut salt = [0u8; 32];
    salt[31] = 7;
    eravon_terms::derive::create2(eravon_literals::constants::PUBLIC_DEPLOYER, &salt, &eravon_terms::derive::keccak(&eravon_terms::derive::initcode(logic))).to_ascii_lowercase()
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
        let mut facts = super::facts::load_case(data, me, Some(1), INSTANCE).expect("the case is kept");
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
        books.iter().flat_map(|b| b.entries.iter()).filter(|e| !e.mine).filter_map(|e| eravon_casepost::letter::read(&e.letter)).map(|l| (l.event.content.clone(), l.blobs.first().map(|b| b.name.clone()))).collect()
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
    let entered = super::ops::enter(&x, &c, "all", "AAA-1", None).expect("entered, and the process ends before its number is written down");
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
