use eravon_chain::endpoints::Table;
use eravon_chain::read::Deployed;
use eravon_chain::seam::{Upto, Url};
use eravon_chain::transport::{Answer, Transport};
use eravon_literals::constants as k7;
use eravon_literals::json::In;
use eravon_standard::{order::hex_of, sol};

const HEAD: u64 = 26_900_000;
const OWN: &str = "0x1111111111111111111111111111111111111111";

#[derive(Clone, Default)]
struct Chain {
    logs: Vec<(String, String)>,
    proxies: Vec<(String, String)>,
}

impl Chain {
    fn answer_one(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let req = eravon_literals::json::read(body).expect("a JSON question");
        let id = req.get("id").map(|i| String::from_utf8_lossy(&eravon_literals::json::write_in(i)).into_owned()).unwrap_or_else(|| "1".into());
        let first = req.get("params").and_then(In::as_arr).and_then(|p| p.first());
        let result = match req.get("method").and_then(In::as_str).unwrap_or_default() {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
            "eth_getCode" => {
                let a = first.and_then(In::as_str).unwrap_or_default().to_ascii_lowercase();
                self.proxies.iter().find(|(x, _)| *x == a).map_or("\"0x\"".into(), |(_, logic)| format!("\"{}\"", hex_of(&eravon_terms::derive::runtime(logic))))
            }
            "eth_getLogs" => {
                let at = first.and_then(|f| f.get("address")).map(|a| String::from_utf8_lossy(&eravon_literals::json::write_in(a)).to_ascii_lowercase()).unwrap_or_default();
                format!("[{}]", self.logs.iter().filter(|(a, _)| at.contains(a.as_str())).map(|(_, l)| l.clone()).collect::<Vec<_>>().join(","))
            }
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
    hex_of(&[b; 20])
}

fn topic(a: &str) -> String {
    format!("0x{:0>64}", a.trim_start_matches("0x"))
}

fn log(emitter: &str, topics: &[String], data: &str, block: u64) -> (String, String) {
    let topics: Vec<String> = topics.iter().map(|t| format!("\"{t}\"")).collect();
    let row = format!(r#"{{"address":"{emitter}","blockHash":"0x{:064x}","blockNumber":"0x{block:x}","data":"0x{data}","logIndex":"0x0","topics":[{}],"transactionHash":"0x{block:064x}"}}"#, block + 1, topics.join(","));
    (emitter.to_ascii_lowercase(), row)
}

fn opened(emitter: &str, case: u8, buyer: &str, terms: u8, block: u64) -> (String, String) {
    let data = [topic(&addr(0xa4)), format!("0x{:064x}", 1000), hex_of(&[terms; 32])].map(|w| w[2..].to_string()).concat();
    log(emitter, &[hex_of(&sol::OPENED.topic0()), hex_of(&[case; 32]), topic(&addr(0xa1)), topic(buyer)], &data, block)
}

fn at(logic: &str, case: u8) -> String {
    eravon_standard::chain::instance_at(logic, &[case; 32]).to_ascii_lowercase()
}

fn table(host: u8) -> Table {
    Table::new(1, vec![format!("http://127.0.11.{host}:1")]).expect("a table")
}

#[test]
fn an_orders_history_takes_its_opening_only_from_the_case_its_address_is_derived_from() {
    let logic = k7::STANDARD_TABLE.logic;
    let (real, stray, buyer, other) = (at(logic, 0x01), addr(0x41), addr(0xb1), addr(0xb2));
    let consent = |who: &str, instance: &str, case: u8, block: u64| {
        let d = eravon_terms::derive::digest(1, instance, &[case; 32]);
        log(&logic.to_ascii_lowercase(), &[hex_of(&sol::CONSENTED_EV.topic0()), topic(who), hex_of(&d)], "", block)
    };
    let t = Chain {
        logs: vec![
            opened(&real, 0x07, &other, 0x51, 26_800_000),
            opened(&real, 0x01, &buyer, 0x52, 26_800_010),
            opened(&stray, 0x01, &buyer, 0x52, 26_800_020),
            consent(&other, &real, 0x07, 26_799_000),
            consent(&buyer, &real, 0x01, 26_799_010),
            consent(&buyer, &stray, 0x01, 26_799_020),
        ],
        proxies: vec![(real.clone(), logic.into()), (stray.clone(), logic.into())],
    };
    let consents = |instance: &str, host: u8| -> Vec<u64> {
        let h = eravon_scan::scan::history(&t, &table(host), 1, logic, instance, Deployed::Look, 0, Upto::Block(HEAD)).expect("a history");
        h.iter().filter(|m| m.name == "Consented").map(|m| m.block).collect()
    };
    assert_eq!(consents(&real, 1), vec![26_799_010], "victim: a buyer shown a consent another key gave, and not their own");
    assert_eq!(consents(&stray, 2), Vec::<u64>::new(), "victim: a buyer shown their own consent under an account that copied the case");
}

#[test]
fn an_opening_is_read_under_a_contract_the_reader_named_and_never_one_the_account_names_for_itself() {
    let (now, first) = (k7::STANDARD_TABLE.logic, k7::FIRST_MAINNET.logic);
    let buyer = addr(0xb1);
    let (known, own) = (eravon_scan::terms::declared(1), vec![OWN.to_string()]);
    let rows: [(&str, String, &str, &[String], bool); 7] = [
        ("the standard's", at(now, 0x01), now, &known, true),
        ("the former standard's", at(first, 0x01), first, &known, true),
        ("one made with --logic, read with it", at(OWN, 0x01), OWN, &own, true),
        ("one of a logic nobody named", at(OWN, 0x01), OWN, &known, false),
        ("the standard's, with another logic given too", at(now, 0x01), now, &own, true),
        ("an account of the standard's code off its case's address", addr(0x41), now, &known, false),
        ("an account of the former code off its case's address", addr(0x42), first, &known, false),
    ];
    for (i, (what, instance, logic, logics, is)) in rows.iter().enumerate() {
        let t = Chain { logs: vec![opened(instance, 0x01, &buyer, 0x52, 26_800_010)], proxies: vec![(instance.clone(), (*logic).into())] };
        let got = eravon_scan::terms::opened(&t, &table(10 + i as u8), logics, instance, 0).expect("read").map(|o| (o.case_id, o.terms_hash));
        assert_eq!(got, is.then_some(([0x01; 32], [0x52; 32])), "{what}; victim: a judge handed terms by an account that only says it is the standard's");
    }
}

#[test]
fn a_partys_record_counts_what_they_registered_and_took_down_on_every_formal_contract() {
    let seller = addr(0xa1);
    let mark = |logic: &str, event: eravon_standard::sol::Ev, n: u8, block: u64| log(&logic.to_ascii_lowercase(), &[hex_of(&event.topic0()), topic(&seller), hex_of(&[n; 32])], "", block);
    let t = Chain {
        logs: vec![
            mark(k7::FIRST_MAINNET.logic, sol::CONSENTED_EV, 0x01, 26_700_000),
            mark(k7::FIRST_MAINNET.logic, sol::REVOKED_EV, 0x02, 26_700_010),
            mark(k7::STANDARD_TABLE.logic, sol::CONSENTED_EV, 0x03, 26_800_000),
            mark(OWN, sol::CONSENTED_EV, 0x04, 26_800_010),
        ],
        proxies: Vec::new(),
    };
    let r = eravon_scan::records::for_record(&t, &table(30), 1, k7::STANDARD_TABLE.logic, &seller).expect("a record");
    assert_eq!((r.consented.len(), r.revoked.len()), (2, 1), "victim: a buyer looking a seller up after the contract was replaced, shown a seller who never took a link down");
}
