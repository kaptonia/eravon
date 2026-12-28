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

    set(true);
    let said = round();
    assert_eq!((posts(), s.next_posts().len(), gone()), (1, 1, vec![1]), "victim: a seller who left auto update on and whose products stay on the last contract, or whose old links lead nowhere: {said:?}");
    let next = String::from_utf8(s.next_posts()[0].doc.clone()).expect("utf-8");
    assert!(next.contains(&v1.terms_hash[2..]) && next.contains(&v2.terms_hash[2..]), "from the old listing to the new one: {next}");
    assert!(round().is_none() && posts() == 1, "done once");
}
