use eravon_literals::constants as k7;
use eravon_standard::{abi, order::hex_of, sol};
use std::io::{Read, Write};

const TX: &str = "0x1111111111111111111111111111111111111111111111111111111111111111";
const ELSEWHERE: &str = "0x00000000000000000000000000000000000b0a2d";
const BOARD_RUNTIME: &str = "60808060405260043610156011575f80fd5b5f3560e01c6343a860f4146023575f80fd5b3460ed57604036600319011260ed5760243567ffffffffffffffff811160ed573660238201121560ed5780600401359167ffffffffffffffff831160ed576024820191602484369201011160ed575f8184846020943780858101838152039060025afa1560e2575f519180604051926020845281602085015260408401375f604082840101527fca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50600435926040813394601f80199101168101030190a4005b6040513d5f823e3d90fd5b5f80fd";

fn node(at: &'static str, document: Vec<u8>, key: [u8; 32]) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut s = s;
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            let req = loop {
                match s.read(&mut buf) {
                    Ok(0) | Err(_) => break String::new(),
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
            let id = req.split("\"id\":").nth(1).and_then(|r| r.split([',', '}']).next()).unwrap_or("1").trim().to_string();
            let topics = [hex_of(&sol::POSTED.topic0()), format!("0x{}{}", "0".repeat(24), "a1".repeat(20)), hex_of(&key), hex_of(&eravon_galeed::hash::sha256(&document))].map(|t| format!("\"{t}\"")).join(",");
            let result = match req.split("\"method\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("") {
                "eth_chainId" => "\"0x1\"".to_string(),
                "eth_blockNumber" => "\"0x10\"".to_string(),
                "eth_getCode" => format!("\"0x{BOARD_RUNTIME}\""),
                "eth_getTransactionReceipt" => format!(
                    r#"{{"blockNumber":"0x5","contractAddress":null,"effectiveGasPrice":"0x1","gasUsed":"0x1","logs":[{{"address":"{}","topics":[{topics}],"data":"{}","blockNumber":"0x5","logIndex":"0x0","transactionHash":"{TX}","blockHash":"0x{}"}}],"status":"0x1"}}"#,
                    at.to_ascii_lowercase(),
                    hex_of(&abi::encode(&[abi::Val::Bytes(document.clone())])),
                    "bb".repeat(32)
                ),
                _ => "null".to_string(),
            };
            let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}");
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
        }
    });
    url
}

#[test]
fn a_link_whose_document_stands_only_on_a_copy_of_the_board_opens_nothing() {
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/listings/l001_ok_full.json");
    let doc = std::fs::read(corpus).expect("a listing");
    let key = eravon_standard::order::b32_of("termsHash", &eravon_link::listing::listing(&doc).expect("reads").terms_hash).expect("a hash");
    let text = eravon_goods::link::link_of(1, TX, &doc).expect("a link");
    let (link, _) = eravon_link::transport::decode_link(text.as_bytes()).expect("reads back");
    let open = |at: &'static str| {
        let w = eravon_cli::shared::Wire {
            t: eravon_chain::transport::Auto::web_roots().expect("a transport"),
            table: eravon_chain::endpoints::Table::new(1, vec![node(at, doc.clone(), key)]).expect("a table"),
            source: eravon_cli::home::Source::Identity,
            chain_id: 1,
            logic: k7::STANDARD_TABLE.logic.into(),
            registries: Vec::new(),
        };
        eravon_cli::buyer::posted(&w, &link)
    };
    assert_eq!(open(k7::BOARD).expect("the board's own post"), doc);
    let e = open(ELSEWHERE).expect_err("victim: a buyer paying by a listing that was never posted on the standard's board");
    let eravon_cli::fault::Fault::Down { token, .. } = &e else { panic!("{e:?}") };
    assert_eq!(token, "E_LINK_UNPOSTED");
}
