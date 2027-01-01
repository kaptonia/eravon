use super::*;
use eravon_cands::judge::{JudgeView, LedgerState};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const NOW: u64 = 1_790_000_000;
const JUDGE: &str = "0x00000000000000000000000000000000000000b1";

#[derive(Clone, PartialEq)]
enum Says {
    OnSale,
    Down,
    DownOnly(String),
    Nothing,
}

fn node(says: Arc<Mutex<Says>>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let at = format!("http://{}", l.local_addr().expect("addr"));
    let revoked = eravon_galeed::hash::hex_encode(&eravon_standard::sol::REVOKED.selector())[2..].to_string();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let (says, revoked) = (says.clone(), revoked.clone());
            std::thread::spawn(move || {
                let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let text = String::from_utf8_lossy(&raw).to_string();
                    if let Some(i) = text.find("\r\n\r\n") {
                        let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                        if raw.len() >= i + 4 + len {
                            break text[i + 4..].to_string();
                        }
                    }
                };
                let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let method = body.split("\"method\":\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
                let said = match method.as_str() {
                    "eth_chainId" => "\"0x1\"".to_string(),
                    "eth_blockNumber" => "\"0x1500000\"".to_string(),
                    "eth_getBlockByNumber" => "{\"number\":\"0x1500000\",\"timestamp\":\"0x68cf4980\"}".to_string(),
                    "eth_getLogs" => "[]".to_string(),
                    "eth_call" if body.contains(&format!("\"0x{revoked}")) => match &*says.lock().unwrap_or_else(|e| e.into_inner()) {
                        Says::OnSale => format!("\"0x{:064x}\"", 0),
                        Says::Down => format!("\"0x{:064x}\"", 1),
                        Says::DownOnly(h) => format!("\"0x{:064x}\"", u8::from(body.contains(h.as_str()))),
                        Says::Nothing => return,
                    },
                    "eth_call" if body.contains("\"0x313ce567") => format!("\"0x{:064x}\"", 6),
                    "eth_getCode" => "\"0x60\"".to_string(),
                    _ => "\"0x\"".to_string(),
                };
                let out = format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{said}}}");
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    at
}

fn coin() -> String {
    eravon_vault::tokens::on_chain(&eravon_vault::tokens::factory(), 1).into_iter().find(|r| r.label == "USDC").expect("shipped").address.to_ascii_lowercase()
}

fn judge() -> JudgeView {
    let n = |n: u64| format!("{n:064x}");
    let spelling = format!("0x{}", [format!("{:0>64}", &coin()[2..]), n(100), n(0), n(0), n(0), n(0), n(5), n(0), n(0), n(0), n(0), n(604_800), n(86_400), n(0), n(0)].concat());
    let bytes = eravon_standard::order::bytes_of("quote", &spelling).expect("hex");
    let row = eravon_cands::quote::Row { token: coin(), spelling, quote: eravon_terms::quote::decode(&bytes).map_err(|f| f.token.name().to_string()), usable: true, paced: true, laned: true, chain: 1 };
    assert!(row.quote.is_ok(), "{:?}", row.quote);
    JudgeView {
        listed: JUDGE.into(),
        address: JUDGE.into(),
        trail: vec![],
        attempts: vec![],
        word: String::new(),
        bound: String::new(),
        block: 1,
        published: None,
        name: None,
        home: None,
        note_md: None,
        beyond: vec![],
        amanah: format!("0x{}", "11".repeat(32)),
        root: String::new(),
        basis: eravon_galeed::Value::Null,
        version: Some(1),
        text: None,
        accepting: true,
        ledger: Ok(LedgerState { in_lineage: true, amanah_found: true, amanah_discarded: false, guild_track: false, broken: false, undecided: None, unadded: vec![], unread: vec![] }),
        quotes: vec![row],
        decimals: vec![],
        records: None,
        needs_resign: false,
        resign_items: vec![],
        undeclared: false,
    }
}

struct Seller {
    data: String,
    me: String,
    signer: crate::sign::Signer,
    route: crate::company::Route,
    _open: eravon_vault::session::Session,
}

