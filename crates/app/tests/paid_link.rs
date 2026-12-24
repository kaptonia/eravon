mod common;

use common::board::{shop, Shop, Signed, ENDS, LATER};
use common::PIN;

fn put_out(s: &Shop, nonce: u64) -> (Signed, String) {
    let sign = |b: &[u8]| eravon_goods::sign::sign_all(&s.signer(), b).expect("signed");
    let v = s.version_as(&s.h.address, nonce, &s.h.address, ENDS, false, &sign);
    let tx = s.board.lock().unwrap().put(&s.h.address, eravon_terms::doc::terms_hash(&v.terms), v.listing.clone());
    let link = eravon_goods::link::link_of(1, &tx, &v.listing).expect("a link");
    (v, link)
}

#[test]
fn a_link_opened_again_names_the_order_paid_under_it_and_still_sells_another() {
    let s = shop();
    let (v, link) = put_out(&s, 1);
    let data = s.h.data_s().to_string();
    let now: u64 = LATER.parse().expect("a time");
    let mut open = eravon_vault::session::Session::locked(&data);
    open.unlock(PIN).expect("the vault opens");
    let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Buyer).expect("the buyer's key").to_ascii_lowercase();
    {
        let st = eravon_vault::store::open_write(&data, "t", now).expect("writable");
        let _ = st.init_identity(&me, now);
    }
    eravon_vault::store::change_home(&data, &me, |h| {
        eravon_vault::chains::only(h, eravon_seal::ground::Chain { nodes: vec![s.url.clone()], log_indexes: vec![s.url.clone()], ..eravon_seal::ground::Chain::new(1, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) });
    })
    .expect("the buyer's chain");
    let page = || {
        let mut p = app::house::paylink::PayLink::open("", &data, &me);
        p.open_link(&link, &me, &data, &[], now);
        assert!(matches!(p.verified(), Some(Ok(_))), "the link opens: {:?}", p.verified());
        p
    };
    assert!(page().old_held.is_none(), "nothing bought yet, nothing said");
    let listing = eravon_link::listing::listing(&v.listing).expect("a listing");
    let key = open.own_key(&me, &me).expect("the buyer's key");
    let link_bytes = eravon_link::transport::decode_link(link.as_bytes()).expect("a link").0;
    let sd = eravon_cli::buyer::sign_order(&eravon_cli::buyer::SignIn { key: &key, buyer: &me, payout: &me, link: &link_bytes, listing: &v.listing, p: &listing, candidate: 0, seq: None, open_by: ENDS - 1, prev: eravon_standard::order::NO_PREV, attachments: &[] }).expect("an order");
    {
        let st = eravon_vault::store::open_write(&data, "t", now).expect("writable");
        eravon_cli::buyer::keep_order(&st, &me, "o1", &sd, Some(6), now, None).expect("kept");
    }
    s.board.lock().unwrap().held.push((sd.instance.clone(), 1000));
    let again = page();
    let said = again.old_held.clone();
    assert!(said.is_some(), "victim: a buyer who paid, waits for the seller to open the case, opens the link again and pays a second time");
    let said = said.expect("said");
    assert!(said.instance.eq_ignore_ascii_case(&sd.instance) && said.full && !said.former_link, "named with the way to it: {said:?}");
    assert!(again.again().is_none(), "nothing is left to pay on it");
    s.board.lock().unwrap().held = vec![(sd.instance.clone(), 400)];
    let part = page();
    assert!(part.old_held.is_none() && part.again().is_none_or(|t| t.signed.instance.eq_ignore_ascii_case(&sd.instance)), "one not paid in full is gone on with, not said twice");
}
