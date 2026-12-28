mod common;

use common::{Home, Node, PHRASE, PIN, Ran, Reply, Scene, case_at, node, ok};
use eravon_standard::{call, sol};

const DOWN: &str = "http://127.0.0.1:9";
const AT: u64 = 1_758_412_800;
const COIN: &str = "0x00000000000000000000000000000000000000a4";

fn word(n: u64) -> String {
    format!("{n:064x}")
}

fn addr(a: &str) -> String {
    format!("{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
}

fn asks(d: &[u8]) -> String {
    eravon::hexfmt::encode(&d[..4])[2..].to_string()
}

fn seat(me: &str, state: u64) -> Reply {
    let mut s = vec![word(0x20), addr(me), word(0), word(0), word(0), word(1), word(AT + 1_000_000), word(1), word(state), word(0), word(0), word(0), addr(COIN), word(1_000), word(0), word(0)];
    s.extend([word(16 * 32), word(5)]);
    s.extend((0..5).map(|_| addr(me)));
    ok(&format!("\"0x{}\"", s.concat()))
}

fn says(n: &Node, me: &str, phase: u64, seat: Reply) {
    let status: String = [word(phase), word(1)].into_iter().chain((2..16).map(|_| word(0))).collect();
    let of = |f: sol::Fun| asks(&f.selector());
    let split = asks(&eravon_terms::derive::keccak(sol::src_abi::ERAVON_VERIFIER_SPLIT.as_bytes()));
    let said = vec![
        (asks(&call::view(sol::STATUS).expect("status")), ok(&format!("\"0x{status}\""))),
        (asks(&call::seat_of(&[0xab; 32], 0).expect("seatOf")), seat),
        (split, ok(&format!("\"0x{}\"", [word(1_000), word(0), word(0), word(0), word(0), word(6 * 32), word(5), word(5 * 32), word(6 * 32), word(0), word(0), word(0), word(0)].concat()))),
        (of(sol::ERC20_BALANCE_OF), ok(&format!("\"0x{}\"", word(0)))),
        (of(sol::SUCCESSION_CURRENT), ok(&format!("\"0x{}\"", addr(me)))),
    ];
    let code = eravon::hexfmt::encode(&eravon_terms::derive::runtime(eravon_literals::constants::STANDARD_TABLE.logic));
    n.set(Scene { chain: Some(1), time: Some(AT), logs: Some("[]".into()), codes: vec![case_at(0xab)], code: Some(code), said, ..Scene::default() });
}

fn offer(h: &Home, urls: &[&str]) -> Ran {
    let (instance, case) = (case_at(0xab), format!("0x{}", "ab".repeat(32)));
    let mut a = vec!["seller-settle-offer", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--address", &h.address, "--chain", "1", "--instance", &instance, "--case", &case, "--buyer-bps", "10000", "--expiry", "2000000000", "--send", "true", "--wait", "0"];
    for u in urls {
        a.extend(["--endpoint", u]);
    }
    h.run(&a, |_| {})
}

#[test]
fn a_whole_settlement_is_not_signed_while_it_cannot_be_read_whether_the_refund_is_open() {
    let mut h = Home::bare("one-unrefundable");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    let me = h.address.clone();
    let (a, b) = (node(), node());
    let out = || a.broadcasts() + b.broadcasts();
    let unsaid = || common::error(200, "{\"code\":-32603,\"message\":\"internal error\"}");
    for (tag, urls) in [("one node, the other silent", vec![a.url.as_str(), DOWN]), ("two nodes", vec![a.url.as_str(), b.url.as_str()]), ("the only node", vec![a.url.as_str()])] {
        for n in [&a, &b] {
            says(n, &me, 1, unsaid());
        }
        let r = offer(&h, &urls);
        assert_eq!((r.code, out()), (4, 0), "{tag}; victim: a seller giving everything back while the nodes stumble, who signs and posts a settlement that also pays the judge, where the refund was open: {} {}", r.text, r.err);
        assert!(r.get("downToken").starts_with("E_CHAIN_"), "{tag}: the read that failed is named: {}", r.text);
        for n in [&a, &b] {
            says(n, &me, 1, seat(&me, 0));
        }
        let r = offer(&h, &urls);
        assert_eq!((r.get("downToken"), out()), ("E_DISPUTE_FULL_REFUND".to_string(), 0), "{tag}: the refund is open: {} {}", r.text, r.err);
    }
    for (tag, urls) in [("two nodes", vec![a.url.as_str(), b.url.as_str()]), ("the only node", vec![a.url.as_str()])] {
        for n in [&a, &b] {
            says(n, &me, 3, seat(&me, 1));
        }
        let before = out();
        let r = offer(&h, &urls);
        assert!(out() > before, "{tag}: inside the ruling window no refund is taken, so the settlement goes out: {} {}", r.text, r.err);
    }
}
