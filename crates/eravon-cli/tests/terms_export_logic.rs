use eravon_literals::constants as k7;
use eravon_literals::json::In;
use eravon_standard::{abi, order::hex_of, sol};
use std::io::{Read, Write};

const HEAD: u64 = 26_900_000;
const OWN: &str = "0x1111111111111111111111111111111111111111";

fn topic(a: &str) -> String {
    format!("0x{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
}

fn log(emitter: &str, topics: &[String], data: &str) -> String {
    let topics: Vec<String> = topics.iter().map(|t| format!("\"{t}\"")).collect();
    format!(r#"{{"address":"{}","blockHash":"0x{:064x}","blockNumber":"0x{:x}","data":"{data}","logIndex":"0x0","removed":false,"topics":[{}],"transactionHash":"0x{}","transactionIndex":"0x0"}}"#, emitter.to_ascii_lowercase(), 7, HEAD - 50, topics.join(","), "22".repeat(32))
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

fn node(instance: String, logic: &'static str, opened: String, posted: String) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut s = s;
            let Some(body) = body_of(&mut s) else { continue };
            let one = |q: &In| {
                let id = q.get("id").map(|i| String::from_utf8_lossy(&eravon_literals::json::write_in(i)).into_owned()).unwrap_or_else(|| "1".into());
                let asked = String::from_utf8_lossy(&eravon_literals::json::write_in(q)).to_ascii_lowercase();
                let result = match q.get("method").and_then(In::as_str).unwrap_or_default() {
                    "eth_chainId" => "\"0x1\"".to_string(),
                    "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
                    "eth_getCode" if asked.contains(&instance) => format!("\"{}\"", hex_of(&eravon_terms::derive::runtime(logic))),
                    "eth_getCode" => "\"0x\"".to_string(),
                    "eth_getLogs" if asked.contains(&hex_of(&sol::OPENED.topic0())) => format!("[{opened}]"),
                    "eth_getLogs" if asked.contains(&hex_of(&sol::POSTED.topic0())) => format!("[{posted}]"),
                    "eth_getLogs" => "[]".to_string(),
                    _ => "null".to_string(),
                };
                format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#)
            };
            let q = eravon_literals::json::read(body.as_bytes()).expect("a JSON question");
            let out = match q.as_arr() {
                Some(qs) => format!("[{}]", qs.iter().map(one).collect::<Vec<_>>().join(",")),
                None => one(&q),
            };
            let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
        }
    });
    url
}

#[test]
fn the_terms_of_an_order_under_a_logic_given_by_hand_are_exported_by_its_instance() {
    use eravon_cli::deskops::terms::{export, Asked, Place, E_TERMS_EXPORT_NOT_OPENED};
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/listings/l001_ok_full.json");
    let doc = std::fs::read(corpus).expect("a listing");
    let l = eravon_link::listing::listing(&doc).expect("reads");
    let case = [0x01; 32];
    let posted = log(k7::BOARD, &[hex_of(&sol::POSTED.topic0()), topic(&l.order.seller_key), l.terms_hash.clone(), hex_of(&eravon_galeed::hash::sha256(&doc))], &hex_of(&abi::encode(&[abi::Val::Bytes(doc.clone())])));
    let run = |instance: &str, logic: &'static str| {
        let data = [topic(&l.token), format!("0x{:064x}", 1000), l.terms_hash.clone()].map(|w| w[2..].to_string()).concat();
        let opened = log(instance, &[hex_of(&sol::OPENED.topic0()), hex_of(&case), topic(&l.order.seller_key), topic(&hex_of(&[0xb1; 20]))], &format!("0x{data}"));
        let table = eravon_chain::endpoints::Table::new(1, vec![node(instance.to_ascii_lowercase(), logic, opened, posted.clone())]).expect("a table");
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
        let out = std::env::temp_dir().join(format!("terms-export-{}-{}", std::process::id(), &instance[2..10]));
        let logics = if logic == OWN { vec![OWN.to_string()] } else { eravon_scan::terms::declared(1) };
        let got = export(&t, &table, &logics, &Asked::Order(instance.to_string()), &Place::File(out.display().to_string()));
        let written = std::fs::read(&out).ok();
        assert_eq!(written.is_some(), eravon_os::mark_of(&out).is_some(), "victim: a judge who opens terms a seller posted with no word that they came from outside");
        let _ = std::fs::remove_file(&out);
        (got, written)
    };
    for logic in [OWN, k7::STANDARD_TABLE.logic, k7::FIRST_MAINNET.logic] {
        let (got, written) = run(&eravon_standard::chain::instance_at(logic, &case), logic);
        let x = got.unwrap_or_else(|e| panic!("victim: a judge on a chain of their own, told the order in front of them has not been opened: {e:?}"));
        assert_eq!((x.order.map(|o| o.1), written.as_deref()), (Some(case), Some(l.terms_text.as_bytes())));
    }
    eravon_os::refuse_marks(true);
    let (got, written) = run(&eravon_standard::chain::instance_at(OWN, &case), OWN);
    eravon_os::refuse_marks(false);
    assert!(got.is_err() && written.is_none(), "victim: a judge told the terms were not written while they lie there with no word that they came from outside: {got:?}");
    let (got, written) = run(&hex_of(&[0x41; 20]), OWN);
    let eravon_cli::fault::Fault::Named { name, .. } = got.expect_err("an account off its case's address opened nothing") else { panic!("a named refusal") };
    assert_eq!((name, written), (E_TERMS_EXPORT_NOT_OPENED, None));
}