impl Seller {
    fn at(&self, now: u64) -> Ctx<'_> {
        Ctx { data: &self.data, writer: "goods-test", now, me: &self.me, registries: &[], signer: &self.signer, route: self.route.clone(), chain: 1, mark: None }
    }

    fn row(&self, id: &str) -> Row {
        list(&self.data, &self.me, "").expect("the list").into_iter().find(|r| r.id == id).expect("the product")
    }

    fn swept(&self, now: u64, by_hand: &[&str]) {
        crate::round::one(|| {
            crate::round::told(1, judge());
            if by_hand.is_empty() { sweep_with(&self.at(now), None).map(|_| ()) } else { sweep_by_hand(&self.at(now), by_hand).map(|_| ()) }
        })
        .expect("a sweep");
    }

    fn told(&self, now: u64, id: &str, judge: JudgeView) -> Result<(), (String, String)> {
        let rows = crate::round::one(|| {
            crate::round::told(1, judge);
            sweep_by_hand(&self.at(now), &[id])
        });
        rows.expect("a sweep").into_iter().find(|r| r.id == id).expect("the product was due").got
    }
}

fn seller(nodes: Vec<String>) -> Seller {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let data = eravon_vault::testing::fresh();
    let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "k", Some("test test test test test test test test test test test junk"), NOW).expect("a vault");
    v.write(&data).expect("on disk");
    let mut session = eravon_vault::session::Session::locked(&data);
    session.unlock("48261537").expect("opened");
    let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("a key").to_ascii_lowercase();
    let s = eravon_vault::store::open_write(&data, "goods-test", NOW).expect("writable");
    s.init(&eravon_store::settings::Global::default()).expect("laid out");
    s.init_identity(&me, NOW).expect("an identity");
    s.put_candidates(&me, &[("judge".into(), JUDGE.into(), "J".into(), NOW)], NOW).expect("the judge is kept");
    drop(s);
    eravon_vault::payout::set_own(&data, &me, true).expect("a payout address");
    let signer = crate::sign::Signer::of(Some(&session), &me);
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport").with_timeout(std::time::Duration::from_secs(5));
    Seller { data, me, signer, route: Ok((t, eravon_chain::endpoints::Table::new(1, nodes).expect("a table"))), _open: session }
}

fn put_up(s: &Seller) -> String {
    let d = Draft { name: "poster".into(), price: "1".into(), token: "USDC".into(), t1: "1".into(), t2: "1".into(), cands: vec![JUDGE.into()], ..Draft::default() };
    let got = crate::round::one(|| {
        crate::round::told(1, judge());
        publish(&s.at(NOW), None, &d)
    })
    .expect("published");
    assert_eq!((got.version, got.pending.as_slice()), (1, &[POST.to_string()][..]), "{got:?}");
    let w = eravon_vault::store::open_write(&s.data, "goods-test", NOW).expect("writable");
    let mut fields = w.get(&s.me, Box_::Products, &got.id).expect("the product").fields;
    fields.retain(|(k, _)| k != field::PENDING);
    w.put(&s.me, Kind::Product, &got.id, &fields, &[], NOW).expect("up");
    let lid = listing_id(&got.id, 1);
    let mut l = w.get(&s.me, Box_::Products, &lid).expect("the listing").fields;
    l.push((field::POSTED_TX.to_string(), format!("0x{}", "a1".repeat(32))));
    l.push((field::POSTED_HASH.to_string(), format!("0x{}", "a2".repeat(32))));
    w.put(&s.me, Kind::Payload, &lid, &l, &[], NOW).expect("the listing went up");
    got.id
}

fn faulted(s: &Seller, id: &str) {
    let e = Fault::Chain { name: "E_CHAIN_UNREAD".into(), detail: "x".into() };
    super::save::fault_kept(&s.at(NOW), id, Sent::Revoke, &e, None).expect("the take-down failed");
}

const NEAR_ITS_END: u64 = NOW + (eravon_literals::constants::LINK_VALIDITY_DAYS as u64 - 1) * 86_400;

