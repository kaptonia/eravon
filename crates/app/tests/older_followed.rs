mod common;

use common::board::{hex, led_to, opened, shop, ENDS};
use common::Home;
use eravon_goods::goods::relist;
use eravon_goods::next;

#[test]
fn a_link_to_a_version_on_the_last_contract_leads_on_while_that_version_still_stands() {
    let s = shop();
    let me = s.h.address.clone();
    let (v1, v2) = (s.version_on(eravon_literals::constants::FIRST_MAINNET.logic, 1, &me, ENDS), s.version(2, &me, ENDS, true));
    let old = {
        let mut b = s.board.lock().unwrap();
        let tx = b.put(&me, eravon_terms::doc::terms_hash(&v1.terms), v1.listing.clone());
        eravon_goods::link::link_of(1, &tx, &v1.listing).expect("a link")
    };
    let buyer = Home::new("older-followed");
    let r = opened(&buyer, &s, &old);
    assert_eq!(led_to(&r), "", "nothing newer yet: {}", r.text);
    {
        let mut b = s.board.lock().unwrap();
        let tx = b.put(&me, eravon_terms::doc::terms_hash(&v2.terms), v2.listing.clone());
        let row = next::Row { from: v1.terms_hash.clone(), to: v2.terms_hash.clone(), nonce: 2, tx, hash: hex(&eravon_galeed::hash::sha256(&v2.listing)) };
        let signer = s.signer();
        let (_, doc) = relist::next_call(1, &me, &[row], |d| eravon_goods::sign::sign_next(&signer, d)).expect("the seller's own record");
        b.put(&me, next::key(&me), doc);
    }
    let r = opened(&buyer, &s, &old);
    assert_eq!(led_to(&r), v2.terms_hash, "victim: a buyer holding an old link, refused as an old contract while the seller sells the same goods on the new one: {} {}", r.text, r.err);
}
