use eravon_chain::endpoints::Table;
use eravon_chain::transport::{Answer, Transport};
use eravon_galeed::Value;
use galeed::cryptox::{self, Privkey};
use galeed::hexform;
use galeed::json;
use std::sync::Mutex;

const CHAIN: u64 = 31_337;
const REGISTRY: &str = "0x00000000000000000000000000000000000000aa";

fn hx(b: &[u8]) -> String {
    format!("0x{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

fn qty(n: &[u8]) -> String {
    let t: Vec<u8> = n.iter().copied().skip_while(|b| *b == 0).collect();
    if t.is_empty() { "0x0".into() } else { format!("0x{}", hx(&t)[2..].trim_start_matches('0')) }
}

fn rlp_bytes(b: &[u8]) -> Vec<u8> {
    match b.len() {
        1 if b[0] < 0x80 => b.to_vec(),
        n if n < 56 => [vec![0x80 + n as u8], b.to_vec()].concat(),
        n => {
            let l: Vec<u8> = (n as u64).to_be_bytes().into_iter().skip_while(|x| *x == 0).collect();
            [vec![0xb7 + l.len() as u8], l, b.to_vec()].concat()
        }
    }
}

fn rlp_list(items: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = items.concat();
    match body.len() {
        n if n < 56 => [vec![0xc0 + n as u8], body].concat(),
        n => {
            let l: Vec<u8> = (n as u64).to_be_bytes().into_iter().skip_while(|x| *x == 0).collect();
            [vec![0xf7 + l.len() as u8], l, body].concat()
        }
    }
}

fn int(n: u64) -> Vec<u8> {
    n.to_be_bytes().into_iter().skip_while(|b| *b == 0).collect()
}

fn trim(b: &[u8]) -> Vec<u8> {
    b.iter().copied().skip_while(|x| *x == 0).collect()
}

fn signed_tx(k: &Privkey, nonce: u64, input: &[u8]) -> (String, Value) {
    let to = hexform::decode_form(REGISTRY);
    let gas_price = int(1_000_000_000);
    let gas = int(200_000);
    let base = [rlp_bytes(&int(nonce)), rlp_bytes(&gas_price), rlp_bytes(&gas), rlp_bytes(&to), rlp_bytes(&[]), rlp_bytes(input)];
    let unsigned = rlp_list(&[base.to_vec(), vec![rlp_bytes(&int(CHAIN)), rlp_bytes(&[]), rlp_bytes(&[])]].concat());
    let (r, s, v27) = cryptox::sign_digest(k.bytes(), &cryptox::keccak256(&unsigned)).expect("signed");
    let v = u64::from(v27 - 27) + CHAIN * 2 + 35;
    let signed = rlp_list(&[base.to_vec(), vec![rlp_bytes(&int(v)), rlp_bytes(&trim(&r)), rlp_bytes(&trim(&s))]].concat());
    let hash = hx(&cryptox::keccak256(&signed));
    let j = format!(
        r#"{{"hash":"{hash}","type":"0x0","nonce":"{}","gasPrice":"{}","gas":"{}","to":"{REGISTRY}","value":"0x0","input":"{}","v":"{}","r":"{}","s":"{}"}}"#,
        qty(&int(nonce)),
        qty(&gas_price),
        qty(&gas),
        hx(input),
        qty(&int(v)),
        qty(&r),
        qty(&s)
    );
    (hash, json::read_open(j.as_bytes()).expect("a transaction"))
}

fn entry(k: &Privkey, seq: u64, prev: Option<&str>, entry_type: &str, body: &str) -> Vec<u8> {
    let addr = hexform::encode(&k.address());
    let mut six = vec![
        ("body".to_string(), json::read(body.as_bytes()).expect("a body")),
        ("entryType".to_string(), json::Value::Str(entry_type.into())),
        ("judge".to_string(), json::Value::Str(addr)),
        ("prev".to_string(), prev.map_or(json::Value::Null, |p| json::Value::Str(p.into()))),
        ("seq".to_string(), json::Value::Int(seq)),
        ("spec".to_string(), json::Value::Str(galeed::LAW.into())),
    ];
    let signed = galeed::sign::sign_as(k, &json::canonical(&json::Value::Obj(six.clone())).expect("canonical"), galeed::literals::SEAT_JUDGE, galeed::LAW).expect("signed");
    six.push(("sig".to_string(), json::Value::Str(hexform::encode(&signed.sig))));
    json::canonical(&json::Value::Obj(six)).expect("canonical")
}

fn carried(b: &[u8]) -> Vec<u8> {
    let mut d = vec![0u8; 32];
    d[31] = 32;
    let mut len = [0u8; 32];
    len[24..].copy_from_slice(&(b.len() as u64).to_be_bytes());
    d.extend_from_slice(&len);
    d.extend_from_slice(b);
    while d.len() % 32 != 0 {
        d.push(0);
    }
    d
}

struct Book {
    logs: Vec<String>,
    txs: Vec<(String, Value)>,
}

fn long_book(k: &Privkey, n: u64, amanah_at: u64) -> (Book, String) {
    let sender = format!("0x{}{}", "0".repeat(24), &hexform::encode(&k.address())[2..]);
    let mut entries: Vec<Vec<u8>> = vec![entry(k, 0, None, "genesis", r#"{"statement_md":"g"}"#)];
    for s in 1..=n {
        let prev = hexform::encode(&cryptox::sha256(entries.last().expect("one")));
        entries.push(if s == amanah_at { entry(k, s, Some(&prev), "amanah", r#"{"text_md":"本判约法","version":1}"#) } else { entry(k, s, Some(&prev), "annotation", &format!(r#"{{"note_md":"{s}"}}"#)) });
    }
    let mut logs = Vec::new();
    let mut txs = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let h = cryptox::sha256(e);
        let mut input = vec![0x12, 0x34, 0x56, 0x78];
        input.extend_from_slice(&h);
        let (hash, tx) = signed_tx(k, i as u64, &input);
        let block = 100 + i as u64;
        logs.push(format!(
            r#"{{"address":"{REGISTRY}","blockHash":"0x{:064x}","blockNumber":"0x{block:x}","data":"{}","logIndex":"0x0","topics":["{}","{sender}","{}"],"transactionHash":"{hash}"}}"#,
            block,
            hx(&carried(e)),
            eravon_scan::scan::anchored_topic0(),
            hx(&h)
        ));
        txs.push((hash, tx));
    }
    (Book { logs, txs }, hexform::encode(&cryptox::sha256(&entries[amanah_at as usize])))
}

#[derive(Clone)]
struct Node(std::sync::Arc<Vec<String>>);

impl Transport for Node {
    fn post(&self, _url: &eravon_chain::seam::Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let b = String::from_utf8_lossy(body).to_string();
        let id = b.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("0").to_string();
        let result = if b.contains("eth_chainId") {
            format!("\"0x{CHAIN:x}\"")
        } else if b.contains("eth_blockNumber") {
            "\"0x3e8\"".to_string()
        } else if b.contains("eth_getLogs") {
            format!("[{}]", self.0.join(","))
        } else {
            "null".to_string()
        };
        Ok(Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
    }
}

struct Kits {
    txs: Vec<(String, Value)>,
    asked: Mutex<Vec<String>>,
}

impl eravon_scan::ledger::Evidence for Kits {
    fn tx(&self, _chain_id: u64, tx: &str) -> eravon_scan::fault::R<Option<Value>> {
        self.asked.lock().expect("lock").push(tx.to_string());
        Ok(self.txs.iter().find(|(h, _)| h.eq_ignore_ascii_case(tx)).map(|(_, v)| v.clone()))
    }
    fn status(&self, _tx: &str) -> eravon_scan::fault::R<Option<bool>> {
        Ok(Some(true))
    }
    fn time(&self, _chain_id: u64, _block_hash: &str, number: u64) -> eravon_scan::fault::R<u64> {
        Ok(1_700_000_000 + number)
    }
    fn code_at(&self, _chain_id: u64, _block_hash: &str, _who: &str, _number: u64) -> Option<bool> {
        Some(false)
    }
    fn code_hash_at(&self, _addr: &str, _block: u64) -> eravon_scan::fault::R<String> {
        Ok(format!("0x{}", "cc".repeat(32)))
    }
}

#[test]
fn a_long_ledger_read_cold_asks_evidence_only_of_the_deciding_set_and_judges_as_the_whole_read() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let k = Privkey::from_bytes(&[0x11; 32]).expect("a key");
    let root = hexform::encode(&k.address());
    let (book, want) = long_book(&k, 60, 31);
    let w = eravon_scan::ledger::Window { chain_id: CHAIN, from: 0, to: 1_000, registries: vec![eravon_scan::ledger::Emitter::Address(REGISTRY.into())], senders: vec![root.clone()] };
    let basis = eravon_scan::ledger::basis_of(&[w]);
    let table = Table::new(CHAIN, vec!["http://127.0.0.1:30411".into()]).expect("table");
    let node = Node(std::sync::Arc::new(book.logs.clone()));
    let whole = {
        let ev = Kits { txs: book.txs.clone(), asked: Mutex::new(Vec::new()) };
        let _a = eravon_chain::action::open(None);
        let l = eravon_scan::ledger::read(&node, &table, &ev, CHAIN, &root, &basis, 1_000).expect("read");
        (l, ev.asked.into_inner().expect("asked").len())
    };
    let fast = {
        let ev = Kits { txs: book.txs.clone(), asked: Mutex::new(Vec::new()) };
        let _a = eravon_chain::action::open(None);
        let f = eravon_scan::fast::read(&node, &table, &ev, 1_000, &root, &basis, &eravon_scan::fast::wants_entry(&want)).expect("read");
        (f, ev.asked.into_inner().expect("asked").len())
    };
    println!("ASKED ledger-61-anchors-cold evidence whole={} fast={}", whole.1, fast.1);
    assert_eq!(whole.1, 61, "the whole read proves every anchor");
    assert_eq!(whole.0.records.len(), 61, "every anchor stands: {:?}", whole.0.not_anchors);
    assert!(fast.0.undecided().is_none(), "{:?}", fast.0.undecided());
    assert_eq!(fast.1, 2, "the fast read proves the first entry and the entry asked for, nothing else");
    let l = fast.0.ledger();
    assert!(l.entry(&want).is_some() && l.lineage.contains(&root), "and finds what the whole read finds");
    assert!(whole.0.entry(&want).is_some());
    assert_eq!(l.untested.len(), 59);
}

#[test]
fn an_empty_predicate_reads_the_whole_ledger_as_before() {
    let k = Privkey::from_bytes(&[0x12; 32]).expect("a key");
    let root = hexform::encode(&k.address());
    let (book, _) = long_book(&k, 8, 4);
    let w = eravon_scan::ledger::Window { chain_id: CHAIN, from: 0, to: 1_000, registries: vec![eravon_scan::ledger::Emitter::Address(REGISTRY.into())], senders: vec![root.clone()] };
    let basis = eravon_scan::ledger::basis_of(&[w]);
    let table = Table::new(CHAIN, vec!["http://127.0.0.1:30412".into()]).expect("table");
    let node = Node(std::sync::Arc::new(book.logs.clone()));
    let ev = Kits { txs: book.txs.clone(), asked: Mutex::new(Vec::new()) };
    let _a = eravon_chain::action::open(None);
    let old = eravon_scan::ledger::read(&node, &table, &ev, CHAIN, &root, &basis, 1_000).expect("read");
    let new = eravon_scan::ledger::read_over(&node, &table, &ev, 1_000, &root, &basis, None).expect("read");
    assert_eq!(eravon_galeed::canon::canonical(old.report.as_ref().expect("a report")).ok(), eravon_galeed::canon::canonical(new.report.as_ref().expect("a report")).ok());
    assert_eq!((old.label(), old.records.len(), new.untested.len()), (new.label(), new.records.len(), 0));
}

#[test]
fn a_basis_chain_the_home_has_not_added_is_named_not_narrowed_into_a_sentence() {
    let k = Privkey::from_bytes(&[0x13; 32]).expect("a key");
    let root = hexform::encode(&k.address());
    let (book, want) = long_book(&k, 6, 3);
    let here = eravon_scan::ledger::Window { chain_id: CHAIN, from: 0, to: 1_000, registries: vec![eravon_scan::ledger::Emitter::Address(REGISTRY.into())], senders: vec![root.clone()] };
    let there = eravon_scan::ledger::Window { chain_id: 10, ..here.clone() };
    let basis = eravon_scan::ledger::basis_of(&[there, here]);
    let table = Table::new(CHAIN, vec!["http://127.0.0.1:30413".into()]).expect("table");
    let node = Node(std::sync::Arc::new(book.logs.clone()));
    let ev = Kits { txs: book.txs.clone(), asked: Mutex::new(Vec::new()) };
    let _a = eravon_chain::action::open(None);
    let f = eravon_scan::fast::read(&node, &table, &ev, 1_000, &root, &basis, &eravon_scan::fast::wants_entry(&want)).expect("read");
    let l = f.ledger();
    assert_eq!(l.unadded, vec![10], "the chain the home has not added, by number");
    assert!(l.narrow.iter().all(|n| !n.contains("链 10")), "not folded into a narrowing sentence: {:?}", l.narrow);
    assert!(l.entry(&want).is_some(), "the chain the home reads still decides");
}

#[test]
fn a_ledger_judged_inside_the_kept_reads_asks_no_evidence_and_says_unread() {
    let k = Privkey::from_bytes(&[0x14; 32]).expect("a key");
    let root = hexform::encode(&k.address());
    let (book, want) = long_book(&k, 6, 3);
    let w = eravon_scan::ledger::Window { chain_id: CHAIN, from: 0, to: 1_000, registries: vec![eravon_scan::ledger::Emitter::Address(REGISTRY.into())], senders: vec![root.clone()] };
    let basis = eravon_scan::ledger::basis_of(&[w]);
    let table = Table::new(CHAIN, vec!["http://127.0.0.1:30414".into()]).expect("table");
    let node = Node(std::sync::Arc::new(book.logs.clone()));
    let ev = Kits { txs: book.txs.clone(), asked: Mutex::new(Vec::new()) };
    let _a = eravon_chain::action::open(None);
    let mut r = eravon_scan::ledger::Reader::over(&node, &table, &ev, 1_000, &root, &basis).expect("the logs");
    let kept = eravon_chain::recall::Recall::over(std::sync::Arc::new(eravon_chain::recall::Store::fresh(CHAIN)));
    let f = eravon_chain::recall::within(&kept, || eravon_scan::fast::settle(&mut |pick| r.judge(Some(pick), None), &eravon_scan::fast::wants_entry(&want))).expect("judged");
    assert!(ev.asked.lock().expect("lock").is_empty(), "no evidence is asked inside the kept reads");
    assert!(!kept.missed(), "and nothing is left for the kept reads to ask an old block for");
    assert!(matches!(f.undecided(), Some(eravon_scan::fast::Undecided::Unproved(_))), "the anchors not judged before are unread: {:?}", f.undecided());
    assert!(f.ledger().unchecked.iter().all(|n| n.reason.contains(eravon_scan::ledger::UNREAD)));
}

#[derive(Clone)]
struct Down(Node, u16);

impl Transport for Down {
    fn post(&self, url: &eravon_chain::seam::Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        if url.port == self.1 {
            return Err(eravon_chain::fault::Fault::Unread("the node does not answer".into()));
        }
        self.0.post(url, body)
    }
}

#[test]
fn a_chain_the_home_added_but_cannot_read_is_unread_and_the_chains_it_reads_still_decide() {
    let k = Privkey::from_bytes(&[0x15; 32]).expect("a key");
    let root = hexform::encode(&k.address());
    let (book, want) = long_book(&k, 6, 3);
    let here = eravon_scan::ledger::Window { chain_id: CHAIN, from: 0, to: 1_000, registries: vec![eravon_scan::ledger::Emitter::Address(REGISTRY.into())], senders: vec![root.clone()] };
    let there = eravon_scan::ledger::Window { chain_id: 10, ..here.clone() };
    let basis = eravon_scan::ledger::basis_of(&[there, here]);
    let kin = eravon_chain::table::Kin::of(|c| (c == 10).then(|| Table::new(10, vec!["http://127.0.0.1:30416".into()]).ok()).flatten());
    let table = Table::new(CHAIN, vec!["http://127.0.0.1:30415".into()]).expect("table").with_kin(kin);
    let node = Down(Node(std::sync::Arc::new(book.logs.clone())), 30416);
    let ev = Kits { txs: book.txs.clone(), asked: Mutex::new(Vec::new()) };
    let _a = eravon_chain::action::open(None);
    let f = eravon_scan::fast::read(&node, &table, &ev, 1_000, &root, &basis, &eravon_scan::fast::wants_entry(&want)).expect("victim: a buyer whose judge's basis holds a chain the home added but cannot reach; the whole read no longer fails");
    let l = f.ledger();
    assert_eq!(l.unread, vec![10], "the chain added but not read, by number");
    assert!(l.unadded.is_empty(), "it is not told as a chain the home never added");
    assert!(l.entry(&want).is_some(), "the chain the home reads still decides");
}
