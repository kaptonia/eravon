mod common;

use common::board::{shop, Shop, Signed, ENDS, LATER};
use common::PIN;
use eravon_cli::deskops::buyerpage::{self, Ship};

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
    let sd = eravon_cli::buyer::sign_order(&eravon_cli::buyer::SignIn { key: &key, buyer: &me, payout: &me, link: &link_bytes, listing: &v.listing, p: &listing, candidate: 0, seq: None, open_by: ENDS - 1, prev: eravon_standard::order::NO_PREV, trade: eravon_standard::chain::Trade::New, attachments: &[] }).expect("an order");
    {
        let st = eravon_vault::store::open_write(&data, "t", now).expect("writable");
        let ship = |wanted: bool| Some(Ship::at_payment(&data, &me, wanted));
        for (wanted, auto) in [(ship(false), false), (ship(true), false)] {
            assert_eq!(wanted.map(|s| s.auto), Some(auto), "victim: a buyer who never turned the switch on");
        }
        drop(st);
        eravon_orders::shipto::set_auto(&data, "t", now, &me, true).expect("turned on");
        let st = eravon_vault::store::open_write(&data, "t", now).expect("writable");
        assert_eq!(buyerpage::ship_of(&data, &me, "o1"), None);
        eravon_cli::buyer::keep_order(&st, &me, "o1", &sd, Some(6), now, None, ship(true)).expect("kept");
        assert_eq!(buyerpage::ship_of(&data, &me, "o1"), Some(Ship { wanted: true, auto: true }), "what was said at payment stays with the order");
        buyerpage::keep_ship(&st, &me, "o1", Ship { wanted: false, auto: false }, now).expect("kept again");
        assert_eq!(buyerpage::ship_of(&data, &me, "o1"), Some(Ship { wanted: false, auto: false }));
        assert!(eravon_vault::store::open_read(&data).expect("readable").part(&me, eravon_store::seam::Box_::Packs, "o1", "pack.json").is_ok_and(|b| !b.is_empty()), "the order's own file stands beside it");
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

    eravon_store::writer::let_go(&data);
    let v2 = s.version(2, &s.h.address, ENDS, true);
    {
        let mut b = s.board.lock().unwrap();
        b.held = vec![(sd.instance.clone(), 1000)];
        b.revoked.push(v.terms_hash.clone());
        let tx = b.put(&s.h.address, eravon_terms::doc::terms_hash(&v2.terms), v2.listing.clone());
        let row = eravon_goods::next::Row { from: v.terms_hash.clone(), to: v2.terms_hash.clone(), nonce: 2, tx, hash: common::board::hex(&eravon_galeed::hash::sha256(&v2.listing)) };
        let signer = s.signer();
        let (_, doc) = eravon_goods::goods::relist::next_call(1, &s.h.address, &[row], |d| eravon_goods::sign::sign_next(&signer, d)).expect("the seller's own record");
        b.put(&s.h.address, eravon_goods::next::key(&s.h.address), doc);
    }
    let led = page();
    let said = led.old_held.clone().expect("victim: a buyer led on to the newer version who paid the older one, waits for the case and is told nothing of it");
    assert!(said.former_link && said.full && said.instance.eq_ignore_ascii_case(&sd.instance), "{said:?}");
    assert_eq!(said.said(), app::house::i18n::Key::PlOldPaidFull);
}
