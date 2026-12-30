mod common;

use std::cell::RefCell;

use common::{Home, PHRASE, PIN};
use eravon_galeed as k1;
use k1::Value;

const NOW: &str = "1758412800";
const SEPOLIA: u64 = 11_155_111;

fn obj(members: &[(&str, Value)]) -> Value {
    let mut m: Vec<(String, Value)> = members.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect();
    m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    Value::Obj(m)
}

fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}

fn block(h: &Home, chain_id: u64) -> String {
    let ladder = vec![("驳回".to_string(), 0), ("全额退款".to_string(), 10_000)];
    let judges = vec![eravon_goods::resolve::JudgeEl {
        judge: "0x00000000000000000000000000000000000000b1".into(),
        amanah_hash: format!("0x{}", "11".repeat(32)),
        quote: "0x0102".into(),
        source: None,
    }];
    let g = eravon_goods::terms::generate(&eravon_goods::terms::Parts {
        chain_id,
        name: "海报",
        description: "一张 A2 海报",
        delivery_note: "PNG 一份",
        goods_private: false,
        delivery_private: false,
        seller_key: &h.address,
        seller_payout: &h.address,
        seller_fund: &h.address,
        token: "0x00000000000000000000000000000000000000a4",
        amount: "1000",
        t1_secs: 86_400,
        t2_secs: 3_600,
        open_window: 7_200,
        buyer_may_open: false,
        ladder: &ladder,
        judges: &judges,
        guilds: &[],
        nonce: 1,
        expiry: 2_000_000_000,
        series: None,
    });
    let doc = String::from_utf8(g.bytes).expect("utf-8");
    let p = h.root.join("block.json");
    std::fs::write(&p, doc.lines().nth(1).expect("the block line")).expect("a block file");
    p.display().to_string()
}

#[test]
fn a_receipt_pasted_from_the_archive_is_read_on_its_listings_chain() {
    let mut h = Home::bare("paste-chain");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address");
    let terms = h.root.join("terms.md").display().to_string();
    let listing = h.root.join("listing.json").display().to_string();
    let b = block(&h, SEPOLIA);
    let t = h.run(&["seller-terms-build", "--data", h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &h.address, "--block", &b, "--out", &terms], |_| {});
    assert_eq!(t.code, 0, "the terms are built: {}", t.text);
    let l = h.run(&["seller-product-link", "--data", h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &h.address, "--terms", &terms, "--judge-sig", "", "--out", &listing], |_| {});
    assert_eq!(l.code, 0, "the listing is built: {}", l.text);
    let read = eravon_link::listing::listing(&std::fs::read(&listing).expect("the listing")).expect("the listing reads");
    assert_eq!(read.chain_id, SEPOLIA, "the listing is on Sepolia");
    let buyer = "0x00000000000000000000000000000000000000c1";
    let receipt = k1::canon::canonical(&obj(&[
        ("v", text("eravon.receipt/1")),
        ("termsHash", text(&read.terms_hash)),
        ("candidate", Value::Int(0)),
        ("buyerKey", text(buyer)),
        ("buyerPayout", text(buyer)),
        ("openBy", Value::Int(1_758_412_800 + 3_600)),
        ("prev", text(&format!("0x{}", "0".repeat(40)))),
        ("sig", text("")),
    ]))
    .expect("canonical receipt");
    let asked: RefCell<Vec<u64>> = RefCell::new(Vec::new());
    let wire_on = |c: u64| {
        asked.borrow_mut().push(c);
        None
    };
    // SAFETY: this test is the only one in its process; the in-process read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let got = eravon_watch::paste::paste_receipt(h.data_s(), "t", 1_758_412_800, &h.address, &receipt, Some("x"), &wire_on);
    assert_eq!(asked.into_inner(), vec![SEPOLIA], "victim: a seller on two chains whose later-part receipt on the second chain is checked on the first chain: {:?}", got.err());
    let carried = eravon_link::transport::encode_receipt(&receipt);
    assert_eq!(eravon_cli::seller::receipt_chain(h.data_s(), &h.address, &carried, None), Some(SEPOLIA));
    eravon_store::writer::let_go(h.data_s());
    let given = common::node();
    given.set(common::Scene { chain: Some(SEPOLIA), logs: Some("[]".into()), ..common::Scene::default() });
    let r = h.run(&["seller-receipt-paste", "--data", h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &h.address, "--receipt", &carried, "--endpoint", &given.url], |_| {});
    let asked = given.asked("eth_call");
    assert!(asked > 0, "victim: a seller whose own node is down, who names another for the receipt and is answered by the one that is down: {} {}", r.text, r.err);
}
