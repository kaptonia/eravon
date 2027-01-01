mod common;
#[path = "common/fragile.rs"]
mod fragile;
#[path = "common/shelf.rs"]
mod shelf;

use common::board::shop;
use eravon_literals::constants::{NETWORK_MAINNET, NETWORK_OP};
use fragile::Act;
use shelf::{drive, has, homes, on_other_chain, up, NOW};

#[test]
fn several_products_go_down_together_each_with_all_its_versions_and_what_did_not_go_is_named_and_stays_picked() {
    let s = shop();
    let down = || s.board.lock().unwrap().revoked.clone();
    let sent = || s.board.lock().unwrap().sent.len();
    homes(&s, &[(&NETWORK_MAINNET, &s.url)]);
    let (a1, a2) = (up(&s, "lamp", 1, 1), up(&s, "lamp", 2, 2));
    let (b, c) = (up(&s, "cup", 1, 3), up(&s, "bowl", 1, 4));

    let g = drive(&s, r#"{"do":"page","to":"goods"},{"do":"goods-pick","on":"true"},{"do":"goods-pick","id":"lamp"},{"do":"goods-search","q":"cup"},{"do":"goods-pick","id":"cup"},{"do":"pd-revoke","ids":"lamp,cup","ask":"true"}"#);
    let sheet = g.member("revokeSends").and_then(|x| x.as_int());
    assert_eq!(has(&g, "picks", ""), ["lamp", "cup"], "victim: a seller who searches for the next one and loses those chosen before: {g:?}");
    assert_eq!((sheet, down().len()), (Some(3), 0), "asked first, nothing sent: {g:?}");
    let before = sent();
    let g = drive(&s, r#"{"do":"page","to":"goods"},{"do":"goods-pick","on":"true"},{"do":"goods-pick","id":"lamp"},{"do":"goods-pick","id":"cup"},{"do":"pd-revoke","ids":"lamp,cup","ask":"true"},{"do":"pd-revoke","ids":"lamp,cup"}"#);
    assert_eq!(sent() - before, 3, "what goes out is what the sheet said: {g:?}");
    let gone = down();
    assert!([&a1, &a2, &b].iter().all(|v| gone.contains(&v.terms_hash)) && !gone.contains(&c.terms_hash), "victim: a seller who took two down and finds a third gone, or an old price still sold: {gone:?}");
    assert!(g.member("picks").is_none() && g.member("took").is_none(), "all done: the choosing ends: {g:?}");

    let op = std::sync::Arc::new(std::sync::Mutex::new(common::board::Board { seller: s.h.address.clone(), broke: true, ..Default::default() }));
    let poor = fragile::node(&op, 10, std::sync::Arc::new(|_, _| Act::Answer));
    homes(&s, &[(&NETWORK_MAINNET, &s.url), (&NETWORK_OP, &poor)]);
    let far = on_other_chain(&s, "far", 10, 9);
    let g = drive(&s, r#"{"do":"page","to":"goods"},{"do":"goods-pick","on":"true"},{"do":"goods-pick","id":"bowl"},{"do":"goods-pick","id":"far"},{"do":"pd-revoke","ids":"bowl,far","ask":"true"},{"do":"pd-revoke","ids":"bowl,far"}"#);
    assert!(down().contains(&c.terms_hash), "victim: a seller whose products stay on sale on one chain because another chain has no ETH: {g:?}");
    assert!(op.lock().unwrap().sent.is_empty() && !op.lock().unwrap().revoked.contains(&far));
    assert_eq!(has(&g, "picks", ""), ["far"], "the one that did not go is still chosen: {g:?}");
    let took: Vec<(String, bool)> = g.member("took").and_then(|x| x.as_arr()).into_iter().flatten().map(|x| (x.member("name").and_then(|n| n.as_str()).unwrap_or_default().to_string(), x.member("refused").is_some())).collect();
    assert!(took.contains(&("bowl".into(), false)) && took.contains(&("far".into(), true)), "victim: a seller who has to open each product to see which went: {g:?}");
    assert!(g.member("said").and_then(|x| x.member("detail")).and_then(|x| x.as_str()).is_some_and(|d| d.contains("far")), "and is told which: {g:?}");
    assert_eq!(eravon_goods::goods::list(s.h.data_s(), &s.h.address, "").expect("the list").into_iter().map(|r| r.as_of(NOW)).filter(|r| !r.revoked).map(|r| r.id).collect::<Vec<_>>(), ["far"]);
}
