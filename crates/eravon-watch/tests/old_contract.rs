mod common;

use common::{phase, published, status_changed, status_of, topic, word, Node, Rec, CHAIN, HEAD, NOW};
use eravon_goods::draft::Draft;
use eravon_literals::constants as k7;
use eravon_standard::abi::{self, Val};
use eravon_standard::chain::{status_col, CaseOf};
use eravon_standard::{order as a1o, sol};
use eravon_store::record::Kind;
use eravon_watch::limit::{former_owed, full, held_on, paid_on, LIMIT_FULL};
use eravon_watch::order::{self, Order, State};
use eravon_watch::Wire;

const OLD: &str = k7::FIRST_MAINNET.logic;
const NEW: &str = k7::STANDARD_TABLE.logic;
const REGISTRY: &str = "0x00000000000000000000000000000000000000e9";

fn who(b: &str) -> String {
    format!("0x{}", b.repeat(20))
}

struct Shop {
    data: String,
    me: String,
    _session: eravon_vault::session::Session,
}

impl Shop {
    fn new() -> Shop {
        let data = eravon_vault::testing::fresh();
        let me = eravon_vault::onboard::land(&data, eravon_vault::onboard::Mode::First, eravon_store::vault::Seat::Seller, "主钥", false, eravon_vault::onboard::Source::Words("test test test test test test test test test test test junk"), "48261537", None, None, NOW).expect("a first run").address.to_ascii_lowercase();
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("unlocks");
        Shop { data, me, _session: session }
    }

    fn sells(&self, id: &str, doc: &str) {
        let st = eravon_vault::store::open_write(&self.data, "watch-test", NOW).expect("writable");
        st.put(&self.me, Kind::TermsDocument, id, &[("termsHash".to_string(), hash(doc))], &[(eravon_goods::goods::PART_TERMS.to_string(), doc.as_bytes().to_vec())], NOW).expect("a version");
    }

