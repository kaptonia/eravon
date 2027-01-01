#[path = "../../eravon-order-form/tests/common/same.rs"]
mod same;

use eravon_cli::fault::Fault;
use eravon_standard::chain::Trade;
use same::{Ask, Got, Key, Refused, Side};

fn said(f: Fault) -> Refused {
    match f {
        Fault::Down { token, why, .. } => (token, why),
        other => (other.name().to_string(), other.detail()),
    }
}

fn key(phrase: &str) -> Key {
    use eravon_vault::derive;
    let path = derive::path_of(derive::ROLE_BUYER, 0).expect("the buyer's path");
    let key = derive::at(&eravon_galeed::words::seed(phrase, "").expect("words"), &path).expect("a key");
    Key { path, address: derive::address(&key).expect("an address"), key }
}

fn signed(a: &Ask) -> Result<Got, Refused> {
    let p = eravon_link::listing::listing(&a.listing).expect("a listing");
    let sd = eravon_cli::buyer::sign_order(&eravon_cli::buyer::SignIn {
        key: &a.key,
        buyer: &a.buyer,
        payout: &a.payout,
        link: &a.link,
        listing: &a.listing,
        p: &p,
        candidate: a.candidate,
        seq: a.seq,
        open_by: a.open_by,
        prev: &a.prev,
        trade: if a.begun { Trade::Begun } else { Trade::New },
        attachments: &a.attachments,
    })
    .map_err(said)?;
    let offer = eravon_terms::derive::offer_digest_at(&p.terms, a.candidate).expect("an offer");
    Ok(Got {
        offer_digest: eravon_cli::answer::hex(&offer),
        order_digest: sd.order_digest,
        instance: sd.instance,
        case_id: sd.case_id,
        sig: sd.sig,
        receipt_text: eravon_link::transport::encode_receipt(&sd.receipt),
        receipt: sd.receipt,
        pack: sd.pack,
    })
}

const SIDE: Side = Side {
    key,
    signed,
    open_by: |expiry, window, now| eravon_cli::shared::open_by_at(expiry, window, now).map_err(said),
    payout: |typed| eravon_vault::payout::accept(typed).map_err(|e| (e.name().to_string(), e.detail())),
    passcode: |typed| eravon_seal::keybox::pin_trouble(typed).map_or("ok", |t| t.as_str()),
};

#[test]
fn the_command_line_signs_what_was_frozen() {
    let file = include_bytes!("../../eravon-order-form/tests/fixtures/orders.json");
    let (count, off) = same::check(file, &SIDE);
    assert!(count > 40, "{count}");
    assert!(off.is_empty(), "victim: a buyer whose order file, receipt or payment address changed under them:\n{}", off.join("\n"));
}