#[test]
fn a_product_already_taken_down_is_not_signed_again_and_one_still_on_sale_is() {
    let says = Arc::new(Mutex::new(Says::OnSale));
    let s = seller(vec![node(says.clone())]);
    let set = |x: Says| *says.lock().expect("the node") = x;

    let id = put_up(&s);
    set(Says::Nothing);
    s.swept(NEAR_ITS_END, &[]);
    let r = s.row(&id);
    assert_eq!((r.version, r.revoked), (1, false), "victim: a seller whose product is signed again while no node said whether it was taken down");

    set(Says::Down);
    s.swept(NEAR_ITS_END, &[]);
    let r = s.row(&id);
    assert_eq!((r.version, r.revoked, r.listed), (1, true, false), "victim: a seller who took it down, this machine not having noted it, whose product is signed again and pays to go back on sale: {r:?}");

    let other = put_up(&s);
    set(Says::OnSale);
    s.swept(NEAR_ITS_END, &[]);
    let r = s.row(&other);
    assert_eq!((r.version, r.revoked, r.pending.as_slice()), (2, false, &[POST.to_string()][..]), "one still on sale is signed for its new time: {r:?}");
}

#[test]
fn one_node_alone_that_says_it_is_not_taken_down_is_not_enough_to_sign_it_again() {
    let says = Arc::new(Mutex::new(Says::OnSale));
    let two = seller(vec![node(says.clone()), "http://127.0.0.1:9".into()]);
    let id = put_up(&two);
    two.swept(NEAR_ITS_END, &[]);
    assert_eq!(two.row(&id).version, 1, "victim: a seller whose product goes back on sale on the word of one node that is behind");
    *says.lock().expect("the node") = Says::Down;
    two.swept(NEAR_ITS_END, &[]);
    assert!(two.row(&id).revoked, "one that shows it down is enough");
}

#[test]
fn a_product_whose_take_down_failed_is_signed_again_only_by_hand() {
    let s = seller(vec![node(Arc::new(Mutex::new(Says::OnSale)))]);
    let id = put_up(&s);
    faulted(&s, &id);
    s.swept(NEAR_ITS_END, &[]);
    let r = s.row(&id);
    assert!(r.version == 1 && r.take_down_failed(), "victim: a seller whose take-down failed and whose product is renewed instead: {r:?}");
    s.swept(NEAR_ITS_END, &[id.as_str()]);
    let r = s.row(&id);
    assert_eq!((r.version, r.take_down_failed()), (2, false), "asked for by hand, it is signed: {r:?}");
}

fn waiting_to_go_up(s: &Seller, unsigned: bool) -> (String, String) {
    let id = put_up(s);
    s.swept(NEAR_ITS_END, &[]);
    assert_eq!((s.row(&id).version, s.row(&id).pending.as_slice()), (2, &[POST.to_string()][..]), "the new version is signed and not up");
    if unsigned {
        super::save::keep_pending(&s.at(NOW), &id, &[PRESIGN.to_string()], "E_CHAIN_UNREAD").expect("its signing failed");
    }
    let first = relist::versions(&s.data, &s.me, &id).expect("the versions").into_iter().find(|v| v.version == 1).expect("the one that is up");
    (id, first.terms_hash.trim_start_matches("0x").to_string())
}

#[test]
fn a_new_version_not_up_yet_neither_signs_nor_goes_up_once_the_one_that_is_up_was_taken_down() {
    for unsigned in [false, true] {
        let says = Arc::new(Mutex::new(Says::OnSale));
        let s = seller(vec![node(says.clone())]);
        let (id, up) = waiting_to_go_up(&s, unsigned);
        assert_eq!(noted_down(&s.at(NEAR_ITS_END), &id), Ok(false), "still on sale: it may go up");
        *says.lock().expect("the node") = Says::Nothing;
        assert!(noted_down(&s.at(NEAR_ITS_END), &id).is_err(), "nobody said: it does not go up this time");
        s.swept(NEAR_ITS_END, &[]);
        assert_eq!((s.row(&id).version, s.row(&id).revoked), (2, false));
        if unsigned {
            assert!(s.row(&id).pending.iter().any(|p| p == PRESIGN), "nor is it signed");
        }
        *says.lock().expect("the node") = Says::DownOnly(up);
        if unsigned {
            s.swept(NEAR_ITS_END, &[]);
        } else {
            assert_eq!(noted_down(&s.at(NEAR_ITS_END), &id), Ok(true), "victim: a seller who took it down elsewhere while its new version waited for gas, and pays to have it back on sale");
        }
        let r = s.row(&id);
        assert!(r.revoked && !r.listed, "{r:?}");
        let gone = relist::versions(&s.data, &s.me, &id).expect("the versions").iter().map(|v| v.revoked).collect::<Vec<_>>();
        assert_eq!(gone, [true, true], "the one that was up is noted down, so that publishing again later is not stopped by it");
    }
}

