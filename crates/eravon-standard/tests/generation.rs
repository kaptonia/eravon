use std::sync::Mutex;

use eravon_chain::endpoints::Table;
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};
use eravon_literals::constants as k7;
use eravon_standard::chain::{self, CaseOf};
use eravon_standard::fault::Fault;

#[derive(Clone)]
struct Nodes {
    code: fn(&str) -> Option<String>,
    said: String,
    seen: std::sync::Arc<Mutex<Vec<String>>>,
}

impl Nodes {
    fn answer_one(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let b = String::from_utf8_lossy(body).to_string();
        self.seen.lock().expect("锁").push(b.clone());
        let id = b.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("0").to_string();
        let method = b.split("\"method\":\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("");
        let addr = b.split("\"params\":[\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_ascii_lowercase();
        let result = match method {
            "eth_chainId" => format!("\"0x{:x}\"", k7::TRIAL_SEPOLIA.chain_id),
            "eth_blockNumber" => "\"0x40\"".to_string(),
            "eth_getBlockByNumber" => "{\"number\":\"0x40\",\"timestamp\":\"0x64\",\"baseFeePerGas\":\"0x1\"}".to_string(),
            "eth_getCode" => format!("\"{}\"", (self.code)(&addr).unwrap_or_else(|| "0x".into())),
            "eth_call" => format!("\"0x{}\"", self.said),
            _ => "null".to_string(),
        };
        Ok(Answer { status: 200, location: None, body: format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{result}}}").into_bytes() })
    }
}

impl Transport for Nodes {
    fn post(&self, url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        eravon_chain::ask::each_question(body, |b| self.answer_one(url, b))
    }
}

fn nodes(said: String) -> Nodes {
    Nodes { code: code_of, said, seen: std::sync::Arc::new(Mutex::new(Vec::new())) }
}

fn key_answer() -> String {
    format!("{}{}", "00".repeat(12), "22".repeat(20))
}

fn stage_answer(salt: &[u8; 32]) -> String {
    let word = |n: u64| format!("{n:064x}");
    [word(1), word(2), word(0), word(0), word(0), hex(salt)[2..].to_string()].concat()
}

fn table() -> Table {
    Table::new(k7::TRIAL_SEPOLIA.chain_id, vec!["http://127.0.0.1:8001".into(), "http://127.0.0.1:8002".into()]).expect("两个端点")
}

fn hex(b: &[u8]) -> String {
    eravon_standard::order::hex_of(b)
}

const FOREIGN_AT: &str = "0x3000000000000000000000000000000000000003";
const STRAY_AT: &str = "0x5000000000000000000000000000000000000005";
const CASE: [u8; 32] = [0x21; 32];

fn at(logic: &str) -> String {
    chain::instance_at(logic, &CASE).to_ascii_lowercase()
}

const OWN: &str = "0x1111111111111111111111111111111111111111";

fn code_of(addr: &str) -> Option<String> {
    let here = k7::STANDARD_TABLE.logic;
    for logic in [here, OWN, k7::FIRST_SEPOLIA.logic, k7::TRIAL_SEPOLIA.logic] {
        if addr == at(logic) {
            return Some(hex(&eravon_terms::derive::runtime(logic)));
        }
    }
    match addr {
        STRAY_AT => Some(hex(&eravon_terms::derive::runtime(here))),
        FOREIGN_AT => Some("0x6000".into()),
        _ => None,
    }
}

#[test]
fn a_cases_generation_is_its_instances_code_at_the_address_its_case_derives() {
    let case = CaseOf::Id(&CASE);
    let n = nodes(key_answer());
    let t = table();
    let trial = Some(k7::TRIAL_SEPOLIA.logic);
    let current = Some(k7::STANDARD_TABLE.logic);
    let here = k7::STANDARD_TABLE.logic;
    assert!(!chain::case_generation(&n, &t, &at(here), here, case, trial).expect("current code").is_past());
    for (row, shape) in [(k7::TRIAL_SEPOLIA, k7::Shape::Trial), (k7::FIRST_SEPOLIA, k7::Shape::First)] {
        for listing in [None, current, trial] {
            let g = chain::case_generation(&n, &t, &at(row.logic), here, case, listing).expect("a past code");
            assert!(g.is_past() && g.row().logic == row.logic && g.shape() == shape, "{listing:?}");
        }
        assert!(chain::code_generation(&n, &t, &at(row.logic), here, CaseOf::Text(&hex(&CASE))).expect("a past code").value.is_past());
    }
    assert!(matches!(chain::case_generation(&n, &t, FOREIGN_AT, here, case, trial), Err(Fault::CodeHash { .. })));
    let unopened = "0x4000000000000000000000000000000000000004";
    assert!(chain::case_generation(&n, &t, unopened, here, case, trial).expect("no code").is_past(), "no code yet: the listing's");
    assert!(!chain::case_generation(&n, &t, unopened, here, case, None).expect("no code").is_past(), "no listing: the current row");
    assert!(!chain::case_generation(&n, &t, unopened, here, case, current).expect("no code").is_past());
}

#[test]
fn the_proxys_code_anywhere_else_is_no_case_whatever_id_is_given() {
    let n = nodes(key_answer());
    let t = table();
    let here = k7::STANDARD_TABLE.logic;
    let at_other = chain::code_matches(&n, &t, STRAY_AT, here, CaseOf::Id(&CASE)).expect_err("victim: one acting on an account that only carries the code");
    assert!(matches!(at_other, Fault::Elsewhere { .. }));
    assert_eq!(at_other.name(), "E_A1_CODEHASH");
    assert!(matches!(chain::code_matches(&n, &t, &at(here), here, CaseOf::Id(&[0x22; 32])), Err(Fault::Elsewhere { .. })), "another case's id does not prove this address");
    assert!(chain::code_matches(&n, &t, &at(here), here, CaseOf::Id(&CASE)).is_ok());
    assert!(chain::code_matches(&n, &t, STRAY_AT, here, CaseOf::Itself).is_err(), "with no id in hand the account has to prove itself");
    assert!(chain::code_declared(&n, &t, STRAY_AT, here).is_ok(), "the reading of the code alone says the code alone");
    let own = OWN;
    assert!(chain::placed(k7::TRIAL_SEPOLIA.chain_id, own, &at(own), &CASE) && !chain::placed(k7::TRIAL_SEPOLIA.chain_id, here, &at(own), &CASE));
    assert!(!chain::misplaced(1, here, STRAY_AT, ""), "no id: nothing to hold the address to");
    assert!(chain::misplaced(1, here, STRAY_AT, &hex(&CASE)) && !chain::misplaced(1, here, &at(here), &hex(&CASE)));
    assert!(!chain::misplaced(1, here, &at(k7::FIRST_MAINNET.logic), &hex(&CASE)) && chain::misplaced(1, here, &at(k7::TRIAL_SEPOLIA.logic), &hex(&CASE)), "the generations of that chain and no other's");
}

#[test]
fn with_no_id_in_hand_an_opened_case_proves_its_own_address_under_the_logic_it_was_made_with() {
    let t = table();
    let here = k7::STANDARD_TABLE.logic;
    let opened = nodes(stage_answer(&CASE));
    for (logic, given) in [(here, here), (OWN, OWN), (here, OWN)] {
        assert!(chain::code_matches(&opened, &t, &at(logic), given, CaseOf::Itself).is_ok(), "victim: one naming only --instance, or running their own logic by --logic: {logic} under {given}");
        assert!(chain::code_matches(&opened, &t, &at(logic), given, CaseOf::Text("")).is_ok());
    }
    let got = chain::code_matches(&opened, &t, STRAY_AT, here, CaseOf::Itself).expect_err("a copied id does not derive this address");
    assert_eq!(got.precheck_gate(), Some(eravon_standard::precheck::GATE_STAGE));
}

#[test]
fn a_case_paid_and_deployed_and_not_opened_is_still_that_orders_place() {
    let t = table();
    let here = k7::STANDARD_TABLE.logic;
    let blank = nodes("0".repeat(64 * 16));
    assert!(chain::stage(&blank, &t, &at(here)).is_err(), "nothing is written in it yet, so it cannot say whose it is");
    assert!(!chain::deployed_generation(&blank, &t, &at(here), here, CaseOf::Id(&CASE)).expect("the order says whose it is").is_past(), "victim: a seller whose paid order cannot be opened");
    assert!(chain::deployed_generation(&blank, &t, &at(here), here, CaseOf::Itself).is_ok(), "with no id, one that holds nothing is told as not opened");
    assert!(chain::deployed_generation(&blank, &t, STRAY_AT, here, CaseOf::Id(&CASE)).is_err());
    let word = |n: u64| format!("{n:064x}");
    let live = nodes((0..16).map(|_| word(2)).collect());
    assert!(chain::deployed_generation(&live, &t, STRAY_AT, here, CaseOf::Itself).is_err(), "one that says it is open and proves no address is refused");
}

#[test]
fn the_acting_key_is_the_books_except_on_a_past_case() {
    let n = nodes(key_answer());
    let key = "0x1111111111111111111111111111111111111111";
    assert_eq!(chain::acting_key(&n, &table(), key, true).expect("raw"), key);
    assert!(n.seen.lock().expect("锁").is_empty(), "a past case asks no book");
    assert_eq!(chain::acting_key(&n, &table(), key, false).expect("book"), format!("0x{}", "22".repeat(20)));
}

#[test]
fn a_case_on_the_last_formal_contract_answers_its_stage_as_the_current_one_does() {
    let t = table();
    let logic = k7::FIRST_SEPOLIA.logic;
    let word = |n: u64| format!("{n:064x}");
    let ended = [word(1), word(2), word(1), word(2_500), word(9), hex(&CASE)[2..].to_string()].concat();
    let s = chain::stage(&nodes(ended), &t, &at(logic)).expect("its own stage()").value;
    assert!(s.past && !s.trial() && s.logic == logic);
    assert_eq!((s.ended, s.buyer_bps), (true, 2_500), "victim: a buyer in installments whose share of the stage before is read as nothing and who cannot take the next one back");
    assert_eq!(s.series_judge, format!("0x{}9", "0".repeat(39)));
    assert!(s.later_cancellable());
}
