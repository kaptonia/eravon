#![allow(dead_code)]

use crate::common::board::{LATER, Shop, Signed};
use crate::common::{Home, PHRASE, PIN, Ran};

pub struct Buyer<'a> {
    pub h: Home,
    pub key: [u8; 32],
    pub s: &'a Shop,
}

impl Buyer<'_> {
    pub fn of(s: &Shop) -> Buyer<'_> {
        let mut h = Home::bare("one-unpaid");
        let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--phrase", PHRASE], |_| {});
        assert_eq!(made.code, 0, "{} {}", made.text, made.err);
        h.address = made.get("address").to_ascii_lowercase();
        let entropy = eravon_vault::cryptx::entropy_of(PHRASE).expect("the words");
        let key = eravon_vault::cryptx::derive(&entropy, &eravon_vault::family::path(eravon_vault::vault::role_of(eravon_store::vault::Seat::Buyer))).expect("the buyer's key");
        Buyer { h, key, s }
    }

    pub fn run(&self, verb: &str, urls: &[&str], more: &[&str]) -> Ran {
        let mut a = vec![verb, "--data", self.h.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--address", &self.h.address, "--chain", "1", "--log-index", &self.s.url];
        for u in urls {
            a.extend(["--endpoint", u]);
        }
        a.extend(more);
        self.h.run(&a, |_| {})
    }

    pub fn order(&self, v: &Signed, link: &str, open_by: u64) -> eravon_cli::buyer::Signed {
        let p = eravon_link::listing::listing(&v.listing).expect("a listing");
        let link = eravon_link::transport::decode_link(link.as_bytes()).expect("a link").0;
        let me = &self.h.address;
        eravon_cli::buyer::sign_order(&eravon_cli::buyer::SignIn { key: &self.key, buyer: me, payout: me, link: &link, listing: &v.listing, p: &p, candidate: 0, seq: None, open_by, prev: eravon_standard::order::NO_PREV, trade: eravon_standard::chain::Trade::New, attachments: &[] }).expect("an order")
    }

    pub fn import(&self, urls: &[&str], id: &str, sd: &eravon_cli::buyer::Signed) -> Ran {
        let at = self.h.root.join("pack.json");
        std::fs::write(&at, &sd.pack).expect("a pack file");
        self.run("buyer-import", urls, &["--pack", at.to_str().expect("utf-8"), "--id", id])
    }
}

pub fn put_out(s: &Shop, nonce: u64, ends: u64) -> (Signed, String) {
    let sign = |b: &[u8]| eravon_goods::sign::sign_all(&s.signer(), b).expect("signed");
    let v = s.version_as(&s.h.address, nonce, &s.h.address, ends, false, &sign);
    let tx = s.board.lock().unwrap().put(&s.h.address, eravon_terms::doc::terms_hash(&v.terms), v.listing.clone());
    let link = eravon_goods::link::link_of(1, &tx, &v.listing).expect("a link");
    (v, link)
}