    fn sold(&self, id: &str, doc: &str, buyer: &str, instance: &str, state: State) {
        let receipt = format!(r#"{{"buyerKey":"{buyer}","buyerPayout":"{buyer}","candidate":0,"openBy":{},"prev":"{}","sig":"","termsHash":"{}","v":"eravon.receipt/1"}}"#, NOW + 1_000, a1o::NO_PREV, hash(doc));
        let none = String::new;
        let o = Order { id: id.into(), case_id: format!("0x{}", "cd".repeat(32)), instance: instance.into(), buyer_key: buyer.into(), buyer_payout: buyer.into(), verdict: "RECEIPT_BOUND".into(), token: who("c0"), need: "1000".into(), open_by: NOW + 1_000, candidate: 0, expiry: NOW + 1_000, state, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: "paste".into(), opened: 0, extra: Vec::new() };
        order::save(&self.data, "watch-test", NOW, &self.me, &o, &[(order::part_terms(), doc.as_bytes().to_vec()), (order::part_receipt(), receipt.into_bytes())]).expect("kept");
    }
}

fn hash(doc: &str) -> String {
    a1o::hex_of(&eravon_terms::doc::terms_hash(doc.as_bytes()))
}

fn series(logic: &str, stage: u64) -> String {
    let staged = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/terms-corpus/docs/d3716_ok_series.md")).expect("series sample");
    let was = eravon_terms::doc::terms(staged.as_bytes()).expect("terms").logic;
    staged.replace(&was, &logic.to_ascii_lowercase()).replace("\"stage\":1,", &format!("\"stage\":{stage},"))
}

fn stage_of(ended: bool, buyer_bps: u64, case: &[u8; 32]) -> String {
    [word(1), word(2), word(u64::from(ended)), word(buyer_bps), word(0), a1o::hex_of(case)[2..].to_string()].concat()
}

#[test]
fn a_version_stays_up_once_an_order_of_it_is_paid_in_full_and_for_every_later_installment() {
    let s = Shop::new();
    let node = Node::start();
    let (t, table) = node.wire();
    let w = Wire { t: &t, table: &table, chain_id: CHAIN, logic: NEW, registries: &[] };
    let expiry = eravon_terms::doc::terms(series(OLD, 1).as_bytes()).expect("terms").expiry;
    node.on(|x| x.now = expiry - 100);
    let docs: Vec<String> = (1..=3).map(|n| series(OLD, n)).collect();
    for (n, d) in docs.iter().enumerate() {
        s.sells(&format!("terms-old{}-v1", n + 1), d);
        s.sells(&format!("terms-new{}-v1", n + 1), &series(NEW, n as u64 + 1));
    }
    let up = || docs.iter().map(|d| held_on(&s.data, &s.me, &hash(d)) || paid_on(&w, &s.data, &s.me, &hash(d))).collect::<Vec<bool>>();
    let owed = || former_owed(&w, &s.data, &s.me).expect("read");
    let case = |n: u8| [n; 32];
    let at: Vec<String> = (1..=3).map(|n| node.case_on(OLD, &case(n))).collect();
    let buyer = who("c1");
    node.on(|x| at.iter().for_each(|a| drop(x.codes.remove(a))));
    assert_eq!(up(), [false; 3], "nobody ordered");
    s.sold("o1", &docs[0], &buyer, &at[0], State::Awaiting);
    assert_eq!((up(), owed()), (vec![false; 3], 0), "a receipt with nothing paid under it keeps nothing");
    s.sold("o1", &docs[0], &buyer, &at[0], State::Short);
    node.on(|x| x.balances.insert(at[0].clone(), 999));
    assert_eq!((up(), owed()), (vec![false; 3], 0), "part of the price is not paid");
    node.on(|x| x.balances.insert(at[0].clone(), 1000));
    assert_eq!((up(), owed()), (vec![true; 3], 1), "victim: a buyer who just paid in full, whose link the seller takes down before this machine has heard");
    let opened = |n: usize| {
        node.on(|x| {
            x.balances.remove(&at[n]);
            x.codes.insert(at[n].clone(), common::runtime(OLD));
            x.stages.insert(at[n].clone(), stage_of(false, 0, &case(n as u8 + 1)));
        });
        s.sold(&format!("o{}", n + 1), &docs[n], &buyer, &at[n], State::Deployed);
    };
    opened(0);
    assert_eq!(up(), [false, true, true], "victim: a buyer in the first of three installments who finds the third taken down");
    node.on(|x| x.stages.insert(at[0].clone(), stage_of(true, 0, &case(1))));
    assert_eq!(up(), [false, true, true], "the first is done in the seller's favour: the second can be paid");
    node.on(|x| x.stages.insert(at[0].clone(), stage_of(true, 2_500, &case(1))));
    assert_eq!(up(), [false; 3], "the buyer took a share back: the series goes no further");
    node.on(|x| x.stages.insert(at[0].clone(), stage_of(true, 0, &case(1))));
    s.sold("o2", &docs[1], &buyer, &at[1], State::Awaiting);
    node.on(|x| x.balances.insert(at[1].clone(), 1000));
    assert_eq!(up(), [false, true, true]);
    opened(1);
    assert_eq!(up(), [false, false, true], "the second runs: only the third is still to come");
    node.on(|x| x.now = expiry + 1);
    assert_eq!(up(), [false; 3], "past its day the link takes no payment");
    node.on(|x| x.now = expiry - 100);
    s.sold("o2", &docs[1], &buyer, &at[1], State::Cancelled);
    s.sold("o1", &docs[0], &buyer, &at[0], State::Cancelled);
    assert_eq!(up(), [false; 3], "victim: a seller whose old links stay up for ever for an order taken back in full");
    s.sold("o1", &docs[0], &buyer, &at[0], State::Deployed);
    node.on(|x| x.down = true);
    assert!(paid_on(&w, &s.data, &s.me, &hash(&docs[2])), "a node that does not answer takes nothing down");
    node.on(|x| x.down = false);
    s.sold("n1", &series(NEW, 1), &buyer, &node.case_on(NEW, &case(9)), State::Deployed);
    assert!(!paid_on(&w, &s.data, &s.me, &hash(&series(NEW, 2))), "a series on the contract in use is signed again as before");
}

#[test]
fn a_capped_product_does_not_oversell_on_a_link_of_the_last_contract() {
    let s = Shop::new();
    let (old, new) = (series(OLD, 1), series(NEW, 1));
    s.sells("terms-p1-v1", &old);
    s.sells("terms-p1-v2", &new);
    let st = eravon_vault::store::open_write(&s.data, "watch-test", NOW).expect("writable");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let draft = Draft { name: "模板".into(), price: "5".into(), limit_orders: true, max_orders: Some(2), ..Draft::default() };
    st.put(&s.me, Kind::Product, "p1", &[f("draft", "false"), f("version", "2"), f("listed", "true"), f("chainId", "1"), f("termsId", "terms-p1-v2")], &[(eravon_goods::goods::PART_DRAFT.into(), draft.seal())], NOW).expect("a product");
    drop(st);
    let taken = |h: &str| full(&s.data, &s.me, &hash(h)).map(|(n, _)| n);
    s.sold("o1", &old, &who("c1"), &who("a1"), State::Deployed);
    s.sold("o2", &old, &who("c2"), &who("a2"), State::Ready);
    assert_eq!((taken(&old), taken(&new)), (None, None), "one of two");
    s.sold("o3", &new, &who("c3"), &who("a3"), State::Deployed);
    assert_eq!(taken(&old), Some(LIMIT_FULL), "victim: a seller of two whose third is opened from an old link after the contract changed");
    assert_eq!(taken(&new), Some(LIMIT_FULL), "the orders on the last contract count on the new link too");
}

#[test]
fn a_judge_who_paused_opens_no_paid_order_of_the_last_contract() {
    let node = Node::start();
    let (t, table) = node.wire();
    let judge = who("d1");
    let offered = "11".repeat(32);
    let doc = format!(r#"{{"amanah":{{"entry_id":"0x{offered}"}},"issued":1790000000,"judge":"{judge}","kind":"galeed.judge/1","ledger":{{"basis":{{"chains":[]}},"root":"{judge}"}},"name":"乙","seal":[1,2]}}"#);
    node.on(|x| x.recs.push(published(REGISTRY, &judge, doc.as_bytes(), HEAD - 50)));
    let terms = series(OLD, 1);
    let d = eravon_terms::doc::terms(terms.as_bytes()).expect("terms");
    let mut o = eravon_watch::paste::order_of(terms.as_bytes(), 0, &who("c1"), &who("c1"), NOW + 60, a1o::NO_PREV).expect("an order");
    o.offer.judge = judge.clone();
    o.offer.guild = a1o::NO_PREV.into();
    let registries = [REGISTRY.to_string()];
    let w = Wire { t: &t, table: &table, chain_id: CHAIN, logic: NEW, registries: &registries };
    let name = |logic: &str| eravon_watch::act::check(&w.under(logic), &o).expect_err("not opened here").name;
    assert_eq!(d.logic.to_ascii_lowercase(), OLD.to_ascii_lowercase());
    assert_ne!(name(OLD), eravon_cands::act::E_JUDGE_PAUSED, "taking cases: it goes on to the ledger");
    assert_eq!(name(NEW), eravon_cands::act::E_JUDGE_AMANAH, "a new order takes what the judge offers now");
    node.on(|x| x.recs.push(status_changed(REGISTRY, &judge, false, HEAD - 10)));
    assert_eq!(name(OLD), eravon_cands::act::E_JUDGE_PAUSED, "victim: a judge who stopped taking cases and is seated by an order of the last contract");
}

#[test]
fn a_guild_case_on_the_last_contract_draws_from_the_list_kept_under_that_contract() {
    let node = Node::start();
    let (t, table) = node.wire();
    let w = Wire { t: &t, table: &table, chain_id: CHAIN, logic: NEW, registries: &[] };
    let case = [0x21; 32];
    let instance = node.case_on(OLD, &case);
    let guild = who("d2");
    let words = [format!("0x{}", "11".repeat(32)), format!("0x{}", "22".repeat(32))];
    let list = |members: &[String]| -> (String, Vec<Val>) {
        let hash = eravon_roster::pool::panel_hash(members, &words).expect("a hash");
        let m = members.iter().map(|m| Val::Addr(a1o::addr_of("member", m).expect("an address"))).collect();
        let h = words.iter().map(|h| Val::B32(a1o::b32_of("word", h).expect("a word"))).collect();
        (hash, vec![Val::Arr(m), Val::Arr(h)])
    };
    let engaged = |logic: &str, members: &[String], block: u64| {
        let key = a1o::hex_of(&eravon_terms::derive::proxy_code_hash(logic));
        let mut rest = list(members).1;
        let mut n = [0u8; 32];
        n[31] = 3;
        let mut data = vec![Val::U256(n), Val::Addr(a1o::addr_of("guild", &guild).expect("an address"))];
        data.append(&mut rest);
        n[24..].copy_from_slice(&(NOW + 9_000).to_be_bytes());
        data.extend([Val::B32([0; 32]), Val::U256(n), Val::Addr([0; 20]), Val::B32([0; 32])]);
        Rec { address: k7::PANEL.to_ascii_lowercase(), topics: vec![a1o::hex_of(&sol::BOOK_ENGAGED.topic0()), topic(&guild), key], data: a1o::hex_of(&abi::encode(&data)), block, tx: format!("0x{block:064x}") }
    };
    let (then, now) = ([who("f1"), who("f2")], [who("f3"), who("f4")]);
    let frozen = list(&then).0;
    node.on(|x| {
        x.recs = vec![engaged(OLD, &then, HEAD - 90), engaged(NEW, &now, HEAD - 20)];
        let mut cols = phase(1, 0);
        cols.extend([(status_col::PENDING_REDRAW, word(1)), (status_col::DRAW_BLOCK, word(HEAD - 5)), (status_col::PANEL_INDEX, word(3)), (status_col::ROOT, topic(&guild)[2..].to_string()), (status_col::PANEL_HASH, frozen[2..].to_string())]);
        x.statuses.insert(instance.clone(), status_of(&cols));
        x.stages.insert(instance.clone(), stage_of(false, 0, &case));
    });
    let (members, _) = eravon_watch::pool::draw_lists(&w, &instance, CaseOf::Id(&case)).expect("victim: a guild order of the last contract whose judge nobody can draw").expect("due");
    assert_eq!(members, then, "the members the case froze, not those taking cases on the new contract");
    let call = eravon_watch::pool::draw_due(&w, &instance, CaseOf::Id(&case)).expect("read").expect("a call");
    assert!(call.to.eq_ignore_ascii_case(&instance));
}

#[test]
fn a_draw_past_its_day_on_the_last_contract_is_ended_like_one_on_the_contract_in_use() {
    use eravon_watch::pool::{advance_due, Due};
    let node = Node::start();
    let (t, table) = node.wire();
    let w = Wire { t: &t, table: &table, chain_id: CHAIN, logic: NEW, registries: &[] };
    for (i, logic) in [OLD, NEW].into_iter().enumerate() {
        let case = [0x41 + i as u8; 32];
        let instance = node.case_on(logic, &case);
        let waits = |until: u64| {
            node.on(|x| {
                let mut cols = phase(3, 0);
                cols.extend([(status_col::PENDING_REDRAW, word(1)), (status_col::DRAW_BLOCK, word(HEAD - 5)), (status_col::REDRAW_DEADLINE, word(until))]);
                x.statuses.insert(instance.clone(), status_of(&cols));
                x.stages.insert(instance.clone(), stage_of(false, 0, &case));
            });
            advance_due(&w, &instance, &case, 0).expect("read")
        };
        assert_eq!(waits(NOW - 1), Due::Draw, "victim: a party to an old case with no judge drawn in time, whose money nobody can share out: {logic}");
        assert_eq!(waits(NOW + 60), Due::No, "{logic}");
    }
}
