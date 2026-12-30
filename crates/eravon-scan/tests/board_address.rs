use eravon_chain::endpoints::Table;
use eravon_chain::seam::{Upto, Url};
use eravon_chain::transport::{Answer, Transport};
use eravon_literals::constants as k7;
use eravon_literals::json::In;
use eravon_scan::board;
use eravon_standard::{abi, order::hex_of, sol};

const TX: &str = "0x1111111111111111111111111111111111111111111111111111111111111111";
const ELSEWHERE: &str = "0x00000000000000000000000000000000000b0a2d";
const DOC: &[u8] = b"{\"v\":\"eravon.listing/1\"}";
const KEY: [u8; 32] = [0x22; 32];
const BOARD_RUNTIME: &str = "60808060405260043610156011575f80fd5b5f3560e01c6343a860f4146023575f80fd5b3460ed57604036600319011260ed5760243567ffffffffffffffff811160ed573660238201121560ed5780600401359167ffffffffffffffff831160ed576024820191602484369201011160ed575f8184846020943780858101838152039060025afa1560e2575f519180604051926020845281602085015260408401375f604082840101527fca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50600435926040813394601f80199101168101030190a4005b6040513d5f823e3d90fd5b5f80fd";

#[derive(Clone)]
struct Chain {
    logs: Vec<(String, String)>,
    asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl Chain {
    fn answer_one(&self, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let text = String::from_utf8_lossy(body).to_string();
        self.asked.lock().unwrap().push(text);
        let req = eravon_literals::json::read(body).expect("a JSON question");
        let id = match req.get("id") {
            Some(In::Int(n)) => n.to_string(),
            Some(In::Str(s)) => format!("\"{s}\""),
            _ => "1".into(),
        };
        let params = req.get("params").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
        let all = |want: Option<&str>| self.logs.iter().filter(|(a, _)| want.is_none_or(|w| w.eq_ignore_ascii_case(a))).map(|(_, l)| l.clone()).collect::<Vec<_>>().join(",");
        let result = match req.get("method").and_then(In::as_str).unwrap_or_default() {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => "\"0x1f4\"".to_string(),
            "eth_getCode" => format!("\"0x{BOARD_RUNTIME}\""),
            "eth_getTransactionReceipt" => format!(r#"{{"blockNumber":"0x5","contractAddress":null,"effectiveGasPrice":"0x1","gasUsed":"0x1","logs":[{}],"status":"0x1"}}"#, all(None)),
            "eth_getLogs" => {
                let at = match params[0].get("address") {
                    Some(In::Str(s)) => Some(s.clone()),
                    Some(In::Arr(a)) => a.first().and_then(|x| x.as_str().map(str::to_string)),
                    _ => None,
                };
                format!("[{}]", all(at.as_deref()))
            }
            _ => "null".into(),
        };
        Ok(Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
    }
}

impl Transport for Chain {
    fn post(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        eravon_chain::ask::each_question(body, |b| self.answer_one(b))
    }
}

fn posted(at: &str, block: u64) -> (String, String) {
    let doc = hex_of(&abi::encode(&[abi::Val::Bytes(DOC.to_vec())]));
    let topics = [hex_of(&sol::POSTED.topic0()), format!("0x{}{}", "0".repeat(24), "a1".repeat(20)), hex_of(&KEY), hex_of(&eravon_galeed::hash::sha256(DOC))].map(|t| format!("\"{t}\"")).join(",");
    (at.to_string(), format!(r#"{{"address":"{}","topics":[{topics}],"data":"{doc}","blockNumber":"0x{block:x}","logIndex":"0x0","transactionHash":"{TX}","blockHash":"0x{}"}}"#, at.to_ascii_lowercase(), "bb".repeat(32)))
}

fn chain(logs: Vec<(String, String)>) -> Chain {
    Chain { logs, asked: Default::default() }
}

fn table(host: u8) -> Table {
    Table::new(1, vec![format!("http://127.0.8.{host}:1")]).expect("a table")
}

#[test]
fn a_post_is_read_only_from_the_boards_own_address() {
    let hash = eravon_galeed::hash::sha256(DOC);
    let both = chain(vec![posted(ELSEWHERE, 5), posted(k7::BOARD, 5)]);
    assert_eq!(board::by_tx(&both, &table(1), TX, &hash).expect("read").len(), 1);
    let away = chain(vec![posted(ELSEWHERE, 5)]);
    assert!(board::by_tx(&away, &table(2), TX, &hash).expect("read").is_empty(), "victim: a buyer opening a link whose document stands only on an account that carries the board's code");
    assert_eq!(board::by_key(&both, &table(3), &KEY, 0, Upto::Latest).expect("read").len(), 1);
    assert!(board::by_key(&away, &table(4), &KEY, 0, Upto::Latest).expect("read").is_empty(), "victim: a company seller whose product is marked as posted by another's copy");
    assert!(board::by_poster(&away, &table(5), &[format!("0x{}", "a1".repeat(20))], 0, Upto::Latest).expect("read").is_empty());
    let asked = away.asked.lock().unwrap().join("\n");
    assert!(asked.to_ascii_lowercase().contains(&k7::BOARD.to_ascii_lowercase()), "the logs are asked of the board: {asked}");
    assert!(!asked.contains("eth_getCode"), "an address is no question to a node: {asked}");
}

#[test]
fn a_dossiers_posting_is_still_known_by_the_boards_code_wherever_it_stands() {
    let hash = eravon_galeed::hash::sha256(DOC);
    let away = chain(vec![posted(ELSEWHERE, 5), posted(k7::BOARD, 5)]);
    assert_eq!(board::carried_by_tx(&away, &table(6), TX, &hash).expect("read").len(), 2, "eravon.dossier/1 5.1 knows the emitter by its code; victim: one whose exported dossier is refused by the reader's rule");
}

#[test]
fn the_offers_of_many_orders_are_read_in_one_question_and_each_goes_to_its_own_order() {
    let at = |n: u8| format!("0x{}", format!("{n:02x}").repeat(20));
    let seller = at(0x51);
    let sheet = |case: [u8; 32], instance: &str, bps: u64| {
        let doc = format!(r#"{{"buyerBps":{bps},"chainId":1,"expiry":900,"instance":"{instance}","sig":"","v":"eravon.settle/1"}}"#).into_bytes();
        let topics = [hex_of(&sol::POSTED.topic0()), format!("0x{}{}", "0".repeat(24), "a1".repeat(20)), hex_of(&case), hex_of(&eravon_galeed::hash::sha256(&doc))].map(|t| format!("\"{t}\"")).join(",");
        (k7::BOARD.to_string(), format!(r#"{{"address":"{}","topics":[{topics}],"data":"{}","blockNumber":"0x5","logIndex":"0x{bps:x}","transactionHash":"{TX}","blockHash":"0x{}"}}"#, k7::BOARD.to_ascii_lowercase(), hex_of(&abi::encode(&[abi::Val::Bytes(doc)])), "bb".repeat(32)))
    };
    let (a, b, c) = ([0x0a; 32], [0x0b; 32], [0x0c; 32]);
    let node = chain(vec![sheet(a, &at(1), 3000), sheet(b, &at(2), 500), sheet(b, &at(9), 700)]);
    let of = |case_id: [u8; 32], n: u8| board::OfCase { case_id, instance: at(n), seller: seller.clone() };
    let got = board::settles_by_cases(&node, &table(7), &[of(a, 1), of(b, 2), of(c, 3)], 1, 0).expect("read");
    let bps: Vec<Vec<u64>> = got.iter().map(|v| v.iter().map(|(_, st)| st.buyer_bps).collect()).collect();
    assert_eq!(bps, vec![vec![3000], vec![500], vec![]], "victim: a buyer shown another order's settlement");
    assert_eq!(node.asked.lock().unwrap().iter().filter(|q| q.contains("eth_getLogs")).count(), 1, "one question however many orders are open");
    assert!(board::settles_by_cases(&chain(Vec::new()), &table(8), &[], 1, 0).expect("nothing to ask").is_empty());
}
