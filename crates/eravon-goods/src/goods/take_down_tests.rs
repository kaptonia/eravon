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
    assert_eq!((s.told(NEAR_ITS_END, &id, judge()), s.row(&id).version), (Ok(()), 2), "once it can be, it is signed");

    let same = put_up(&s);
    super::save::keep_pending(&s.at(NOW), &same, &["payout".to_string()], "").expect("the payout address moved and moved back");
    assert_eq!((s.told(NOW + 10, &same, judge()), s.row(&same).version), (Ok(()), 1), "its terms are the ones on sale: nothing to sign");
}
