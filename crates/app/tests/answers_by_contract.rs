mod common;

use common::board::{Case, ENDS, SALT, Shop, hex, instance, shop};
use eravon_watch::order::{self, Broadcast, Order, State};

const SENT: &str = "0xabababababababababababababababababababababababababababababababab";
const OPENED: &str = "0xcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";

fn kept(s: &Shop, at: &str, state: State, tx: &str, pending: bool) {
    let blank = String::new;
    let mut o = Order { id: format!("o-{state:?}"), case_id: hex(&SALT), instance: at.into(), buyer_key: common::TO.into(), buyer_payout: common::TO.into(), verdict: common::TO.into(), token: common::TOKEN.into(), need: "1".into(), open_by: ENDS, candidate: 0, expiry: ENDS, state, balance: "0".into(), gap: "1".into(), note: blank(), notice: blank(), notice_at: 0, deploy_tx: blank(), expire_tx: blank(), source: blank(), opened: 0, extra: Vec::new() };
    if pending {
        o.set_pending("init", tx, &Broadcast { nonce: 1, max_fee: "3".into(), priority_fee: "1".into(), gas_limit: 21_000 });
    } else {
        o.deploy_tx = tx.into();
    }
    order::save(s.h.data_s(), "t", 1_758_412_801, &s.h.address, &o, &[]).expect("the order is kept");
    eravon_store::writer::let_go(s.h.data_s());
    assert!(order::all(s.h.data_s(), &s.h.address).expect("the orders read").iter().any(|x| x.id == o.id));
}

#[test]
fn an_answer_says_what_the_contract_says_it_does() {
    let s = shop();
    let me = s.h.address.clone();

    let waiting = common::case_at(9);
    kept(&s, &waiting, State::Ready, SENT, true);
    kept(&s, &instance(), State::Deployed, OPENED, false);
    for verb in ["seller-direct-check", "seller-direct-resend", "seller-direct-give-up"] {
        let r = s.run(verb, &["--endpoint", &s.url, "--tx", SENT]);
        assert_eq!((r.code, r.get("downToken")), (1, "E_V_MISSING".to_string()), "{} {}", r.text, r.err);
        let said = r.get("detail");
        assert!(said.contains(&waiting) && ["seller-order-show", "seller-pending-bump", "seller-pending-void"].iter().all(|v| said.contains(v)), "victim: a seller who holds only a hash and is told there is no such transaction: {verb} {}", r.text);
    }
    let landed = s.run("seller-direct-check", &["--endpoint", &s.url, "--tx", OPENED]).get("detail");
    assert!(landed.contains(&instance()) && landed.contains("seller-order-show") && !landed.contains("pending"), "one already on chain has nothing to raise or end: {landed}");
    let stranger = format!("0x{}", "ef".repeat(32));
    let none = s.run("seller-direct-check", &["--endpoint", &s.url, "--tx", &stranger]);
    assert_eq!((none.code, none.get("detail")), (1, format!("desk 说 E_V_MISSING:{stranger}")), "a hash nothing here knows is answered as before: {}", none.text);

    s.board.lock().unwrap().case = Some(Case { seller: me.clone(), buyer: common::TO.into(), phase: 3 });
    let dir = s.h.root.join("evidence");
    std::fs::create_dir_all(&dir).expect("a folder");
    std::fs::write(dir.join("a.txt"), b"a photograph").expect("a file");
    let (dir, at, case) = (dir.display().to_string(), instance(), hex(&SALT));
    let lodge = |send: &str| s.run("seller-commit", &["--endpoint", &s.url, "--log-index", &s.url, "--instance", &at, "--case", &case, "--manifest-dir", &dir, "--send", send, "--wait", "1"]);
    let kept = || eravon_dispute::outbox::list(s.h.data_s(), &me).expect("the outbox").len();
    let shown = lodge("false");
    assert!(shown.code == 0 && shown.out.member("outbox").is_none() && kept() == 0, "victim: a seller who only looks at the manifest and has a second copy of the originals kept to be sent: {} {}", shown.text, shown.err);
    let sent = lodge("true");
    assert!(sent.out.member("outbox").is_some() && kept() == 1, "sent, it waits to be handed over, once: {} {}", sent.text, sent.err);
}
