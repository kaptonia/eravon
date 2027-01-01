#![allow(dead_code)]

use crate::common::board::{Shop, Signed, ENDS};
use crate::common::PIN;
use eravon_store::record::Kind;
use eravon_store::seam::Box_;

pub const NOW: u64 = 1_758_412_900;

pub fn up(s: &Shop, id: &str, version: u64, nonce: u64) -> Signed {
    let v = s.version(nonce, &s.h.address, ENDS, true);
    s.keep(id, version, &v, ENDS);
    let r = s.on_chain("seller-product-post", &["--id", id]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    eravon_store::writer::let_go(s.h.data_s());
    named(s, id);
    v
}

pub fn named(s: &Shop, id: &str) {
    let w = eravon_vault::store::open_write(s.h.data_s(), "t", NOW).expect("writable");
    let fields = w.get(&s.h.address, Box_::Products, id).expect("the product").fields;
    let draft = eravon_goods::draft::Draft { name: id.into(), ..Default::default() };
    w.put(&s.h.address, Kind::Product, id, &fields, &[(eravon_goods::goods::PART_DRAFT.into(), draft.seal())], NOW).expect("its name");
    drop(w);
    eravon_store::writer::let_go(s.h.data_s());
}

pub fn on_other_chain(s: &Shop, id: &str, chain: u64, nonce: u64) -> String {
    let doc = String::from_utf8(s.version(nonce, &s.h.address, ENDS, false).terms).expect("utf-8").replace("\"chainId\":1,", &format!("\"chainId\":{chain},")).into_bytes();
    let t = eravon_terms::doc::terms(&doc).expect("terms");
    assert_eq!(t.chain_id, chain);
    let hash = eravon_galeed::hash::hex_encode(&t.terms_hash);
    let (tid, me) = (format!("terms-{id}-v1"), &s.h.address);
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let w = eravon_vault::store::open_write(s.h.data_s(), "t", NOW).expect("writable");
    w.put(me, Kind::TermsDocument, &tid, &[f("termsHash", &hash)], &[(eravon_goods::goods::PART_TERMS.into(), doc)], NOW).expect("the terms");
    w.put(me, Kind::Payload, &eravon_goods::goods::listing_id(id, 1), &[f("decimals", "6"), f("expiry", &ENDS.to_string()), f("version", "1"), f("link", "eravon://open?e=x"), f("postedTx", "0x01"), f("postedHash", "0x02")], &[], NOW).expect("the listing");
    let draft = eravon_goods::draft::Draft { name: id.into(), ..Default::default() };
    w.put(me, Kind::Product, id, &[f("draft", "false"), f("version", "1"), f("listed", "true"), f("chainId", &chain.to_string()), f("termsHash", &hash), f("termsId", &tid)], &[(eravon_goods::goods::PART_DRAFT.into(), draft.seal())], NOW).expect("the product");
    drop(w);
    eravon_store::writer::let_go(s.h.data_s());
    hash
}

pub fn homes(s: &Shop, chains: &[(&eravon_literals::constants::Network, &str)]) {
    eravon_vault::store::change_home(s.h.data_s(), &s.h.address, |h| {
        for (i, (net, url)) in chains.iter().enumerate() {
            let c = eravon_seal::ground::Chain { nodes: vec![url.to_string()], log_indexes: vec![url.to_string()], ..eravon_vault::chains::factory(net) };
            if i == 0 { eravon_vault::chains::only(h, c) } else { eravon_vault::chains::put(h, c, eravon_vault::chains::Measured::default()) }
        }
    })
    .expect("the home's chains");
    eravon_store::writer::let_go(s.h.data_s());
}

pub fn drive(s: &Shop, steps: &str) -> eravon::json::Value {
    let v = drive_whole(s, steps);
    v.member("goods").cloned().unwrap_or_else(|| panic!("no products page: {v:?}"))
}

pub fn drive_whole(s: &Shop, steps: &str) -> eravon::json::Value {
    let script = s.h.root.join("steps.json");
    std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}},{steps}]}}"#)).expect("a script");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", s.h.data_s(), "--now", &NOW.to_string(), "--script", script.to_str().expect("utf-8"), "--budget-ms", "30000"])
        .env(eravon_os::HOME_VAR, &s.h.home)
        .output()
        .expect("the window's door runs");
    eravon::json::parse(&o.stdout).unwrap_or_else(|e| panic!("{e:?} {} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

pub fn has(v: &eravon::json::Value, list: &str, key: &str) -> Vec<String> {
    v.member(list).and_then(|x| x.as_arr()).into_iter().flatten().filter_map(|x| if key.is_empty() { x.as_str() } else { x.member(key).and_then(|y| y.as_str()) }).map(str::to_string).collect()
}
