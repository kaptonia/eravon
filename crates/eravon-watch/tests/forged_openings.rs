use eravon_galeed as k1;
use eravon_literals::constants as k7;
use eravon_literals::json::In;
use eravon_standard::{order as a1o, sol};
use eravon_store::vault::Seat;
use eravon_terms as k2;
use eravon_watch::order::{self, Order, State};
use k1::Value;
use std::io::{Read, Write};

const NOW: u64 = 1_790_000_000;
const HEAD: u64 = 26_900_000;
const PIN: &str = "48261537";
const PHRASE: &str = "test test test test test test test test test test test junk";
const SELLER: &str = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";

#[derive(Clone, Default)]
struct Told {
    openings: Vec<String>,
    posts: Vec<String>,
    codes: Vec<(String, String)>,
    inits: Vec<(String, String, String)>,
}

fn hex(b: &[u8]) -> String {
    a1o::hex_of(b)
}

fn stray(n: u8) -> String {
    hex(&[n; 20])
}

fn topic(a: &str) -> String {
    format!("0x{:0>64}", a.trim_start_matches("0x"))
}

fn log(emitter: &str, topics: &[String], data: &str, block: u64) -> String {
    let topics: Vec<String> = topics.iter().map(|t| format!("\"{t}\"")).collect();
    format!(
        r#"{{"address":"{emitter}","blockHash":"0x{block:064x}","blockNumber":"0x{block:x}","data":"0x{data}","logIndex":"0x0","removed":false,"topics":[{}],"transactionHash":"{}","transactionIndex":"0x0"}}"#,
        topics.join(","),
        tx_in(block)
    )
}

fn tx_in(block: u64) -> String {
    format!("0x{block:064x}")
}

fn opened(emitter: &str, case: &str, buyer: Option<&str>, block: u64) -> String {
    let mut topics = vec![hex(&sol::OPENED.topic0()), case.to_string(), topic(SELLER)];
    topics.extend(buyer.map(topic));
    log(emitter, &topics, "", block)
}

fn posted(emitter: &str, key: &str, doc: &[u8], block: u64) -> String {
    let mut body = hex(doc)[2..].to_string();
    while body.len() % 64 != 0 {
        body.push('0');
    }
    let topics = [hex(&sol::POSTED.topic0()), topic(SELLER), key.to_string(), hex(&k1::hash::sha256(doc))];
    log(emitter, &topics, &format!("{:064x}{:064x}{body}", 0x20, doc.len()), block)
}