#[test]
fn one_node_alone_does_not_send_a_waiting_version_up_and_a_product_never_up_is_asked_nothing() {
    let says = Arc::new(Mutex::new(Says::OnSale));
    let one = node(says.clone());
    let s = seller(vec![one.clone()]);
    let (id, _) = waiting_to_go_up(&s, false);
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport").with_timeout(std::time::Duration::from_secs(5));
    let half = Ctx { route: Ok((t, eravon_chain::endpoints::Table::new(1, vec![one, "http://127.0.0.1:9".into()]).expect("a table"))), ..s.at(NOW) };
    let said = noted_down(&half, &id);
    assert!(said.is_err() && format!("{said:?}").contains("E_CHAIN_UNREAD"), "victim: a seller whose product goes back on sale on the word of one node that is behind: {said:?}");
    let d = Draft { name: "new".into(), price: "1".into(), token: "USDC".into(), t1: "1".into(), t2: "1".into(), cands: vec![JUDGE.into()], ..Draft::default() };
    let new = crate::round::one(|| {
        crate::round::told(1, judge());
        publish(&s.at(NOW), None, &d)
    })
    .expect("published");
    *says.lock().expect("the node") = Says::Nothing;
    assert_eq!(noted_down(&s.at(NOW), &new.id), Ok(false), "one that never went up has nothing to be taken down");
}

#[test]
fn a_product_not_signed_again_comes_back_with_what_stopped_it() {
    let says = Arc::new(Mutex::new(Says::OnSale));
    let two = seller(vec![node(says.clone()), "http://127.0.0.1:9".into()]);
    let id = put_up(&two);
    let (name, why) = two.told(NEAR_ITS_END, &id, judge()).expect_err("one node alone is not enough");
    assert!(name == "E_GOODS_CHAIN" && why.contains("E_CHAIN_UNREAD"), "victim: a seller who changed the payout address and is not told that the chain could not be read: {name} {why}");
    assert_eq!(two.row(&id).version, 1);

    let s = seller(vec![node(says)]);
    let id = put_up(&s);
    let shut = JudgeView { accepting: false, ..judge() };
    let (name, why) = s.told(NEAR_ITS_END, &id, shut).expect_err("no judge to sign for");
    assert!(name == judge::E_GOODS_NO_CANDIDATE && why.contains(JUDGE), "victim: a seller told no judge can be used, and not which one or why: {name} {why}");
    let undeclared = || JudgeView { quotes: vec![], undeclared: true, ..judge() };
    let fault = |id: &str| record(&s.data, &s.me, id).ok().and_then(|r| relist::fault_of(&r));
    let (name, why) = s.told(NEAR_ITS_END, &id, undeclared()).expect_err("its judge has no quote on this contract yet");
    let each = crate::resolve::Excluded::all_in(&format!("poster: not signed again; {why}"));
    assert!(name == judge::E_GOODS_NO_CANDIDATE && each.iter().map(|x| (x.address.as_str(), x.name.as_str())).collect::<Vec<_>>() == [(JUDGE, crate::resolve::E_GOODS_QUOTE_FORMER)], "victim: a seller told the judge does not take this token, when it only has not declared a quote on the new contract: {why}");
    relist::keep_fault(&s.at(NEAR_ITS_END), &id, Some(&(name.clone(), why))).expect("the update says why");
    let _ = s.told(NEAR_ITS_END, &id, undeclared());
    assert_eq!(fault(&id).map(|f| f.0), Some(name), "victim: a seller whose product was not updated, and whose mark for it is gone at the next round");
    assert_eq!((s.told(NEAR_ITS_END, &id, judge()), s.row(&id).version), (Ok(()), 2), "once it can be, it is signed");
    assert_eq!(fault(&id), None, "and says nothing more");

    let same = put_up(&s);
    super::save::keep_pending(&s.at(NOW), &same, &["payout".to_string()], "").expect("the payout address moved and moved back");
    assert_eq!((s.told(NOW + 10, &same, judge()), s.row(&same).version), (Ok(()), 1), "its terms are the ones on sale: nothing to sign");
}

