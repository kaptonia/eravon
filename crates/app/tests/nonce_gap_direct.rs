mod common;

use common::{node, recorded, Home, Node, Ran, Scene, CHAIN, PIN, TO, TOKEN};

#[test]
fn a_payment_sent_again_with_an_empty_slot_before_it_is_refused_by_name_and_goes_out_once_the_slot_is_filled() {
    for (form, base) in [("the same bytes again", None), ("signed again at a higher fee", Some("0x174876e800"))] {
        let h = Home::new(if base.is_none() { "gap-direct-replay" } else { "gap-direct-raise" });
        let n = node();
        n.set(Scene { refuse: true, pending: Some(1), refused_with: Some("server busy".into()), ..Scene::default() });
        let r = h.send(&n);
        assert_ne!(r.code, 0, "{form}: nobody took it: {}", r.text);
        let first = n.hash(0);
        let kept = recorded(&h.record());
        assert_eq!(kept.iter().map(|(at, _)| *at).collect::<Vec<_>>(), [1], "{form}: signed at the slot after the one the node counted");
        let handed = n.broadcasts();

        n.set(Scene { base, ..Scene::default() });
        let r = h.send(&n);
        assert_eq!((r.code, r.get("reason"), r.get("downToken"), r.get("layer")), (1, "E_V_DOWN".to_string(), "E_NONCE_GAP".to_string(), "S4".to_string()), "{form}; victim: one whose transfer is handed again and again behind an empty slot and never gets into a block: {} {}", r.text, r.err);
        assert!(r.get("detail").contains("序号是 0") && r.get("detail").contains("序号是 1"), "{form}: both slots are named: {}", r.text);
        assert_eq!(n.broadcasts(), handed, "{form}: not a byte handed");
        assert_eq!(recorded(&h.record()), kept, "{form}: what was kept stays as it was");

        n.set(Scene { latest: 1, pending: Some(1), base, ..Scene::default() });
        let r = h.send(&n);
        assert_eq!(n.broadcasts(), handed + 1, "{form}: the slot filled, it goes out: {} {}", r.text, r.err);
        assert_eq!(n.hash(handed) == first, base.is_none(), "{form}");
        assert!(recorded(&h.record()).iter().all(|(at, _)| *at == 1), "{form}: at its own slot");
    }
}

#[test]
fn a_node_that_does_not_give_the_count_does_not_stop_a_payment_sent_again() {
    let h = Home::new("gap-direct-unread");
    let n = node();
    n.set(Scene { refuse: true, pending: Some(1), refused_with: Some("server busy".into()), ..Scene::default() });
    let _ = h.send(&n);
    let handed = n.broadcasts();
    n.set(Scene { pending: None, ..Scene::default() });
    let r = h.send(&n);
    assert_eq!(n.broadcasts(), handed + 1, "no gap is known, so it goes out as before: {} {}", r.text, r.err);
}

#[test]
fn a_resend_by_its_hash_over_an_empty_slot_answers_the_name_the_contract_gives_and_goes_out_once_the_slot_is_filled() {
    let h = Home::new("gap-direct-resend");
    let n = node();
    n.set(Scene { refuse: true, pending: Some(1), refused_with: Some("server busy".into()), ..Scene::default() });
    let _ = h.send(&n);
    let (tx, kept, handed) = (n.hash(0), recorded(&h.record()), n.broadcasts());
    let again = || h.run(&["buyer-direct-resend", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--endpoint", &n.url, "--chain", "31337", "--passcode", PIN, "--tx", &tx, "--wait", "0"], |_| {});
    n.set(Scene::default());
    let r = again();
    assert_eq!((r.code, r.get("reason"), r.get("downToken")), (1, "E_V_DOWN".to_string(), "E_NONCE_GAP".to_string()), "victim: a script that branches on the name the contract gives: {}", r.text);
    assert!(r.get("detail").contains("序号是 0") && r.get("detail").contains("序号是 1"), "{}", r.text);
    assert_eq!((n.broadcasts(), recorded(&h.record())), (handed, kept), "not a byte handed, the record as it was");
    n.set(Scene { latest: 1, pending: Some(1), refuse: true, refused_with: Some("server busy".into()), ..Scene::default() });
    let r = again();
    assert_eq!((n.broadcasts(), r.get("downToken") == "E_NONCE_GAP"), (handed + 1, false), "the slot filled, it is handed again: {} {}", r.text, r.err);
}

fn pay(h: &Home, nodes: [&Node; 2], amount: &str) -> Ran {
    let (a, b) = (nodes[0].url.as_str(), nodes[1].url.as_str());
    h.run(&["buyer-wallet-send", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--endpoint", a, "--endpoint", b, "--chain", "31337", "--to", TO, "--token", TOKEN, "--amount", amount, "--send", "true", "--wait", "0", "--passcode", PIN], |_| {})
}

fn slots(n: &Node) -> Vec<u64> {
    n.raws.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|raw| eravon_chain::nonce::Own::of_raw(raw).expect("signed").nonce).collect()
}

#[test]
fn a_transfer_only_one_node_has_is_not_replaced_by_the_next_and_the_next_sent_again_is_not_taken_for_one_behind_a_gap() {
    let h = Home::new("gap-direct-own");
    let (a, b) = (node(), node());
    let on = |n: &Node, s: Scene| n.set(Scene { chain: Some(CHAIN), ..s });
    [&a, &b].into_iter().for_each(|n| on(n, Scene::default()));
    let first = pay(&h, [&a, &b], "5");
    assert_eq!((first.code, slots(&a)), (0, vec![0]), "{} {}", first.text, first.err);

    on(&a, Scene { pending: Some(1), holds: true, refuse: true, refused_with: Some("server busy".into()), ..Scene::default() });
    on(&b, Scene { refuse: true, refused_with: Some("server busy".into()), ..Scene::default() });
    let second = pay(&h, [&a, &b], "6");
    assert_eq!(slots(&a), [0, 1], "victim: one whose first transfer, held by one node only, is replaced by the next and never arrives: {} {}", second.text, second.err);

    on(&a, Scene { pending: Some(1), holds: true, ..Scene::default() });
    on(&b, Scene::default());
    let again = pay(&h, [&a, &b], "6");
    assert_eq!(slots(&a), [0, 1, 1], "victim: one told a slot is empty while their own first transfer is in it: {} {}", again.text, again.err);
}
