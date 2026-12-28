mod common;

use app::house::shell::{Seat, Shell};
use common::{node, Home, Node, Scene, PIN};
use eravon_orders::status::Word;
use eravon_store::record::Kind;
use std::sync::{Arc, Mutex};

const NOW: u64 = 1_758_412_900;
const ORDERS: usize = 12;
const ENDED: usize = 4;
const CHAINS: [u64; 2] = [1, 31_338];
const OPEN_BY: u64 = 1_700_086_400;

fn instance(n: usize) -> String {
    let mut case = [0u8; 32];
    case[24..].copy_from_slice(&(n as u64 + 1).to_be_bytes());
    eravon_standard::chain::instance_at(eravon_literals::constants::STANDARD_TABLE.logic, &case).to_ascii_lowercase()
}

fn put_orders(h: &Home, me: &str) {
    let s = eravon_vault::store::open_write(h.data_s(), "t", NOW).expect("writable");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let pack = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/packs/p001_ok.json")).expect("a pack");
    for n in 0..ORDERS {
        let mut fields = vec![f("instance", &instance(n)), f("mode", "key"), f("caseId", &format!("0x{:064x}", n + 1))];
        if n < ENDED {
            fields.push(f("state", "expired"));
        }
        s.put(me, Kind::OrderFile, &format!("o-{n:04}"), &fields, &[("pack.json".into(), pack.clone())], NOW).expect("the order");
    }
    drop(s);
    eravon_store::writer::let_go(h.data_s());
}

fn put_goods(h: &Home, me: &str) {
    let s = eravon_vault::store::open_write(h.data_s(), "t", NOW).expect("writable");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let draft = eravon_goods::draft::Draft::default().seal();
    for n in 0..3 {
        let id = format!("p-{n:04}");
        s.put(me, Kind::TermsDocument, &format!("terms-{id}-v1"), &[f("termsHash", "0x01")], &[(eravon_goods::goods::PART_TERMS.into(), b"{}".to_vec())], NOW).expect("the terms");
        s.put(me, Kind::Payload, &eravon_goods::goods::listing_id(&id, 1), &[f("expiry", "1958412900"), f("version", "1"), f("link", "eravon://pay"), f("postedTx", "0x02"), f("postedHash", "0x03")], &[], NOW).expect("the listing");
        let fields = [f("title", "p"), f("draft", "false"), f("version", "1"), f("listed", "true"), f("chainId", "1"), f("termsHash", "0x01"), f("termsId", &format!("terms-{id}-v1")), f("pending", "payout")];
        s.put(me, Kind::Product, &id, &fields, &[(eravon_goods::goods::PART_DRAFT.into(), draft.clone())], NOW).expect("the product");
    }
    drop(s);
    eravon_store::writer::let_go(h.data_s());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Work {
    opened: u64,
    unpacked: u64,
    recovered: u64,
}

fn work() -> Work {
    Work { opened: eravon_vault::round::reads().records, unpacked: eravon_vault::kept::worked_anew(), recovered: eravon_galeed::sign::recoveries() }
}

fn since(was: Work) -> Work {
    let now = work();
    Work { opened: now.opened - was.opened, unpacked: now.unpacked - was.unpacked, recovered: now.recovered - was.recovered }
}

const NONE: Work = Work { opened: 0, unpacked: 0, recovered: 0 };

struct Desk<'a> {
    h: &'a Home,
    s: &'a eravon_vault::session::Session,
    nodes: &'a [(u64, Node)],
    shell: Shell,
    turn: u64,
    dear: bool,
}