struct Post<'a> {
    refuse: Option<String>,
    gone: std::cell::RefCell<Vec<String>>,
    says: &'a Mutex<Says>,
}

impl Sender for Post<'_> {
    fn send(&mut self, call: &eravon_standard::call::Call) -> Result<String, (String, String)> {
        let hash = eravon_galeed::hash::hex_encode(&call.data[36..68])[2..].to_string();
        if self.refuse.as_ref() == Some(&hash) {
            return Err(("E_V_PRECHECK".into(), "refused".into()));
        }
        self.gone.borrow_mut().push(hash.clone());
        *self.says.lock().expect("the node") = Says::DownOnly(hash);
        Ok(format!("0x{}", "c3".repeat(32)))
    }
}

#[test]
fn an_older_version_the_contract_refuses_does_not_keep_the_current_one_on_sale_and_the_product_waits_for_it() {
    let says = Arc::new(Mutex::new(Says::OnSale));
    let s = seller(vec![node(says.clone())]);
    let (id, first) = waiting_to_go_up(&s, false);
    let second = relist::versions(&s.data, &s.me, &id).expect("the versions").into_iter().find(|v| v.version == 2).expect("signed").terms_hash.trim_start_matches("0x").to_string();
    let go = |refuse: Option<&str>| {
        let mut p = Post { refuse: refuse.map(str::to_string), gone: Default::default(), says: &says };
        let got = revoke(&s.at(NOW), &id, &mut p);
        (got, p.gone.into_inner())
    };
    let (got, gone) = go(Some(&first));
    assert!(got.is_err() && gone == [second.clone()], "victim: a seller whose current link stays on sale because of an old one that cannot go: {got:?} {gone:?}");
    let r = s.row(&id);
    assert!(!r.revoked && r.take_down_failed() && piece_state(&r, true, true) == PieceState::Unrevoked, "{r:?}");
    assert_eq!(revoke_calls(&s.data, &s.me, &id, NOW).expect("listed").len(), 1, "what is left is one");
    assert!(matches!(post(&s.at(NOW), &id, &mut Post { refuse: None, gone: Default::default(), says: &says }), Err(Fault::Revoked(_))), "victim: a seller who pays to put up a version nobody can pay any more");
    let (got, gone) = go(None);
    assert!(got.is_ok() && gone == [first], "{got:?} {gone:?}");
    let r = s.row(&id);
    assert!(r.revoked && !r.listed && r.fault.is_none(), "{r:?}");
}

#[test]
fn a_product_noted_down_while_an_older_version_can_still_be_paid_reads_as_not_down_until_that_one_ends() {
    let says = Arc::new(Mutex::new(Says::OnSale));
    let s = seller(vec![node(says)]);
    let (id, _) = waiting_to_go_up(&s, false);
    revoked_recorded(&s.data, &s.me, "goods-test", NOW, &id, "0xab").expect("noted");
    let ends = relist::versions(&s.data, &s.me, &id).expect("the versions")[0].outside.expect("it went up");
    let r = s.row(&id);
    assert_eq!((r.revoked, r.older_until), (true, ends), "the record as it is");
    let (still, over) = (r.clone().as_of(ends), r.as_of(ends + 1));
    assert_eq!((piece_state(&still, true, true), piece_state(&over, true, true)), (PieceState::Unrevoked, PieceState::Unlisted), "victim: a buyer paying the old price of a product its seller believes is gone");
    let v = |now: u64| view(&s.data, &s.me, &id, now).expect("reads").revoked;
    assert_eq!((v(ends), v(ends + 1)), (None, Some("0xab".to_string())));
}

