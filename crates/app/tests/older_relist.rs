mod common;

use app::house::orders::Key;
use app::house::seller::{relist, Field};
use common::board::{shop, ENDS};
use common::PIN;
use eravon_goods::goods::relist as versions;

const NOW: u64 = 1_758_412_900;

#[test]
fn with_auto_update_on_the_round_moves_a_product_off_the_last_contract_by_itself_and_with_it_off_only_says_so() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    eravon_vault::store::change_home(&data, &me, |h| {
        eravon_vault::chains::only(h, eravon_seal::ground::Chain { nodes: vec![s.url.clone()], log_indexes: vec![s.url.clone()], ..eravon_seal::ground::Chain::new(1, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) });
    })
    .expect("the chain");
    eravon_store::writer::let_go(&data);
    let old = eravon_literals::constants::FIRST_MAINNET.logic;
    let (v1, v2) = (s.version_on(old, 1, &me, ENDS), s.version(2, &me, ENDS, true));
    s.keep("p1", 1, &v1, ENDS);
    let post = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(post.code, 0, "{} {}", post.text, post.err);
    s.keep("p1", 2, &v2, ENDS);
    eravon_store::writer::let_go(&data);
    let set = |on: bool| {
        eravon_goods::opening::set_auto_relist(&data, "t", &me, NOW, "p1", Some(on)).expect("the switch");
        eravon_store::writer::let_go(&data);
    };
    let mut open = eravon_vault::session::Session::locked(&data);
    open.unlock(PIN).expect("the vault opens");
    let round = || relist::period(&data, &me, NOW, &Field { registries: Vec::new(), home: String::new() }, &eravon_goods::sign::Signer::of(Some(&open), &me), &Key::of(&open, &me), false);
    let posts = || s.board.lock().unwrap().posts.iter().filter(|p| p.doc == v2.listing).count();
    let gone = || versions::versions(&data, &me, "p1").expect("the versions").into_iter().filter(|v| v.revoked).map(|v| v.version).collect::<Vec<_>>();

    set(false);
    assert!(round().is_none() && posts() == 0 && s.next_posts().is_empty() && gone().is_empty(), "off: nothing is sent for the seller");
    let waiting = eravon_cli::deskops::relist::items(&data, &me).expect("the list");
    assert!(waiting.iter().any(|i| i.id == "p1" && i.owes()), "off: it is listed as one to update: {waiting:?}");

    let nodes = |url: &str| {
        eravon_vault::store::change_home(&data, &me, |h| {
            eravon_vault::chains::only(h, eravon_seal::ground::Chain { nodes: vec![url.to_string()], log_indexes: vec![url.to_string()], ..eravon_seal::ground::Chain::new(1, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) });
        })
        .expect("the chain");
        eravon_store::writer::let_go(&data);
    };
    let behind = || app::house::seller::Goods::local(&data, &me, 0).unrenewed;
    set(true);
    nodes("http://127.0.0.1:9");
    for _ in 0..2 {
        assert!(round().is_none() && posts() == 0, "victim: a seller shown the same red notice at every round");
        assert_eq!(behind().iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["p1"], "the product carries it");
    }
    nodes(&s.url);
    let said = round();
    assert!(behind().is_empty(), "updated, it says nothing more");
    assert_eq!((posts(), s.next_posts().len(), gone()), (1, 1, vec![1]), "victim: a seller who left auto update on and whose products stay on the last contract, or whose old links lead nowhere: {said:?}");
    let next = String::from_utf8(s.next_posts()[0].doc.clone()).expect("utf-8");
    assert!(next.contains(&v1.terms_hash[2..]) && next.contains(&v2.terms_hash[2..]), "from the old listing to the new one: {next}");
    assert!(round().is_none() && posts() == 1, "done once");

    use eravon_cli::deskops::relist as rl;
    let signed = eravon_goods::goods::terms_of(&data, &me, "p1").expect("read").expect("signed");
    let t = eravon_terms::doc::terms(&signed).expect("terms");
    let other = format!("0x{}", "0d".repeat(20));
    let moved = |fund: &str, payout: &str| rl::moved_if(&data, &me, Some(fund), Some(payout));
    assert!(moved(&t.seller_fund.to_uppercase().replacen("0X", "0x", 1), &t.seller_payout).is_empty() && moved("", "").is_empty(), "nothing changes for what is on sale: no question is asked");
    let one = vec![(1, "p1".to_string())];
    assert_eq!((moved(&other, &t.seller_payout), moved(&t.seller_fund, &other)), (one.clone(), one.clone()), "victim: a seller who turns a switch, not told that every product goes up again at their cost");
    let live = || true;
    let key = Key::of(&open, &me);
    let gas = rl::gas_ahead(&data, &me, &one, &relist::HouseChains { data: &data, addr: &me, key: &key, live: &live });
    assert_eq!(gas.iter().map(|g| (g.chain, g.posts, g.revokes, g.next)).collect::<Vec<_>>(), [(1, 1, 1, true)], "what the round then sends: the listing, the old one taken down, the successor record");
    set(false);
    assert!(moved(&other, &other).is_empty(), "a product that does not relist itself costs nothing by the switch");
}
