use eravon_cli::deskops::back::{E_BACK_HOST, E_BACK_SCHEME};
use eravon_cli::deskops::consent as c;
use eravon_cli::deskops::web::*;

const ME: &str = "0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a";

fn b64(s: &str) -> String {
    eravon_terms::form::b64url_encode(s.as_bytes())
}

fn id(b: &str) -> String {
    format!("0x{}", b.repeat(32))
}

fn link(chain: &str, a: &str, r: &str, b: &str, back: &str) -> String {
    format!("eravon://consent?c={chain}&a={a}&r={r}&b={b}&back={back}")
}

fn good() -> String {
    link("1", ME, &id("d1"), &id("d2"), &b64("https://market.example/broker?v=2#split"))
}

#[test]
fn the_document_its_hash_and_the_call_are_the_agreed_bytes() {
    let l = consent_of(&good()).expect("a consent link").expect("read");
    let doc = c::document(&l);
    assert_eq!(doc, format!(r#"{{"act":"consent","by":"{}","kind":"galeed.payout/1","replaces":"{}"}}"#, id("d2"), id("d1")));
    assert_eq!(doc.len(), 196);
    assert_eq!(c::word(&l), "0xbafaa922c537c77b38e4222e79629fce6b58767048e5257312982c31a72dcd6a");
    let call = c::call(&l).expect("a call");
    assert_eq!(call.to, "0x5da2894fc5260832330305f50f948401b3c904d8");
    assert_eq!(call.hex(), "0x7fd28346000000000000000000000000000000000000000000000000000000000000002000000000000000000000000000000000000000000000000000000000000000c47b22616374223a22636f6e73656e74222c226279223a22307864326432643264326432643264326432643264326432643264326432643264326432643264326432643264326432643264326432643264326432643264326432222c226b696e64223a2267616c6565642e7061796f75742f31222c227265706c61636573223a22307864316431643164316431643164316431643164316431643164316431643164316431643164316431643164316431643164316431643164316431643164316431227d00000000000000000000000000000000000000000000000000000000");
}

#[test]
fn the_registry_is_this_program_s_own_on_every_chain_it_stands_on_and_no_other_chain_is_taken() {
    for chain in [1, 10, 8453, 11_155_111] {
        assert_eq!(c::registry(chain), Some("0x5da2894fc5260832330305f50f948401b3c904d8"), "chain {chain}");
    }
    let l = consent_of(&link("56", ME, &id("d1"), &id("d2"), &b64("https://market.example/"))).expect("one").expect("its form is read");
    assert_eq!(c::call(&l).map_err(|e| (e.name().to_string(), e.detail())), Err((c::E_CONSENT_CHAIN.to_string(), "56".to_string())));
}

#[test]
fn a_consent_link_reads_in_any_order_and_any_form_it_cannot_read_is_refused() {
    let back = b64("https://market.example/broker?v=2#split");
    let l = consent_of(&good()).expect("one").expect("read");
    assert_eq!((l.chain, l.address.as_str(), l.site.as_str()), (1, ME, "market.example"));
    let turned = format!("eravon://consent?to=0xbad&data=0xbad&value=9&back={back}&b={}&r={}&a={}&c=1", id("d2"), id("d1"), ME.to_ascii_uppercase().replacen("0X", "0x", 1));
    assert_eq!(consent_of(&turned), Some(Ok(l.clone())), "a part it does not know is dropped: a website names no contract, no data and no amount");
    let tx = format!("0x{}", "AB".repeat(32));
    assert_eq!(consent_back(&l, &tx), format!("https://market.example/broker?v=2&eravon_status=consent_sent&eravon_tx=0x{}#split", "ab".repeat(32)));
    assert_eq!(consent_dropped(&l), "https://market.example/broker?v=2&eravon_status=consent_cancelled#split");
    let ok = good();
    let long = |k: usize| format!("{ok}&z={}", "y".repeat(k - ok.len() - 3));
    assert!(consent_of(&long(4096)).is_some_and(|r| r.is_ok()) && consent_of(&long(4097)) == Some(Err(WHY_FORM)));
    let (r, b) = (id("d1"), id("d2"));
    let mut bad = vec![
        link("", ME, &r, &b, &back),
        link("01", ME, &r, &b, &back),
        link("0x1", ME, &r, &b, &back),
        link("-1", ME, &r, &b, &back),
        link("1234567890123", ME, &r, &b, &back),
        link("1", &ME[..41], &r, &b, &back),
        link("1", &ME[2..], &r, &b, &back),
        link("1", ME, &r[..65], &b, &back),
        link("1", ME, &r[2..], &b, &back),
        link("1", ME, &id("D1"), &b, &back),
        link("1", ME, &r, &id("dg"), &back),
        link("1", ME, &r, &r, &back),
        link("1", ME, &r, &b, "a+b/"),
        format!("{ok}&x=同"),
    ];
    let parts = [("c", "1".to_string()), ("a", ME.to_string()), ("r", r.clone()), ("b", b.clone()), ("back", back.clone())];
    for (i, (k, v)) in parts.iter().enumerate() {
        bad.push(format!("eravon://consent?{}", parts.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, (k, v))| format!("{k}={v}")).collect::<Vec<_>>().join("&")));
        bad.push(format!("{ok}&{k}={v}"));
    }
    for t in &bad {
        assert_eq!(consent_of(t), Some(Err(WHY_FORM)), "victim: a broker asked to consent to something the site did not mean: {t:?}");
    }
    for (url, why) in [("https://market.example:8443/p", WHY_PORT), ("http://market.example/p", E_BACK_SCHEME), ("com.example.shop://p", E_BACK_SCHEME), ("https://localhost/p", E_BACK_HOST), ("", eravon_cli::deskops::back::E_BACK_CHARS)] {
        assert_eq!(consent_of(&link("1", ME, &r, &b, &b64(url))), Some(Err(why)), "{url}");
    }
}

#[test]
fn no_other_link_is_taken_for_a_consent_and_no_consent_for_another() {
    let ok = good();
    for other in ["eravon://open?e=AAAA", "eravon://order?i=1&c=1", "eravon://launch?e=AAAA", "eravon://prove?a=1", "eravon://login?n=1", "eravon://consents?c=1"] {
        assert_eq!(consent_of(other), None, "{other}");
    }
    assert!(prove_of(&ok).is_none() && login_of(&ok).is_none() && eravon_cli::deskops::orderlink::order_of(&ok).is_none());
    assert_eq!(not_web(&ok).map_err(|e| e.name().to_string()), Err(E_LINK_IS_CONSENT.to_string()), "victim: a broker whose link is pasted where a payment link goes, told only that it cannot be read");
}
