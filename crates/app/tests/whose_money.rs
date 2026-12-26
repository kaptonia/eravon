#![cfg(unix)]
mod common;

use app::house::i18n::{get, Key, Lang};
use app::house::refusal::line;
use common::{node, Scene};
use eravon_standard::precheck::{self, Priced};
use eravon_terms::u256::U256;

const ME: &str = "0x00000000000000000000000000000000000000c1";

#[test]
fn a_deposit_that_is_missing_is_said_as_the_sellers_and_ones_own_balance_as_ones_own() {
    let n = node();
    n.set(Scene { chain: Some(1), call: Some("0".repeat(64)), logs: Some("[]".into()), ..Scene::default() });
    let t = eravon_cli::home::transport(None, None, false).expect("a transport");
    let table = eravon_chain::endpoints::Table::new(1, vec![n.url.clone()]).expect("a table");
    let pack = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/packs/p001_ok.json")).expect("a pack");
    let read = eravon_link::pack::pack(&pack).expect("the pack reads");
    let (listing, candidate) = (read.listing, read.receipt.candidate);
    let o = eravon_cli::shared::order_of(listing.terms_text.as_bytes(), candidate, ME, ME, 1, eravon_standard::order::NO_PREV).expect("an order");
    let fund = o.offer.seller_fund.to_ascii_lowercase();
    let priced = |unbound: bool| Priced { premium: U256::from_u64(100), lf: U256::from_u64(200), deposit: U256::from_u64(300), fund_unbound: unbound };
    let refused = |f: eravon_standard::fault::Fault| {
        let r = eravon_cands::act::Refused::from(f);
        (r.gate, r.name, r.why)
    };
    let short = refused(precheck::deposit(&t, &table, &o, &listing.logic, &priced(false)).expect_err("nothing on the vault"));
    let unbound = refused(precheck::deposit(&t, &table, &o, &listing.logic, &priced(true)).expect_err("no vault"));
    let unapproved = refused(precheck::allowed(&t, &table, &o.offer.token, &fund, &listing.logic, &U256::from_u64(300).to_be()).expect_err("nothing approved"));
    assert_eq!((short.0, unbound.0, unapproved.0), (precheck::GATE_FUNDS, precheck::GATE_BOND, precheck::GATE_ALLOWANCE));
    for lang in [Lang::Zh, Lang::En] {
        let theirs = get(lang, Key::OrdersStateDepositShort).0;
        for (gate, name, why) in [&short, &unbound, &unapproved] {
            let said = line(lang, name, why);
            assert!(said.starts_with(&theirs), "victim: a buyer paying for ten whose batch stops at the ninth with a balance said to be short, who tops up their own while it is the seller's deposit: {gate}: {said}");
            let wrapped = eravon_cli::fault::Fault::Down { layer: "S4", token: name.clone(), why: why.clone() };
            assert_eq!(line(lang, wrapped.name(), &wrapped.detail()), said, "the same where the opening is what failed: {gate}");
        }
        let said = line(lang, &short.1, &short.2);
        assert!(said.contains(&format!("{}…{}", &fund[..6], &fund[fund.len() - 4..])) && !said.contains(precheck::GATE_FUNDS), "the vault that is short is named by its address: {said}");
        let mine: eravon_cli::fault::Fault = precheck::funds(&t, &table, &o.offer.token, ME, &U256::from_u64(300).to_be()).expect_err("nothing on hand").into();
        assert_eq!(line(lang, mine.name(), &mine.detail()), get(lang, Key::ErrGateFunds).0, "a send from one's own wallet still speaks of one's own balance");
    }
}