fn one(q: &In, told: &Told) -> String {
    let id = q.get("id").map(|i| String::from_utf8_lossy(&eravon_literals::json::write_in(i)).into_owned()).unwrap_or_else(|| "1".into());
    let params = q.get("params").and_then(In::as_arr).unwrap_or_default();
    let first = params.first().and_then(In::as_str).unwrap_or_default().to_ascii_lowercase();
    let result = match q.get("method").and_then(In::as_str).unwrap_or_default() {
        "eth_chainId" => "\"0x1\"".to_string(),
        "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
        "eth_getBlockByNumber" => format!(r#"{{"hash":"0x{HEAD:064x}","number":"0x{HEAD:x}","parentHash":"0x{:064x}","timestamp":"0x{NOW:x}"}}"#, HEAD - 1),
        "eth_getCode" => format!("\"{}\"", told.codes.iter().find(|(a, _)| *a == first).map_or("0x", |(_, c)| c)),
        "eth_call" => format!("\"0x{}\"", "0".repeat(64 * 16)),
        "eth_getLogs" => {
            let asked: Vec<&str> = params.first().and_then(|f| f.get("topics")).and_then(In::as_arr).and_then(|t| t.first()).map(|t| t.as_str().map(|s| vec![s]).unwrap_or_else(|| t.as_arr().unwrap_or_default().iter().filter_map(In::as_str).collect())).unwrap_or_default();
            let rows = [(hex(&sol::OPENED.topic0()), &told.openings), (hex(&sol::POSTED.topic0()), &told.posts)];
            format!("[{}]", rows.iter().filter(|(t, _)| asked.contains(&t.as_str())).flat_map(|(_, r)| r.iter().cloned()).collect::<Vec<_>>().join(","))
        }
        "eth_getTransactionByHash" => told.inits.iter().find(|(h, ..)| *h == first).map_or("null".into(), |(h, to, input)| format!(r#"{{"blockNumber":"0x5","from":"{SELLER}","hash":"{h}","input":"{input}","to":"{to}","value":"0x0"}}"#)),
        _ => "null".to_string(),
    };
    format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#)
}

fn body_of(s: &mut std::net::TcpStream) -> Option<String> {
    let (mut raw, mut buf) = (Vec::new(), [0u8; 4096]);
    loop {
        let n = s.read(&mut buf).ok().filter(|n| *n > 0)?;
        raw.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&raw).to_string();
        let Some(i) = text.find("\r\n\r\n") else { continue };
        let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
        if raw.len() >= i + 4 + len {
            return Some(text[i + 4..].to_string());
        }
    }
}

fn node(told: Told) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let told = told.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let q = eravon_literals::json::read(body.as_bytes()).expect("a JSON question");
                let out = match q.as_arr() {
                    Some(qs) => format!("[{}]", qs.iter().map(|q| one(q, &told)).collect::<Vec<_>>().join(",")),
                    None => one(&q, &told),
                };
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    url
}

fn obj(members: &[(&str, Value)]) -> Value {
    let mut m: Vec<(String, Value)> = members.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect();
    m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    Value::Obj(m)
}

fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}

fn listing(nonce: u64) -> (Vec<u8>, String) {
    let logic = k7::STANDARD_TABLE.logic.to_ascii_lowercase();
    let word = |c: &str| text(&format!("0x{}", c.repeat(64)));
    let rung = |buyer: u64, seller: u64| obj(&[("buyerBps", Value::Int(buyer)), ("sellerBps", Value::Int(seller)), ("feeBearer", Value::Int(0))]);
    let judge = [("judge", text(&stray(0x04))), ("amanahHash", word("5")), ("quoteHash", word("6"))];
    let numbers = [
        ("sellerKey", text(SELLER)),
        ("sellerPayout", text(SELLER)),
        ("sellerFund", text(SELLER)),
        ("amount", text("1000")),
        ("deliveryWindow", Value::Int(60)),
        ("confirmWindow", Value::Int(60)),
        ("openWindow", Value::Int(60)),
        ("buyerMayOpen", Value::Bool(false)),
        ("ladder", Value::Arr(vec![rung(0, 10000), rung(10000, 0)])),
        ("nonce", Value::Int(nonce)),
        ("expiry", Value::Int(NOW + 600)),
    ];
    let mut block = vec![
        ("v", text("eravon.terms/1")),
        ("chainId", Value::Int(1)),
        ("logic", text(&logic)),
        ("token", text(&stray(0x03))),
        ("goods_md", text("goods")),
        ("delivery_md", text("delivery")),
        ("judges", Value::Arr(vec![obj(&judge)])),
        ("guilds", Value::Arr(Vec::new())),
    ];
    block.extend(numbers.iter().cloned());
    let block = String::from_utf8(k1::canon::canonical(&obj(&block)).expect("canonical block")).expect("utf-8");
    let terms = format!("```eravon.terms/1\n{block}\n```");
    let mut signed = judge.to_vec();
    signed.push(("sig", text("")));
    let hash = k1::hash::hex_encode(&k1::hash::sha256(terms.as_bytes()));
    let doc = k1::canon::canonical(&obj(&[
        ("v", text("eravon.listing/1")),
        ("chainId", Value::Int(1)),
        ("token", text(&stray(0x03))),
        ("logic", text(&logic)),
        ("proxyCodeHash", text(&k1::hash::hex_encode(&k2::derive::proxy_code_hash(&logic)))),
        ("terms", obj(&[("hash", text(&hash)), ("inline_md", text(&terms))])),
        ("order", obj(&numbers)),
        ("judges", Value::Arr(vec![obj(&signed)])),
        ("guilds", Value::Arr(Vec::new())),
    ]))
    .expect("canonical listing");
    (doc, terms)
}

