use crate::same::{Ask, Got, Key, Refused, Side};
use eravon_standard_abi::trade::Trade;
use eravon_web_core::pay::{self, Wanted};
use eravon_web_core::web::Trouble;
use eravon_web_core::{passcode, safe};

fn said(t: Trouble) -> Refused {
    (t.code, t.detail)
}

fn key(phrase: &str) -> Key {
    let b = safe::buyer_of(&eravon_galeed::words::entropy(phrase).expect("words")).expect("a buyer");
    Key { path: safe::path().expect("a path"), address: b.address, key: *b.key }
}

fn signed(a: &Ask) -> Result<Got, Refused> {
    let w = Wanted {
        link: a.link.clone(),
        listing: a.listing.clone(),
        candidate: a.candidate,
        seq: a.seq,
        payout: a.payout.clone(),
        open_by: a.open_by,
        prev: a.prev.clone(),
        trade: if a.begun { Trade::Begun } else { Trade::New },
        attachments: a.attachments.clone(),
    };
    let s = pay::signed(&a.key, &a.buyer, &w).map_err(said)?;
    let p = eravon_link::listing::listing(&a.listing).expect("a listing");
    let offer = eravon_terms::derive::offer_digest_at(&p.terms, a.candidate).expect("an offer");
    Ok(Got {
        offer_digest: eravon_galeed::hash::hex_encode(&offer),
        order_digest: s.order_digest,
        instance: s.instance,
        case_id: s.case_id,
        sig: s.sig,
        receipt_text: eravon_link::transport::encode_receipt(&s.receipt),
        receipt: s.receipt,
        pack: s.pack,
    })
}

pub const SIDE: Side = Side {
    key,
    signed,
    open_by: |expiry, window, now| pay::open_by(expiry, window, now).map_err(said),
    payout: |typed| pay::payout(typed).map_err(said),
    passcode: |typed| passcode::trouble(typed).map_or("ok", |t| t.as_str()),
};