#[test]
fn a_version_the_former_key_signed_is_not_taken_down_again_and_its_own_older_one_is() {
    let says = Arc::new(Mutex::new(Says::OnSale));
    let s = seller(vec![node(says.clone())]);
    let (id, first) = waiting_to_go_up(&s, false);
    let sends = || revoke_calls(&s.data, &s.me, &id, NOW).expect("listed").len();
    assert_eq!(sends(), 2, "the one on sale and the older one this key signed");
    let former = format!("0x{}", "f0".repeat(20));
    let tid = format!("terms-{id}-v1");
    let w = eravon_vault::store::open_write(&s.data, "goods-test", NOW).expect("writable");
    let rec = w.get(&s.me, Box_::Products, &tid).expect("the older terms");
    let terms = String::from_utf8(w.part(&s.me, Box_::Products, &tid, PART_TERMS).expect("its bytes")).expect("text").replace(&s.me, &former);
    w.put(&s.me, Kind::TermsDocument, &tid, &rec.fields, &[(PART_TERMS.to_string(), terms.into_bytes())], NOW).expect("signed by the key before");
    drop(w);
    assert!(payable(&s.data, &s.me, &id, NOW).expect("read").iter().any(|v| v.version == 1), "its time is not over");
    assert_eq!(sends(), 1, "victim: a seller who changed the key and pays gas for a link that ended with the old one");
    let mut p = Post { refuse: None, gone: Default::default(), says: &says };
    revoke(&s.at(NOW), &id, &mut p).expect("taken down");
    let gone = p.gone.into_inner();
    assert!(gone.len() == 1 && gone != [first], "one goes out, for the version on sale: {gone:?}");
    assert!(s.row(&id).revoked);
}

#[test]
fn a_chain_is_held_by_a_product_noted_down_whose_older_version_can_still_be_paid() {
    let s = seller(vec![node(Arc::new(Mutex::new(Says::OnSale)))]);
    let (id, _) = waiting_to_go_up(&s, false);
    let ends = relist::versions(&s.data, &s.me, &id).expect("the versions")[0].outside.expect("it went up");
    revoked_recorded(&s.data, &s.me, "goods-test", NOW, &id, "0xab").expect("noted");
    let selling = |now: u64| selling_on(&s.data, &s.me, 1, now).expect("read");
    assert_eq!((selling(ends), selling(ends + 1)), (1, 0), "victim: a seller who removes a chain on which an old link still takes orders");
}

fn signed_by(s: &Seller, id: &str, version: u64, key: &str) {
    let tid = format!("terms-{id}-v{version}");
    let w = eravon_vault::store::open_write(&s.data, "goods-test", NOW).expect("writable");
    let rec = w.get(&s.me, Box_::Products, &tid).expect("the terms");
    let terms = String::from_utf8(w.part(&s.me, Box_::Products, &tid, PART_TERMS).expect("its bytes")).expect("text").replace(&s.me, key);
    w.put(&s.me, Kind::TermsDocument, &tid, &rec.fields, &[(PART_TERMS.to_string(), terms.into_bytes())], NOW).expect("signed by that key");
}

fn hash_of(s: &Seller, id: &str, version: u64) -> String {
    relist::versions(&s.data, &s.me, id).expect("the versions").into_iter().find(|v| v.version == version).expect("signed").terms_hash
}

#[test]
fn a_product_whose_last_version_of_this_key_goes_down_is_down_though_the_key_before_it_signed_one_still_in_its_time() {
    let s = seller(vec![node(Arc::new(Mutex::new(Says::OnSale)))]);
    let (id, _) = waiting_to_go_up(&s, false);
    let before = format!("0x{}", "f0".repeat(20));
    signed_by(&s, &id, 1, &before);
    eravon_vault::store::change_identity(&s.data, &s.me, |i| i.former.push(before.clone())).expect("the key before this one is on record");
    super::save::version_taken_down(&s.data, &s.me, "goods-test", NOW, &id, &hash_of(&s, &id, 2), "0xab").expect("noted");
    assert!(s.row(&id).revoked, "victim: a seller who changed keys twice and reads a product that nobody can pay as still on sale");
}

#[test]
fn a_product_stays_on_sale_while_the_key_that_follows_has_put_a_version_up() {
    let s = seller(vec![node(Arc::new(Mutex::new(Says::OnSale)))]);
    let (id, _) = waiting_to_go_up(&s, false);
    signed_by(&s, &id, 1, &format!("0x{}", "f1".repeat(20)));
    super::save::version_taken_down(&s.data, &s.me, "goods-test", NOW, &id, &hash_of(&s, &id, 2), "0xab").expect("noted");
    assert!(!s.row(&id).revoked, "victim: a seller whose change of key broke off and ran again, with a product on sale said to be down");
}
