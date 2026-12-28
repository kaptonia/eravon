mod common;

use common::board::{ENDS, node_on, shop};
use common::{Scene, node};

const DOWN: &str = "http://127.0.0.1:9";

#[test]
fn a_product_one_node_alone_says_never_went_out_is_not_posted_again_and_one_two_nodes_say_it_of_is() {
    let s = shop();
    let me = s.h.address.clone();
    let v = s.version(1, &me, ENDS, true);
    s.keep("p1", 1, &v, ENDS);
    let out = || s.board.lock().unwrap().sent.len();
    s.board.lock().unwrap().lost = true;
    let first = s.on_chain("seller-product-post", &["--id", "p1", "--endpoint", DOWN]);
    assert_eq!((first.get("downToken"), out()), ("E_V_UNCONFIRMED".to_string(), 1), "sent, and not seen yet: {} {}", first.text, first.err);

    let elsewhere = |more: &[&str]| {
        for d in std::fs::read_dir(s.h.machine()).expect("the machine folder").flatten().filter(|d| d.file_name().to_string_lossy().starts_with("sent-direct")) {
            std::fs::remove_dir_all(d.path()).expect("what this machine kept of its sends is not on another");
        }
        let mut a = vec!["--id", "p1"];
        a.extend(more);
        s.on_chain("seller-product-post", &a)
    };
    let again = elsewhere(&["--endpoint", DOWN]);
    assert_eq!(out(), 1, "victim: a seller who takes the home up on another machine and pays the posting fee twice, one node down and the other not having seen the first: {} {}", again.text, again.err);
    assert_eq!((again.code, again.get("downToken")), (3, "E_V_UNCONFIRMED".to_string()), "{} {}", again.text, again.err);
    assert!(again.get("detail").contains("没有两处同答") && again.get("detail").contains(":9"), "the node that did not answer is named: {}", again.text);

    let (empty, holding) = (node(), node());
    let scene = |more: Scene| Scene { chain: Some(1), logs: Some("[]".into()), ..more };
    empty.set(scene(Scene::default()));
    holding.set(scene(Scene { holds: true, ..Scene::default() }));
    let held = elsewhere(&["--endpoint", &holding.url]);
    assert_eq!((out(), holding.broadcasts()), (1, 0), "victim: a seller who pays the posting fee twice while the first post waits in one node's pool, the other not having heard of it: {} {}", held.text, held.err);
    assert_eq!((held.code, held.get("downToken")), (3, "E_V_UNCONFIRMED".to_string()), "{} {}", held.text, held.err);

    let bare = scene(Scene { receipt: Some("{\"blockNumber\":\"0x9\",\"gasUsed\":\"0x5208\",\"logs\":[],\"status\":\"0x1\"}".into()), ..Scene::default() });
    empty.set(bare);
    let without = {
        for d in std::fs::read_dir(s.h.machine()).expect("the machine folder").flatten().filter(|d| d.file_name().to_string_lossy().starts_with("sent-direct")) {
            std::fs::remove_dir_all(d.path()).expect("not on another machine");
        }
        s.run("seller-product-post", &["--id", "p1", "--endpoint", &empty.url, "--endpoint", DOWN, "--send", "true", "--wait", "1"])
    };
    assert_eq!((out(), empty.broadcasts()), (1, 0), "victim: a seller who posts again because one node alone gives a receipt without the post in it: {} {}", without.text, without.err);
    assert_eq!((without.code, without.get("downToken")), (3, "E_V_UNCONFIRMED".to_string()), "{} {}", without.text, without.err);

    let other = node_on(&s.board);
    let two = elsewhere(&["--endpoint", &other]);
    assert_eq!(out(), 2, "two nodes that both say it is nowhere: posted again: {} {}", two.text, two.err);
    let one = elsewhere(&[]);
    assert_eq!(out(), 3, "one node alone in the table: its word stands: {} {}", one.text, one.err);

    s.board.lock().unwrap().lost = false;
    let seen = elsewhere(&["--endpoint", DOWN]);
    assert_eq!((seen.code, out()), (0, 3), "one node alone that shows it is enough: {} {}", seen.text, seen.err);
}
