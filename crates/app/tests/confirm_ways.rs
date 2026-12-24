mod common;

use common::board::{chain, instance, Case, LATER, NOW};
use common::{Home, Ran, PIN};
use eravon_store::{record::Kind, seam::Box_};

const SELLER: &str = "0x00000000000000000000000000000000000000e1";

fn kept(h: &Home) -> Option<(String, String)> {
    let s = eravon_vault::store::open_read(h.data_s()).expect("the store reads");
    let r = s.get(&h.address.to_ascii_lowercase(), Box_::Packs, "p1").expect("the order's file");
    r.field(eravon_orders::table::CONFIRM_HANDED).map(|at| (at.to_string(), r.field("confirmSig").unwrap_or_default().to_string()))
}

#[test]
fn a_confirmation_is_signed_and_kept_as_handed_over_only_when_asked_for_and_only_while_one_is_due() {
    let h = Home::new("confirm-ways");
    // SAFETY: this file has one test, so no other thread reads the environment while it is set.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let me = h.address.to_ascii_lowercase();
    {
        let s = eravon_vault::store::open_write(h.data_s(), "t", NOW.parse().expect("a time")).expect("writable");
        s.put(&me, Kind::OrderFile, "p1", &[("instance".to_string(), instance())], &[], NOW.parse().expect("a time")).expect("the order's file");
    }
    eravon_store::writer::let_go(h.data_s());
    let (url, board) = chain();
    board.lock().unwrap().case = Some(Case { seller: SELLER.into(), buyer: me, phase: 1 });
    let at = instance();
    let confirm = |extra: &[&str]| -> Ran {
        let mut a = vec!["buyer-confirm", "--data", h.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--chain", "1", "--endpoint", &url, "--log-index", &url, "--instance", &at];
        a.extend_from_slice(extra);
        h.run(&a, |_| {})
    };
    for phase in [1, 2] {
        board.lock().unwrap().case.as_mut().expect("the case").phase = phase;
        let look = confirm(&[]);
        assert_eq!(look.code, 0, "{} {}", look.text, look.err);
        assert!(look.out.member("tx").is_some() && look.out.member("bySig").is_none(), "asked for nothing more, only the bytes are answered: {}", look.text);
        assert_eq!(kept(&h), None, "victim: a buyer who only looked at the confirmation (phase {phase}) and may ask for no refund from then on");
    }
    board.lock().unwrap().case.as_mut().expect("the case").phase = 1;
    let early = confirm(&["--hand-over", "true"]);
    assert!(early.code != 0 && early.text.contains("E_V_PRECHECK") && early.text.contains("\"gate\":\"stage\""), "{}", early.text);
    let both = confirm(&["--hand-over", "true", "--send", "true"]);
    assert!(both.code != 0 && both.text.contains("E_V_ARG"), "{}", both.text);
    assert_eq!(kept(&h), None, "victim: a buyer whose seller has not delivered and who is locked out of a refund by a confirmation nobody can submit");
    board.lock().unwrap().case.as_mut().expect("the case").phase = 2;
    let sent = confirm(&["--send", "true", "--wait", "1"]);
    assert!(sent.out.member("txHash").is_some() && sent.out.member("bySig").is_none(), "victim: one whose confirmation went out and is told it did not: {} {}", sent.text, sent.err);
    assert_eq!(kept(&h), None, "sending is not handing over");
    let handed = confirm(&["--hand-over", "true"]);
    let sig = handed.out.member("bySig").and_then(|b| b.member("sig")).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    assert!(handed.code == 0 && !sig.is_empty(), "{} {}", handed.text, handed.err);
    assert_eq!(kept(&h), Some((LATER.to_string(), sig)), "asked for by name, it is signed and kept");
}