struct Sold {
    case: String,
    instance: String,
    input: String,
    doc: Vec<u8>,
    terms_hash: String,
}

fn sold(nonce: u64) -> Sold {
    let (doc, terms) = listing(nonce);
    let buyer = stray(0x33);
    let o = eravon_watch::paste::order_of(terms.as_bytes(), 0, &buyer, &buyer, NOW + 60, a1o::NO_PREV).expect("an order");
    let d = o.derive(1, k7::STANDARD_TABLE.logic).expect("derived");
    let c = eravon_standard::call::init(&o, &d.instance, &[0xab; 96], &[0xcd; 65], &[], &[], &[]).expect("an opening");
    Sold { case: hex(&d.salt), instance: d.instance.to_ascii_lowercase(), input: hex(&c.data), doc, terms_hash: hex(&k1::hash::sha256(terms.as_bytes())) }
}

fn kept(id: &str, case: &str, instance: &str, block: u64) -> Order {
    let none = String::new;
    let mut o = Order { id: id.into(), case_id: case.into(), instance: instance.into(), buyer_key: stray(0x33), buyer_payout: none(), verdict: "RECEIPT_BOUND".into(), token: stray(0x03), need: "1000".into(), open_by: NOW + 60, candidate: 0, expiry: NOW + 600, state: State::Deployed, balance: none(), gap: none(), note: "the seller's own words".into(), notice: none(), notice_at: 0, deploy_tx: tx_in(block), expire_tx: none(), source: "paste".into(), opened: block, extra: Vec::new() };
    o.set_chain(1);
    o.set_extra(eravon_watch::units::FIELD, "6");
    o
}

fn files(at: &std::path::Path, into: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, into);
        } else if let Ok(b) = std::fs::read(&p) {
            into.push((p, b));
        }
    }
}