impl Desk<'_> {
    fn leg(&mut self, me: &str, seat: Seat, time: u64) {
        self.turn += 1;
        for (c, n) in self.nodes {
            n.set(Scene {
                chain: Some(*c),
                logs: Some("[]".into()),
                call: Some(format!("{time:064x}")),
                head: common::ok(&format!("\"0x{:x}\"", 0x40 + self.turn)),
                codes: (0..ENDED).map(instance).collect(),
                time: Some(time),
                code: Some(eravon_standard::order::hex_of(&eravon_terms::derive::runtime(eravon_literals::constants::STANDARD_TABLE.logic))),
                base: (!self.dear).then_some("0x1"),
                ..Scene::default()
            });
            n.questions.lock().unwrap_or_else(|e| e.into_inner()).clear();
        }
        let data = self.h.data_s();
        let legs = self
            .nodes
            .iter()
            .map(|(c, n)| {
                let table = eravon_chain::endpoints::Table::new(*c, vec![n.url.clone()]).expect("a table");
                let plan = app::house::refresh::plan(self.s, data, me, seat, app::house::refresh::Cause::Period, None, NOW + self.turn * 60, app::house::Ticket::standing()).expect("a plan");
                app::house::refresh::Leg { table, refresh: Some((plan, self.shell.book_on(*c).cloned())), name: c.to_string() }
            })
            .collect::<Vec<_>>();
        let mut landed = 0;
        let shell = &mut self.shell;
        app::house::refresh::trip(legs, std::time::Duration::from_secs(60), Arc::new(Mutex::new(Vec::new())), me.to_string(), Arc::new(Mutex::new(Vec::new())), &|| true, |chain, name, tick, failed, late| {
            let why = tick.as_ref().and_then(|t| t.pass.as_ref()).and_then(|p| p.failed.clone());
            assert!(!late && failed.is_none() && why.is_none(), "chain {chain}: {failed:?} {why:?}");
            assert!(app::house::sync::land(shell, data, chain, &name, tick, None));
            landed += 1;
        });
        assert_eq!(landed, self.nodes.len());
    }

    fn page(&self, me: &str, seat: Seat) {
        eravon_vault::round::within(&eravon_vault::round::Round::begin(), || {
            for (c, _) in self.nodes {
                match seat {
                    Seat::Buyer => drop(app::house::buyer_home::BHome::open_on(self.s, self.h.data_s(), me, *c)),
                    Seat::Seller => drop(app::house::home::Home::open_on(self.h.data_s(), me, *c)),
                }
            }
        });
    }

    fn shown(&self, me: &str) -> Vec<(Result<Word, String>, Option<bool>)> {
        let kept = self.shell.book_on(1).expect("read").kept.clone();
        let rows = eravon_chain::recall::within(&eravon_chain::recall::Recall::over(kept), || app::house::buyer_orders::BOrders::load_on(self.s, self.h.data_s(), me, 1));
        let mut rows = rows.rows.expect("read").expect("rows");
        rows.sort_by(|a, b| a.record.cmp(&b.record));
        rows.iter().map(|r| (r.row.status.as_ref().map(|s| s.word).map_err(|(n, _)| n.clone()), r.budget.as_ref().and_then(|b| b.as_ref().ok()).map(|b| b.lapsed || b.emptied.is_some()))).collect()
    }

    fn told_of_gas(&self, me: &str) -> usize {
        let kept = self.shell.book_on(1).expect("read").kept.clone();
        let h = eravon_chain::recall::within(&eravon_chain::recall::Recall::over(kept), || app::house::home::Home::open_on(self.h.data_s(), me, 1));
        h.notes.expect("the notices").iter().filter(|n| n.kind == eravon_home::notes::Kind::Gas).count()
    }

    fn logs_asked_of(&self, at: &str) -> usize {
        let at = at.trim_start_matches("0x").to_ascii_lowercase();
        self.nodes.iter().map(|(_, n)| n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, p)| m == "eth_getLogs" && p.to_ascii_lowercase().contains(&at)).count()).sum()
    }
}

