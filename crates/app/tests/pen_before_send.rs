#![cfg(unix)]

mod common;

use common::board::{shop, FIRST_ENDS};

#[test]
fn a_command_that_keeps_something_here_after_it_sends_sends_nothing_while_another_holds_the_home() {
    let s = shop();
    let me = s.h.address.clone();
    let data = s.h.data_s().to_string();
    let v1 = s.version(1, &me, FIRST_ENDS, true);
    s.keep("p1", 1, &v1, FIRST_ENDS);
    let sent = || s.board.lock().unwrap_or_else(|e| e.into_inner()).sent.len();
    let was = sent();
    eravon_store::writer::need_writer(&data, "desktop", 1).expect("held here, as an open window holds it");
    let shut = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_ne!(shut.code, 0, "{}", shut.text);
    assert!(shut.text.contains("E_STORE_LOCKED"), "{}", shut.text);
    assert_eq!(sent(), was, "victim: a seller with the window open whose product goes on the board while nothing here says so: {}", shut.text);
    eravon_store::writer::let_go(&data);
    let open = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(open.code, 0, "let go, the same command goes through: {} {}", open.text, open.err);
    assert!(sent() > was, "and it is sent");
    let again = eravon_goods::goods::relist::versions(&data, &me, "p1").expect("the versions");
    assert!(again.iter().any(|v| v.posted.is_some()), "and kept here");
}