#[test]
fn a_start_up_scan_enrolls_no_forged_opening_and_leaves_the_sale_of_the_same_number_as_it_was() {
    let dir = std::env::temp_dir().join(format!("watch-forged-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the machine directory");
    let data = dir.display().to_string();
    eravon_store::writer::machine_at(Some(std::path::PathBuf::from(format!("{data}-machine"))));
    eravon_vault::kdf::set_light(None);
    eravon_vault::records::bind(&data).expect("the run binds its machine directory");
    eravon_vault::onboard::land(&data, eravon_vault::onboard::Mode::First, Seat::Seller, "主钥", false, eravon_vault::onboard::Source::Words(PHRASE), PIN, None, None, NOW).expect("a first run");
    let mut session = eravon_vault::session::Session::locked(&data);
    session.unlock(PIN).expect("unlocks");
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let me = SELLER.to_string();

    let (now, was) = (hex(&k2::derive::runtime(k7::STANDARD_TABLE.logic)), hex(&k2::derive::runtime(k7::FIRST_MAINNET.logic)));
    let (mine, off_board, on_board) = (sold(1), sold(2), sold(3));
    let buyer = stray(0x33);
    let at = HEAD - 1_000;
    let own = |n: u8| hex(&[n; 32]);
    let told = Told {
        openings: vec![
            opened(&stray(0x41), &own(0x41), Some(&buyer), at),
            opened(&stray(0x42), &mine.case, Some(&buyer), at + 1),
            opened(&stray(0x43), &own(0x43), None, at + 2),
            opened(&stray(0x44), &own(0x44), Some(&buyer), at + 3),
            opened(&stray(0x45), &mine.case, Some(&buyer), at + 4),
            opened(&mine.instance, &mine.case, Some(&buyer), at + 10),
            opened(&off_board.instance, &off_board.case, Some(&buyer), at + 11),
            opened(&on_board.instance, &on_board.case, Some(&buyer), at + 12),
        ],
        posts: vec![posted(&stray(0x46), &off_board.terms_hash, &off_board.doc, at - 2), posted(&k7::BOARD.to_ascii_lowercase(), &on_board.terms_hash, &on_board.doc, at - 1)],
        codes: vec![
            (stray(0x41), now.clone()),
            (stray(0x42), now.clone()),
            (stray(0x43), now.clone()),
            (stray(0x44), was.clone()),
            (stray(0x45), was),
            (stray(0x46), "0x6001".into()),
            (mine.instance.clone(), now.clone()),
            (off_board.instance.clone(), now.clone()),
            (on_board.instance.clone(), now),
        ],
        inits: [0, 1, 2, 3, 4, 10, 11, 12].iter().map(|n| (tx_in(at + n), if *n == 11 { off_board.instance.clone() } else if *n == 12 { on_board.instance.clone() } else { mine.instance.clone() }, match n { 11 => off_board.input.clone(), 12 => on_board.input.clone(), _ => mine.input.clone() })).collect(),
    };
    let id = mine.case[2..18].to_string();
    let machine = std::path::PathBuf::from(format!("{data}-machine"));
    let all_files = || {
        let mut all = Vec::new();
        files(&dir, &mut all);
        files(&machine, &mut all);
        all.sort();
        all
    };
    let laid = all_files();
    order::save(&data, "t", NOW, &me, &kept(&id, &mine.case, &mine.instance, at + 10), &[(order::part_listing(), mine.doc.clone()), (order::part_receipt(), b"the receipt pasted here".to_vec())]).expect("kept");
    let before: Vec<_> = all_files().into_iter().filter(|(p, _)| !laid.iter().any(|(q, _)| p == q)).collect();
    assert!(before.len() > 2, "the sale and its two papers are files of their own on disk: {:?}", before.iter().map(|(p, _)| p).collect::<Vec<_>>());
    let on_disk = || all_files().into_iter().filter(|(p, _)| before.iter().any(|(q, _)| p == q)).collect::<Vec<_>>();

    let table = eravon_chain::endpoints::Table::new(1, vec![node(told)]).expect("a table");
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let regs: Vec<String> = Vec::new();
    let w = eravon_watch::Wire { t: &t, table: &table, chain_id: 1, logic: k7::STANDARD_TABLE.logic, registries: &regs };
    let swept = {
        let _a = eravon_chain::action::open(None);
        eravon_watch::scan::startup(&data, "t", NOW + 1, &me, &w, 0, &[], eravon_watch::send::Opens::Read, None).map(|s| (s.enrolled, s.marked, s.foreign)).expect("victim: a seller whose program stops at a forged opening each time it starts")
    };
    let mut want = vec![off_board.case[2..18].to_string(), on_board.case[2..18].to_string()];
    want.sort();
    let mut got = swept.0.clone();
    got.sort();
    assert_eq!((got, swept.1, swept.2), (want, Vec::new(), 5), "the two sales not known here are taken in, the five forged forms are counted and none is taken in");
    let mut held: Vec<String> = order::all(&data, &me).expect("the records").into_iter().map(|o| o.instance).collect();
    held.sort();
    let mut real = vec![mine.instance.clone(), off_board.instance.clone(), on_board.instance.clone()];
    real.sort();
    assert_eq!(held, real, "victim: a seller whose list shows a sale no one paid");
    assert_eq!(on_disk(), before, "victim: a seller whose real sale is written over by an account that copied its number");

    let listing_of = |s: &Sold| order::part(&data, &me, &s.case[2..18], &order::part_listing());
    assert_eq!(listing_of(&on_board).expect("found on the board"), on_board.doc);
    assert!(listing_of(&off_board).is_err(), "victim: a seller whose sale is filled in from an account that is not the board");
    let note = order::load(&data, &me, &off_board.case[2..18]).expect("kept").note;
    assert!(note.contains(&off_board.terms_hash) && !note.contains(eravon_watch::scan::BOARD_UNREAD), "told as not posted, not as a board that did not answer: {note}");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(format!("{data}-machine")).ok();
}