#[test]
fn a_still_round_unpacks_nothing_and_an_order_past_its_day_still_turns() {
    let mut h = Home::bare("round-still");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address");
    // SAFETY: this test is the only one in its process; every read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let buyer = eravon_vault::accounts::other_seat(h.data_s(), &h.address).expect("the identity's buyer seat");
    let seller = h.address.clone();
    let nodes: Vec<(u64, Node)> = CHAINS.into_iter().map(|c| (c, node())).collect();
    for me in [&seller, &buyer] {
        eravon_vault::store::change_home(h.data_s(), me, |s| {
            for (i, (c, n)) in nodes.iter().enumerate() {
                let here = eravon_seal::ground::Chain { nodes: vec![n.url.clone()], chain_id: *c, ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_MAINNET) };
                if i == 0 {
                    eravon_vault::chains::only(s, here);
                } else {
                    eravon_vault::chains::put(s, here, eravon_vault::chains::Measured::default());
                }
            }
        })
        .expect("the chains");
    }
    put_orders(&h, &buyer);
    put_goods(&h, &seller);
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens");
    eravon_vault::kept::let_go();

    let mut d = Desk { h: &h, s: &s, nodes: &nodes, shell: Shell::default(), turn: 0, dear: false };
    let cold = work();
    d.leg(&buyer, Seat::Buyer, OPEN_BY - 100);
    let read = since(cold);
    assert!(read.opened >= ORDERS as u64 && read.unpacked >= 1 && read.recovered >= 1, "the first round reads the orders: {read:?}");
    let ended_asked = |d: &Desk<'_>| (0..ENDED).map(|n| d.logs_asked_of(&instance(n))).sum::<usize>();
    assert_eq!(ended_asked(&d), 0, "victim: a buyer whose first minute goes through a public node's whole chain for orders that ended without a case");
    let landed = work();
    d.page(&buyer, Seat::Buyer);
    assert_eq!(since(landed), NONE, "victim: a buyer whose every landed round has the home page open and check each order again");

    d.leg(&buyer, Seat::Buyer, OPEN_BY - 40);
    assert_eq!(ended_asked(&d), 0, "nor in the second round");
    d.page(&buyer, Seat::Buyer);
    let before = d.shown(&buyer);
    let still = work();
    d.leg(&buyer, Seat::Buyer, OPEN_BY - 20);
    d.page(&buyer, Seat::Buyer);
    assert_eq!(since(still), NONE, "victim: a window left open that unpacks and checks every order each minute with nothing new");
    assert_eq!(d.shown(&buyer), before, "and answers the same");

    let still = work();
    d.leg(&buyer, Seat::Buyer, OPEN_BY + 40);
    d.page(&buyer, Seat::Buyer);
    let after = d.shown(&buyer);
    assert_eq!(since(still), NONE);
    assert_eq!(before[..ENDED], after[..ENDED], "an ended order stays as it ended");
    assert!(before[ENDED..].iter().all(|x| x.1 != Some(true)) && after[ENDED..].iter().all(|x| x.1 == Some(true)), "victim: a buyer who is not told the day to open has passed because nothing on the chain or on disk moved: {before:?} {after:?}");

    let home_chain = || eravon_vault::store::network(h.data_s(), &buyer).expect("a chain");
    assert_eq!(home_chain(), CHAINS[0]);
    let r = h.run(&["buyer-chain-home", "--chain", "31338", "--data", h.data_s(), "--writer", "t", "--now", "1758413000", "--passcode", PIN], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(home_chain(), CHAINS[1], "victim: a person whose window goes on with the settings from before a command changed them");

    d.shell = Shell::default();
    d.leg(&seller, Seat::Seller, OPEN_BY + 100);
    d.page(&seller, Seat::Seller);
    let still = work();
    d.leg(&seller, Seat::Seller, OPEN_BY + 160);
    d.page(&seller, Seat::Seller);
    assert_eq!(since(still), NONE, "the same for a seller");
    assert_eq!(d.told_of_gas(&seller), 0, "a seller whose ETH pays for the next opening is told nothing");
    d.dear = true;
    d.leg(&seller, Seat::Seller, OPEN_BY + 220);
    assert_eq!(d.told_of_gas(&seller), 1, "victim: a seller whose products open by themselves and whose ETH no longer pays for one, who learns of it only when a paid order does not open");

    let boxes = || eravon_vault::round::reads().boxes;
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let st = eravon_vault::store::open_write(h.data_s(), "t", NOW).expect("writable");
    eravon_vault::round::within(&eravon_vault::round::Round::begin(), || {
        let orders = || st.list(&buyer, eravon_store::seam::Box_::Packs).expect("the orders").len();
        let was = boxes();
        assert_eq!(orders(), ORDERS);
        st.put(&seller, Kind::Product, "p-0000", &[f("title", "q")], &[], NOW).expect("another box written");
        assert_eq!((orders(), boxes() - was), (ORDERS, 1), "victim: a buyer on several chains, whose every box is gone through again whenever one chain lands its own reading");
        eravon_vault::reading::put(h.data_s(), &buyer, b"one chain's own reading").expect("the reading written beside the boxes");
        assert_eq!((orders(), boxes() - was), (ORDERS, 1), "victim: a buyer on several chains, whose every box is gone through again whenever one chain lands its own reading");
        st.put(&buyer, Kind::OrderFile, "o-new", &[f("instance", &instance(99))], &[], NOW).expect("this box written");
        assert_eq!(orders(), ORDERS + 1, "victim: a buyer whose new order is missing from the round that wrote it");
    });
}
