use eravon_cli::deskops::batch;
use eravon_cli::deskops::web::*;

fn receipt(open_by: u64) -> Vec<u8> {
    let sig = format!("0x{}", format!("{:02x}", open_by % 251).repeat(65));
    let t = format!(r#"{{"buyerKey":"0x00000000000000000000000000000000000000b1","buyerPayout":"0x00000000000000000000000000000000000000b2","candidate":0,"openBy":{open_by},"prev":"0x0000000000000000000000000000000000000000","sig":"{sig}","termsHash":"0x{}","v":"eravon.receipt/1"}}"#, "11".repeat(32));
    eravon_galeed::canon::canonical(&eravon_galeed::canon::read_open(t.as_bytes()).expect("json")).expect("canonical")
}

fn single(open_by: u64) -> String {
    eravon_link::transport::encode_receipt(&receipt(open_by))
}

fn link(r: &str) -> String {
    format!("eravon://receipt?r={r}")
}

#[test]
fn a_link_carries_one_receipt_or_a_batch_and_what_it_does_not_know_is_dropped() {
    let one = receipt_of(&link(&single(1_800_000_000))).expect("one").expect("read");
    assert_eq!((one.receipts.clone(), one.text), (vec![receipt(1_800_000_000)], single(1_800_000_000)));
    let more = format!("eravon://receipt?amount=9&back=aHR0cHM6Ly9iYWQ&r={}&name=x", single(1_800_000_000));
    assert_eq!(receipt_of(&more).expect("one").expect("read").receipts, one.receipts, "victim: a seller shown an amount or sent to a site the link made up");
    let all: Vec<Vec<u8>> = (0..10).map(|i| receipt(1_800_000_000 + i)).collect();
    let ten = link(&batch::encode(&all).expect("a batch"));
    assert!(ten.len() <= LINK_MAX, "ten orders fit in one link: {}", ten.len());
    assert_eq!(receipt_of(&ten).expect("one").expect("read").receipts, all);
    let twice = batch::encode(&[receipt(1_800_000_000), receipt(1_800_000_000)]);
    if let Some(Some(Ok(l))) = twice.map(|t| receipt_of(&link(&t))) {
        assert_eq!(l.receipts.len(), 1, "victim: a seller shown one order twice and its deposit counted twice");
    }
}

#[test]
fn a_link_it_cannot_read_is_refused_by_name() {
    let ok = single(1_800_000_000);
    let long = |k: usize| format!("{}&z={}", link(&ok), "y".repeat(k - link(&ok).len() - 3));
    assert!(receipt_of(&long(4096)).is_some_and(|r| r.is_ok()) && receipt_of(&long(4097)).is_some_and(|r| r.is_err()));
    for bad in [
        "eravon://receipt?".to_string(),
        "eravon://receipt?r=".to_string(),
        format!("{}&r={ok}", link(&ok)),
        link("eravon-receipt:@@"),
        link("eravon-receipts:@@"),
        link(&ok["eravon-receipt:".len()..]),
        link(&ok.replace(':', "%3A")),
        link(&eravon_link::transport::encode_receipt(b"{}")),
        format!("{}&n=\u{5355}", link(&ok)),
    ] {
        assert_eq!(receipt_of(&bad).map(|r| r.map(|l| l.receipts.len())), Some(Err(WHY_FORM)), "{bad}");
        assert_eq!(pasted(&bad).map_err(|e| e.name().to_string()), Err(E_RECEIPT_LINK_FORM.to_string()), "{bad}");
    }
}

#[test]
fn it_is_taken_for_no_other_link_and_no_other_link_for_it() {
    let l = link(&single(1_800_000_000));
    assert!(prove_of(&l).is_none() && login_of(&l).is_none() && consent_of(&l).is_none() && eravon_cli::deskops::orderlink::order_of(&l).is_none());
    for other in ["eravon://open?e=AAAA", "eravon://launch?e=AAAA", "eravon://order?i=0x1&c=1", "eravon://prove?a=1", "eravon://login?n=1", "eravon://consent?c=1", "eravon://receipts?r=x", &single(1_800_000_000)] {
        assert!(receipt_of(other).is_none(), "{other}");
        assert_eq!(pasted(other).expect("as it was"), other);
    }
    assert_eq!(not_web(&l).map_err(|e| e.name().to_string()), Err(E_LINK_IS_RECEIPT.to_string()), "victim: a seller whose link is pasted where a payment link goes, told only that it cannot be read");
    assert_eq!(pasted(&format!(" {l}\n")).expect("the receipt in it"), single(1_800_000_000));
}
