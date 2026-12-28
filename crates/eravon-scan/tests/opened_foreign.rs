use eravon_chain::endpoints::Table;
use eravon_chain::seam::{Upto, Url};
use eravon_chain::transport::{Answer, Transport};
use eravon_literals::constants as k7;
use eravon_literals::json::In;
use eravon_scan::scan::Side;

const HEAD: u64 = 500;

#[derive(Clone)]
struct Chain {
    logs: Vec<String>,
    proxies: Vec<(String, &'static str)>,
    coded: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

impl Chain {
    fn answer_one(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let req = eravon_literals::json::read(body).expect("问是 JSON");
        let method = req.get("method").and_then(In::as_str).unwrap_or_default().to_string();
        let id = match req.get("id") {
            Some(In::Int(n)) => n.to_string(),
            Some(In::Str(s)) => format!("\"{s}\""),
            _ => "1".into(),
        };
        let params = req.get("params").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
        let result = match method.as_str() {
            "eth_chainId" => format!("\"0x{:x}\"", k7::default_network().chain_id),
            "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
            "eth_getCode" => {
                let addr = params[0].as_str().expect("地址").to_ascii_lowercase();
                self.coded.lock().unwrap().push(addr.clone());
                match self.proxies.iter().find(|(a, _)| *a == addr) {
                    Some((_, logic)) => format!("\"{}\"", eravon_standard::order::hex_of(&eravon_terms::derive::runtime(logic))),
                    None => "\"0x6000600055\"".into(),
                }
            }
            "eth_getLogs" => match params[0].get("address") {
                Some(In::Arr(a)) if a.is_empty() => format!("[{}]", self.logs.join(",")),
                Some(_) => "[]".into(),
                None => format!("[{}]", self.logs.join(",")),
            },
            "eth_call" => format!("\"0x{}\"", "0".repeat(64)),
            _ => "null".into(),
        };
        Ok(Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
    }
}

impl Transport for Chain {
    fn post(&self, url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        eravon_chain::ask::each_question(body, |b| self.answer_one(url, b))
    }
}

fn addr(b: u8) -> String {
    format!("0x{}", format!("{b:02x}").repeat(20))
}

fn topic_of(a: &str) -> String {
    format!("\"0x{}{}\"", "0".repeat(24), a.trim_start_matches("0x"))
}

fn opened(emitter: &str, topics: &[String], block: u64) -> String {
    let t0 = format!("\"{}\"", eravon_standard::order::hex_of(&eravon_standard::sol::OPENED.topic0()));
    let all: Vec<String> = std::iter::once(t0).chain(topics.iter().cloned()).collect();
    format!(
        r#"{{"address":"{emitter}","topics":[{}],"data":"0x","blockNumber":"0x{block:x}","logIndex":"0x0","transactionHash":"0x{:064x}","blockHash":"0x{:064x}"}}"#,
        all.join(","),
        block,
        block + 1
    )
}

fn chain(logs: Vec<String>, proxies: Vec<(String, &'static str)>) -> Chain {
    Chain { logs, proxies, coded: Default::default() }
}

fn at(logic: &str, case: u8) -> String {
    eravon_standard::chain::instance_at(logic, &[case; 32]).to_ascii_lowercase()
}

fn case(b: u8) -> String {
    format!("\"0x{}\"", format!("{b:02x}").repeat(32))
}

fn table(host: u8) -> Table {
    Table::new(1, vec![format!("http://127.0.9.{host}:1")]).expect("端点表")
}

#[test]
fn a_foreign_three_topic_opened_is_dropped_and_counted() {
    let (instance, forger, seller, buyer) = (at(k7::STANDARD_TABLE.logic, 0xc7), addr(0x22), addr(0xa1), addr(0xb1));
    let t = chain(
        vec![opened(&forger, &[case(0xc7), topic_of(&seller)], 10), opened(&instance, &[case(0xc7), topic_of(&seller), topic_of(&buyer)], 20)],
        vec![(instance.clone(), k7::STANDARD_TABLE.logic)],
    );
    let sw = eravon_scan::scan::by_key(&t, &table(1), k7::STANDARD_TABLE.logic, Side::Seller, &seller, 0, Upto::Block(HEAD))
        .expect("他码发出者的三 topic 日志不拒整趟");
    assert_eq!(sw.foreign, 1, "他码那一条丢掉并计数");
    assert_eq!(sw.cases.len(), 1, "真案照收");
    assert_eq!((sw.cases[0].instance.as_str(), sw.cases[0].buyer.as_str()), (instance.as_str(), buyer.as_str()));
}

#[test]
fn an_account_of_the_proxys_code_off_its_cases_address_opens_nothing_and_stops_no_scan() {
    let now = k7::STANDARD_TABLE.logic;
    let was = k7::FIRST_MAINNET.logic;
    let (seller, buyer) = (addr(0xa3), addr(0xb3));
    let four = |c: u8| vec![case(c), topic_of(&seller), topic_of(&buyer)];
    let (real, old) = (at(now, 0x01), at(was, 0x02));
    let (stray, copies, three, past, past_three) = (addr(0x41), addr(0x42), addr(0x43), addr(0x44), addr(0x45));
    let t = chain(
        vec![
            opened(&stray, &four(0x03), 10),
            opened(&copies, &four(0x01), 11),
            opened(&three, &[case(0x04), topic_of(&seller)], 12),
            opened(&past, &four(0x02), 13),
            opened(&past_three, &[case(0x05), topic_of(&seller)], 14),
            opened(&real, &four(0x01), 20),
            opened(&old, &four(0x02), 21),
        ],
        vec![(stray.clone(), now), (copies.clone(), now), (three.clone(), now), (past.clone(), was), (past_three.clone(), was), (real.clone(), now), (old.clone(), was)],
    );
    let sweep = |known: &[String], host: u8| {
        eravon_scan::scan::by_keys(&t, &table(host), now, Side::Seller, std::slice::from_ref(&seller), 0, Upto::Block(HEAD), known).expect("victim: a seller whose start-up scan stops at one forged log")
    };
    let sw = sweep(&[], 3);
    let got: Vec<(&str, u64)> = sw.cases.iter().map(|c| (c.instance.as_str(), c.block)).collect();
    assert_eq!(got, vec![(real.as_str(), 20), (old.as_str(), 21)], "the two generations' own cases, each once, by the address its case id derives");
    assert_eq!(sw.foreign, 5, "each forged form is dropped and counted");
    let asked = t.coded.lock().unwrap().clone();
    assert!([&stray, &copies, &three, &past, &past_three].iter().all(|a| !asked.contains(a)), "an address no case id derives is not even asked its code: {asked:?}");
    let sw = sweep(&[stray.clone(), copies.clone(), three, past, past_three], 4);
    assert_eq!((sw.cases.len(), sw.foreign), (2, 5), "victim: one upgrading with a forged account already on the list of accounts whose code was read");
}

#[test]
fn a_case_under_a_logic_given_by_hand_is_still_a_case() {
    let own = "0x1111111111111111111111111111111111111111";
    let (seller, buyer) = (addr(0xa4), addr(0xb4));
    let mine = at(own, 0x06);
    let t = chain(vec![opened(&mine, &[case(0x06), topic_of(&seller), topic_of(&buyer)], 9)], vec![(mine.clone(), "0x1111111111111111111111111111111111111111")]);
    let sw = eravon_scan::scan::by_key(&t, &table(5), own, Side::Seller, &seller, 0, Upto::Block(HEAD)).expect("the scan");
    assert_eq!((sw.cases.len(), sw.foreign), (1, 0), "victim: one running against a chain of their own with --logic");
}
