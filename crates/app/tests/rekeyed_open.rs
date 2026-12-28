mod common;

use common::board::{hex, shop, Shop, ENDS, NOW, THIEF};
use eravon_galeed::{canon, Value};
use eravon_literals::constants as k7;

const BUYER: [u8; 32] = [0x33; 32];
const OPEN_BY: u64 = 1_758_412_800 + 3_600;
const NOT_THE_CASE: &str = "E_A1_CODEHASH";
const JUDGE_NONE: &str = "E_ACT_JUDGE_NONE";

fn sold(s: &Shop, seller: &str) -> (eravon_standard::order::Order, String) {
    let sign = |b: &[u8]| vec![eravon_terms::sig::sign_secp256k1(&THIEF, &eravon_terms::derive::offer_digest_at(&eravon_terms::doc::terms(b).expect("terms"), 0).expect("an offer")).expect("signs").0];
    let v = s.version_as(seller, 1, seller, ENDS, false, &sign);
    let buyer = eravon_terms::sig::sign_secp256k1(&BUYER, &[1; 32]).expect("signs").1.to_ascii_lowercase();
    let o = eravon_cli::shared::order_of(&v.terms, 0, &buyer, &buyer, OPEN_BY, eravon_standard::order::NO_PREV).expect("an order");
    let sig = eravon_terms::sig::sign_secp256k1(&BUYER, &o.derive(1, k7::STANDARD_TABLE.logic).expect("derived").order_digest).expect("signs").0;
    let mut m: Vec<(String, Value)> = [
        ("v", Value::Str("eravon.receipt/1".into())),
        ("termsHash", Value::Str(v.terms_hash.clone())),
        ("candidate", Value::Int(0)),
        ("buyerKey", Value::Str(buyer.clone())),
        ("buyerPayout", Value::Str(buyer.clone())),
        ("openBy", Value::Int(OPEN_BY)),
        ("prev", Value::Str(eravon_standard::order::NO_PREV.into())),
        ("sig", Value::Str(sig.clone())),
    ]
    .map(|(k, v)| (k.to_string(), v))
    .to_vec();
    m.sort_by(|a, b| a.0.cmp(&b.0));
    let at = |n: &str, b: &[u8]| {
        let p = s.h.root.join(n);
        std::fs::write(&p, b).expect("a file");
        p.display().to_string()
    };
    let (receipt, listing, terms) = (at("r.json", &canon::canonical(&Value::Obj(m)).expect("canonical")), at("l.json", &v.listing), at("t.md", &v.terms));
    let p = s.run("seller-receipt-paste", &["--receipt", &receipt, "--id", "o1", "--listing", &listing, "--terms", &terms]);
    assert_eq!(p.code, 0, "the receipt is pasted: {} {}", p.text, p.err);
    (o, sig)
}

#[test]
fn a_seller_who_changed_the_key_opens_with_the_new_one_a_paid_order_whose_contract_is_already_there() {
    let s = shop();
    let me = s.h.address.clone();
    let logic = k7::STANDARD_TABLE.logic;
    let former = eravon_terms::sig::sign_secp256k1(&THIEF, &[1; 32]).expect("signs").1.to_ascii_lowercase();
    eravon_vault::store::change_identity(s.h.data_s(), &me, |t| t.former = vec![former.clone()]).expect("the key changed here");
    eravon_store::writer::let_go(s.h.data_s());
    let (o, sig) = sold(&s, &former);
    let d = o.derive(1, logic).expect("derived");
    let proxy = |l: &str| hex(&eravon_terms::derive::runtime(l));
    let there = |code: Option<String>| {
        let mut b = s.board.lock().unwrap();
        b.codes = vec![(logic.into(), "0x6001".into())];
        b.codes.extend(code.map(|c| (d.instance.clone(), c)));
    };
    {
        let mut b = s.board.lock().unwrap();
        b.current = vec![(former.clone(), me.clone())];
        b.held.push((d.instance.to_ascii_lowercase(), 1000));
    }
    let deploy = || {
        let r = s.on_chain("seller-deploy", &["--id", "o1", "--chain", "1"]);
        format!("{} {}", r.text, r.err)
    };
    there(None);
    let fresh = deploy();
    assert!(fresh.contains(JUDGE_NONE) && !fresh.contains(NOT_THE_CASE), "paid, signed and still to open: what stops it here is the judge this chain has no document of: {fresh}");
    there(Some(proxy(logic)));
    let placed = deploy();
    assert!(placed.contains(JUDGE_NONE) && !placed.contains(NOT_THE_CASE) && !placed.contains("E_A1_"), "victim: a seller whose paid order can no longer be opened once anyone put its contract there first: {placed}");
    there(Some(proxy("0x1111111111111111111111111111111111111111")));
    let foreign = deploy();
    assert!(foreign.contains(NOT_THE_CASE), "another code at the budget's address is not the case: {foreign}");

    there(Some(proxy(logic)));
    let w = eravon_cli::shared::Wire {
        t: eravon_chain::transport::Auto::web_roots().expect("a transport"),
        table: eravon_chain::endpoints::Table::new(1, vec![s.url.clone()]).expect("a table"),
        source: eravon_cli::home::Source::Inline,
        chain_id: 1,
        logic: logic.to_string(),
        registries: Vec::new(),
    };
    let sig_buyer = eravon::hexfmt::decode(&sig).expect("hex");
    let now: u64 = NOW.parse().expect("a time");
    let open = |from: &str| match eravon_cli::seller::open_calls(&eravon_cli::seller::OpenIn { w: &w, logic: &w.logic, o: &o, sig_seller: &[], sig_buyer: &sig_buyer, from, guild: None, now }) {
        Err(eravon_cli::fault::Fault::Precheck { gate, .. }) => gate,
        Err(e) => format!("{} {}", e.name(), e.detail()),
        Ok(_) => String::new(),
    };
    let new = open(&me);
    assert_eq!(new, eravon_standard::precheck::GATE_VERIFIER, "the key in office is past the signatures, the money and the window with no signature of the former one; what stops it here is the verifier this chain has no code of");
    let old = open(&former);
    assert_eq!(old, eravon_standard::precheck::GATE_CALLER, "the key that left the office opens nothing");
    assert!(s.board.lock().unwrap().sent.is_empty());
}
