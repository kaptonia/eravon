mod common;
#[path = "seat/buyer.rs"]
mod buyer;

use common::PIN;
use common::board::{ENDS, LATER, node_on, shop};
use buyer::{Buyer, put_out};

const DOWN: &str = "http://127.0.0.1:9";
const TOKEN: &str = "0x00000000000000000000000000000000000000a4";

const KEEP: &str = "ERAVON_TEST_KEEP_ORDER";
const NAME: &str = "an_order_paid_from_this_machine_is_not_paid_again_on_one_node_that_says_it_was_not";

fn keeps(b: &Buyer<'_>, id: &str, sd: &eravon_cli::buyer::Signed) {
    let at = b.h.root.join(id);
    std::fs::create_dir_all(&at).expect("a folder");
    for (name, bytes) in [("pack", sd.pack.as_slice()), ("receipt", &sd.receipt), ("words", [b.h.data_s(), &b.h.address, id, &sd.instance, &sd.case_id].join("\n").as_bytes())] {
        std::fs::write(at.join(name), bytes).expect("written");
    }
    let me = std::env::current_exe().expect("this test binary");
    let out = std::process::Command::new(me).args([NAME, "--exact", "--nocapture"]).env(KEEP, &at).env(eravon_os::HOME_VAR, &b.h.home).output().expect("the child runs");
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

fn keep(at: &std::path::Path) {
    let of = |name: &str| std::fs::read(at.join(name)).expect("written by the parent");
    let words = String::from_utf8(of("words")).expect("utf-8");
    let [data, me, id, instance, case_id] = words.split('\n').collect::<Vec<_>>().try_into().expect("five lines");
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(data.into()), user_home: None });
    app::keybox::unlock(PIN).expect("the buyer's vault opens");
    let now = LATER.parse().expect("a time");
    let sd = eravon_cli::buyer::Signed { instance: instance.into(), case_id: case_id.into(), order_digest: String::new(), sig: String::new(), receipt: of("receipt"), pack: of("pack") };
    let st = eravon_vault::store::open_write(data, "t", now).expect("writable");
    eravon_cli::buyer::keep_order(&st, me, id, &sd, Some(6), now, None, None).expect("signed on this machine");
    drop(st);
    eravon_store::writer::let_go(data);
}

#[test]
fn an_order_paid_from_this_machine_is_not_paid_again_on_one_node_that_says_it_was_not() {
    if let Some(at) = std::env::var_os(KEEP) {
        return keep(at.as_ref());
    }
    let s = shop();
    let (v, link) = put_out(&s, 1, ENDS);
    let b = Buyer::of(&s);
    let other = node_on(&s.board);
    let (one, two, only) = ([s.url.as_str(), DOWN], [s.url.as_str(), other.as_str()], [s.url.as_str()]);
    let (first, waits, fresh) = (b.order(&v, &link, ENDS - 1), b.order(&v, &link, ENDS - 2), b.order(&v, &link, ENDS - 3));
    let pay = |urls: &[&str], at: &str| b.run("buyer-pay", urls, &["--to", at, "--token", TOKEN, "--amount", "1000", "--wait", "1", "--send", "true"]);
    let sent = || s.board.lock().unwrap().sent.len();

    let r = pay(&one, &first.instance);
    assert_eq!((r.code, sent()), (0, 1), "victim: a buyer paying for the first time, held up because one node does not answer: {} {}", r.text, r.err);
    keeps(&b, "first", &first);
    keeps(&b, "fresh", &fresh);
    let r = pay(&one, &first.instance);
    assert_eq!((r.code, r.get("downToken"), sent()), (4, "E_CHAIN_UNREAD".to_string(), 1), "victim: a buyer who runs the payment again and pays twice, one node behind saying nothing was paid: {} {}", r.text, r.err);
    let gate = pay(&one, &fresh.instance).get("downToken");
    assert!(!gate.is_empty() && gate != "E_CHAIN_UNREAD", "an order signed here and never paid goes on to the check of its judge: {gate}");
    for urls in [&two[..], &only[..]] {
        let r = pay(urls, &first.instance);
        assert_eq!(r.get("downToken"), gate, "{urls:?}: said by two nodes, or by the only one, it goes on: {} {}", r.text, r.err);
    }
    s.board.lock().unwrap().held.push((first.instance.clone(), 1000));
    let r = pay(&one, &first.instance);
    assert!(r.code == 1 && r.get("reason") == "E_V_STATE" && r.get("detail").contains("不再付款"), "one node that shows the money there is enough: {} {}", r.text, r.err);
    assert_eq!(sent(), 1, "nothing more was sent");

    s.board.lock().unwrap().lost = true;
    let r = pay(&only, &waits.instance);
    assert_eq!(sent(), 2, "{} {}", r.text, r.err);
    keeps(&b, "waits", &waits);
    {
        let mut on = s.board.lock().unwrap();
        on.lost = false;
        on.sent.pop();
    }
    let r = pay(&one, &waits.instance);
    assert_eq!(r.get("downToken"), gate, "victim: a buyer whose payment is still on its way, and who cannot go on waiting for it with the same command: {} {}", r.text, r.err);
}
