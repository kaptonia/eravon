#[path = "../../eravon-watch/tests/common/mod.rs"]
mod common;

use common::{phase, status_of, topic, word, Node, Rec, CHAIN, HEAD, NOW};
use eravon_literals::constants as k7;
use eravon_standard::abi::{self, Val};
use eravon_standard::order::hex_of;
use eravon_watch::order::{self, Order, State};
use eravon_watch::Wire;
use galeed::cryptox::{self, Privkey};
use galeed::json;

const JUDGE: [u8; 32] = [0x61; 32];

fn entry(seq: u64, prev: Option<&[u8]>, kind: &str, body: &str) -> Vec<u8> {
    let key = Privkey::from_bytes(&JUDGE).expect("a key");
    let mut six = vec![
        ("body".to_string(), json::read(body.as_bytes()).expect("a body")),
        ("entryType".to_string(), json::Value::Str(kind.into())),
        ("judge".to_string(), json::Value::Str(hex_of(&key.address()))),
        ("prev".to_string(), prev.map_or(json::Value::Null, |p| json::Value::Str(hex_of(&cryptox::sha256(p))))),
        ("seq".to_string(), json::Value::Int(seq)),
        ("spec".to_string(), json::Value::Str(galeed::LAW.into())),
    ];
    let signed = galeed::sign::sign_as(&key, &json::canonical(&json::Value::Obj(six.clone())).expect("canonical"), galeed::literals::SEAT_JUDGE, galeed::LAW).expect("signed");
    six.push(("sig".to_string(), json::Value::Str(hex_of(&signed.sig))));
    json::canonical(&json::Value::Obj(six)).expect("canonical")
}

fn anchored(node: &Node, judge: &str, instance: &str, entry: &[u8], nonce: u64, block: u64) {
    let id = cryptox::sha256(entry);
    let to: [u8; 20] = eravon_standard::order::addr_of("case", instance).expect("an address");
    let fees = eravon_chain::send::Fees { max_fee: 3, priority: 1, gas_limit: 90_000, from_chain: false, data: 0 };
    let mut input = vec![0xaa, 0xbb, 0xcc, 0xdd];
    input.extend_from_slice(&id);
    let (raw, tx) = eravon_chain::send::sign_plain(&JUDGE, CHAIN, to, 0, &input, fees, nonce).expect("signed");
    let n = raw.len();
    let (y, r, s) = (raw[n - 67] & 1, hex_of(&raw[n - 65..n - 33]), hex_of(&raw[n - 32..]));
    let trim = |h: &str| format!("0x{}", h[2..].trim_start_matches('0'));
    let tx = hex_of(&tx);
    let shown = format!(
        r#"{{"accessList":[],"blockHash":"0x{block:064x}","blockNumber":"0x{block:x}","chainId":"0x{CHAIN:x}","from":"{judge}","gas":"0x{:x}","gasPrice":"0x3","hash":"{tx}","input":"{}","maxFeePerGas":"0x3","maxPriorityFeePerGas":"0x1","nonce":"0x{nonce:x}","r":"{}","s":"{}","to":"{instance}","transactionIndex":"0x0","type":"0x2","v":"0x{y:x}","value":"0x0","yParity":"0x{y:x}"}}"#,
        90_000,
        hex_of(&input),
        trim(&r),
        trim(&s)
    );
    node.on(|t| {
        t.txs.insert(tx.clone(), shown);
        t.recs.push(Rec { address: instance.into(), topics: vec![eravon_scan::scan::anchored_topic0(), topic(judge), hex_of(&id)], data: hex_of(&abi::encode(&[Val::Bytes(entry.to_vec())])), block, tx });
    });
}

#[test]
fn the_ruling_of_a_case_on_the_last_contract_is_read_from_that_case() {
    let data = eravon_vault::testing::fresh();
    let me = eravon_vault::onboard::land(&data, eravon_vault::onboard::Mode::First, eravon_store::vault::Seat::Buyer, "主钥", false, eravon_vault::onboard::Source::Words("test test test test test test test test test test test junk"), "48261537", None, None, NOW).expect("a first run").address.to_ascii_lowercase();
    let mut session = eravon_vault::session::Session::locked(&data);
    session.unlock("48261537").expect("unlocks");
    let node = Node::start();
    let (t, table) = node.wire();
    let judge = hex_of(&Privkey::from_bytes(&JUDGE).expect("a key").address());
    let genesis = entry(0, None, "genesis", r#"{"statement_md":"g"}"#);
    let ruling = entry(1, Some(&genesis), "judgment", &format!(r#"{{"amanah":"0x{0}","subjectRef":{{"kind":"hash","sha256":"0x{0}"}},"verdict_md":"货不对版,退四分之一"}}"#, "a1".repeat(32)));
    for (i, logic) in [k7::FIRST_MAINNET.logic, k7::STANDARD_TABLE.logic].into_iter().enumerate() {
        let case = [0x31 + i as u8; 32];
        let instance = node.case_on(logic, &case);
        let mut seat = vec![word(0x20), topic(&judge)[2..].to_string()];
        seat.extend((0..14).map(|_| word(0)));
        seat.push(word(16 * 32));
        seat.push(word(0));
        node.on(|x| {
            x.statuses.insert(instance.clone(), status_of(&phase(4, 1)));
            x.seats.insert(instance.clone(), seat.concat());
        });
        let nonce = 2 * i as u64;
        anchored(&node, &judge, &instance, &genesis, nonce, HEAD - 40 + nonce);
        anchored(&node, &judge, &instance, &ruling, nonce + 1, HEAD - 39 + nonce);
        let none = String::new;
        let o = Order { id: format!("o{i}"), case_id: hex_of(&case), instance: instance.clone(), buyer_key: me.clone(), buyer_payout: me.clone(), verdict: none(), token: none(), need: none(), open_by: NOW, candidate: 0, expiry: NOW, state: State::Deployed, balance: none(), gap: none(), note: none(), notice: none(), notice_at: 0, deploy_tx: none(), expire_tx: none(), source: none(), opened: 0, extra: Vec::new() };
        order::save(&data, "dispute-test", NOW, &me, &o, &[]).expect("kept");
        let w = Wire { t: &t, table: &table, chain_id: CHAIN, logic: k7::STANDARD_TABLE.logic, registries: &[] };
        let e = eravon_dispute::entries::read(&data, "dispute-test", NOW, &me, &w, &o, 0).expect("read");
        assert!(!eravon_dispute::entries::ruled_unfound(&e), "victim: a party whose case on the last contract was ruled and who is told the ruling cannot be found: {e:?}");
        let row = e.rows.iter().find(|r| r.kind == "judgment").expect("the ruling");
        assert!(row.text.contains("退四分之一") && row.signer.eq_ignore_ascii_case(&judge) && e.undecided.is_none(), "{e:?}");
        let round = eravon_dispute::tick::tick(&data, "dispute-test", NOW, &me, &w, &o, None, false).expect("a round");
        assert!(round.sweep.is_some_and(|x| x.is_err_and(|(n, _)| n == "E_DISPUTE_LOCKED")) && round.entries.is_ok_and(|x| !eravon_dispute::entries::ruled_unfound(&x)), "victim: a judge of an old case whose pay the round no longer pushes out; here only the key is missing");
    }
}
