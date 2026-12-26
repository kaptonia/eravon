mod common;

use common::*;

const REGISTRY: &str = "0x5da2894fc5260832330305f50f948401b3c904d8";

fn link(chain: u64, a: &str) -> String {
    let back = eravon_terms::form::b64url_encode(b"https://market.example/broker?v=2");
    format!("eravon://consent?c={chain}&a={a}&r=0x{}&b=0x{}&back={back}", "d1".repeat(32), "d2".repeat(32))
}

fn asked(h: &Home, n: &Node, verb: &str, link: &str, more: &[&str]) -> Ran {
    let args = [&[verb, "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--endpoint", &n.url, "--link", link, "--wait", "0", "--passcode", PIN][..], more].concat();
    h.run(&args, |_| {})
}

fn on_mainnet() -> Node {
    let n = node();
    n.set(Scene { chain: Some(1), ..Scene::default() });
    n
}

#[test]
fn a_consent_is_sent_at_the_command_line_from_the_address_the_declaration_names_by_either_seat() {
    for verb in ["buyer-consent-send", "seller-consent-send"] {
        let h = Home::new("consent-verbs");
        let me = h.address.to_ascii_lowercase();
        let l = eravon_cli::deskops::web::consent_of(&link(1, &me)).expect("one").expect("read");
        let n = on_mainnet();
        let r = asked(&h, &n, verb, &link(1, &me), &[]);
        assert_eq!((r.code, n.broadcasts()), (0, 1), "{verb}: {} {}", r.text, r.err);
        let tx = n.hash(0);
        assert_eq!((r.get("from"), r.get("replaces"), r.get("by"), r.get("tx")), (me.clone(), l.replaces.clone(), l.by.clone(), tx.clone()), "{}", r.text);
        assert_eq!((r.get("document"), r.get("word")), (eravon_cli::deskops::consent::document(&l), eravon_cli::deskops::consent::word(&l)));
        assert_eq!(r.get("back"), format!("https://market.example/broker?v=2&eravon_status=consent_sent&eravon_tx={tx}"));
        assert!(r.out.member("chain").is_some());
        let raw = n.raws.lock().expect("the node")[0].clone();
        let data = eravon_cli::deskops::consent::call(&l).expect("a call").data;
        assert!(raw.windows(data.len()).any(|w| w == data), "the agreed call");
        assert!(raw.windows(20).any(|w| eravon::hexfmt::encode(w) == REGISTRY), "to the registry");
        let again = Scene { chain: Some(1), pending: Some(1), holds: true, ..Scene::default() };
        n.set(again);
        let r = asked(&h, &n, verb, &link(1, &me), &[]);
        assert_eq!((r.code, r.get("tx"), n.broadcasts()), (0, tx.clone(), 1), "victim: a broker whose script runs the command twice and pays twice: {} {}", r.text, r.err);
        n.set(Scene { chain: Some(1), pending: Some(1), latest: 1, holds: true, receipt: Some(format!("{{\"blockHash\":\"0x{}\",\"blockNumber\":\"0x40\",\"effectiveGasPrice\":\"0x3b9aca00\",\"gasUsed\":\"0x5208\",\"logs\":[],\"status\":\"0x1\",\"transactionHash\":\"{tx}\",\"transactionIndex\":\"0x0\"}}", "11".repeat(32))), ..Scene::default() });
        let r = asked(&h, &n, verb, &link(1, &me), &[]);
        assert_eq!((r.code, r.get("tx"), n.broadcasts()), (0, tx, 1), "it is on chain: {} {}", r.text, r.err);
    }
}

#[test]
fn a_consent_that_cannot_go_is_refused_by_name_and_nothing_is_handed_over() {
    let h = Home::new("consent-refused");
    let me = h.address.to_ascii_lowercase();
    let none = "0x00000000000000000000000000000000000000ab";
    let same = link(1, &me).replace(&"d2".repeat(32), &"d1".repeat(32));
    let prove = format!("eravon://prove?a={me}&u=me&n=0123456789abcdef&x=1758413400&back={}", eravon_terms::form::b64url_encode(b"https://market.example/p"));
    for (verb, l, more, name) in [
        ("buyer-consent-send", same, &[][..], "E_CONSENT_LINK_FORM"),
        ("buyer-consent-send", prove, &[][..], "E_CONSENT_LINK_FORM"),
        ("buyer-consent-send", link(56, &me), &[][..], "E_CONSENT_CHAIN"),
        ("buyer-consent-send", link(1, none), &[][..], "E_CONSENT_NOT_HELD"),
        ("buyer-consent-send", link(8453, &me), &[][..], "E_CHAIN_NOT_ADDED"),
        ("buyer-consent-send", link(1, &me), &["--chain", "8453"][..], "E_CHAIN_PICK"),
        ("buyer-open", link(1, &me), &[][..], "E_LINK_IS_CONSENT"),
        ("buyer-address-prove", link(1, &me), &[][..], "E_PROVE_LINK_FORM"),
        ("buyer-login-sign", link(1, &me), &[][..], "E_LOGIN_LINK_FORM"),
    ] {
        let n = on_mainnet();
        let web = verb.ends_with("-prove") || verb.ends_with("-sign");
        let r = if web { h.run(&[verb, "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--link", &l, "--passcode", PIN], |_| {}) } else if verb == "buyer-open" { h.run(&[verb, "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--endpoint", &n.url, "--link", &l, "--passcode", PIN], |_| {}) } else { asked(&h, &n, verb, &l, more) };
        assert!(r.code != 0 && r.text.contains(name), "{verb} {l}: {} {}", r.text, r.err);
        assert_eq!(n.broadcasts(), 0, "{name}: nothing handed over");
    }
    let n = on_mainnet();
    n.set(Scene { chain: Some(1), natives: vec![(me.clone(), "\"0x5\"".to_string())], ..Scene::default() });
    let r = asked(&h, &n, "buyer-consent-send", &link(1, &me), &[]);
    assert!(r.code != 0 && r.text.contains("E_V_PRECHECK"), "victim: a broker with no ETH who is told nothing of it: {} {}", r.text, r.err);
    assert_eq!(n.broadcasts(), 0);
}
