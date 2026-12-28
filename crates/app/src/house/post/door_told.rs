use super::bench::PIN;
use super::bench_live::FLAG;
use super::door_live::{alone, flag, word, Door, PAY};
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::task::Kind;
use eravon::json::Value;
use eravon_store::vault::Seat;

fn name(test: &str) -> String {
    format!("house::post::door_told::{test}")
}

impl Door {
    fn unlock(&mut self) {
        let pin = crate::secret::Secret::of(PIN);
        assert_eq!(crate::action::apply_settled(&mut self.sh, crate::action::Action::Unlock { pin }), crate::action::Applied::Unlocked);
        self.sh.after_unlock();
        self.until("the door opens again", |sh| sh.door.is_some());
        self.ready_to_send();
    }

    fn tx(&self, n: usize) -> String {
        self.d.chain.on(|t| t.commits[n].0.clone())
    }

    fn landed(&mut self) {
        self.until("the payment's own work ends, and the lock that waited for it is done", |sh| !sh.tasks.in_flight(Kind::WalletSend) && !sh.lock_waits());
    }

    fn cut_in_flight(&mut self, wait: &str) -> String {
        self.ready_to_send();
        self.d.chain.hold();
        let n = self.d.chain.sent();
        let pay: Vec<(&str, &str)> = PAY.into_iter().chain([("wait", wait)]).collect();
        let told = self.put("wallet-send", &pay);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while self.d.chain.sent() == n && !told.done() && std::time::Instant::now() < end {
            self.frame();
        }
        if told.done() {
            panic!("answered before it left: {:?}", self.answered(told));
        }
        self.lock();
        let v = self.answered(told);
        let tx = self.tx(n);
        assert_eq!(word(&v, "downToken"), "E_OUTCOME_LOST", "{v:?}");
        assert!(word(&v, "detail").contains(&tx), "victim: an agent told to look for a payment and not told which: {v:?}");
        tx
    }

    fn settled(&mut self, tx: &str) -> Option<Value> {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let row = self.listed(tx)?;
            if !word(&row, "status").is_empty() || std::time::Instant::now() > end {
                return Some(row);
            }
            self.quiet();
        }
    }

    fn listed(&mut self, tx: &str) -> Option<Value> {
        let v = self.ask("wallet-tx", &[]);
        assert!(v.member("txs").is_some(), "the list is read: {v:?}");
        v.member("txs").and_then(|t| t.as_arr()).into_iter().flatten().find(|t| word(t, "hash") == tx).cloned()
    }
}

#[test]
fn a_payment_cut_off_by_a_lock_is_listed_and_run_again_is_the_same_one() {
    if !alone(&name("a_payment_cut_off_by_a_lock_is_listed_and_run_again_is_the_same_one"), FLAG) {
        return;
    }
    let mut s = Door::open("told-lock", Seat::Buyer);
    let tx = s.cut_in_flight("60");
    s.d.chain.mine();
    s.landed();
    s.unlock();
    let row = s.settled(&tx).expect("victim: an agent told to look at wallet-tx that finds nothing there, and pays again");
    assert_eq!((word(&row, "kind").as_str(), word(&row, "amount").as_str(), word(&row, "status").as_str()), ("send", "5", "1"), "{row:?}");
    assert!(!eravon_cli::deskops::underway::holds(&tx), "it is among the wallet's own records now");
    let v = s.ask("wallet-send", &PAY);
    assert!(flag(&v, "ok") == Some(true) && format!("{v:?}").contains(&tx), "it is answered with the one that left: {v:?}");
    assert_eq!(s.d.chain.sent(), 1, "victim: a person whose agent ran the same payment again and paid twice");
    let v = s.ask("wallet-send", &PAY);
    assert_eq!((flag(&v, "ok"), s.d.chain.sent()), (Some(true), 2), "victim: a person who means to pay the same amount again and never does: {v:?}");
    assert!(format!("{v:?}").contains(&s.tx(1)), "{v:?}");
}

#[test]
fn a_payment_still_on_its_way_after_the_lock_is_listed_as_not_seen_yet() {
    if !alone(&name("a_payment_still_on_its_way_after_the_lock_is_listed_as_not_seen_yet"), FLAG) {
        return;
    }
    let mut s = Door::open("told-way", Seat::Buyer);
    let tx = s.cut_in_flight("3");
    s.unlock();
    assert!(eravon_wallet::tx::list(&s.d.b.data, &s.d.b.me).expect("the list").iter().any(|t| t.hash == tx && t.status.is_empty()), "while its receipt is still waited for");
    let row = s.listed(&tx).expect("victim: a person who opens the wallet right after a cut payment and sees nothing left");
    assert_eq!((word(&row, "amount").as_str(), word(&row, "status").as_str()), ("5", ""), "{row:?}");
    let seen = s.sh.desk.sh.wallet.as_ref().and_then(|w| w.txs.as_ref()).and_then(|t| t.as_ref().ok()).is_some_and(|t| t.iter().any(|t| t.hash == tx));
    assert!(seen, "the window's own list has it too");
}

#[test]
fn a_person_paying_the_same_in_the_window_after_a_cut_one_pays() {
    if !alone(&name("a_person_paying_the_same_in_the_window_after_a_cut_one_pays"), FLAG) {
        return;
    }
    eravon_cli::home::in_the_window();
    let mut s = Door::open("told-window", Seat::Buyer);
    s.cut_in_flight("60");
    s.d.chain.mine();
    s.landed();
    s.unlock();
    let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::Page, &[("to", "wallet")]));
    s.quiet();
    let args: Vec<(&str, &str)> = PAY.iter().filter(|(k, _)| *k != "send").map(|(k, v)| if *k == "amount" { (*k, "0.000000000000000005") } else { (*k, *v) }).collect();
    let said = crate::house::exec::run(&mut s.sh, &Act::with(Step::WlSend, &args));
    s.until("the person's own payment leaves", |sh| !sh.tasks.in_flight(Kind::WalletSend));
    assert_eq!(s.d.chain.sent(), 2, "victim: a person who pays in the window and is shown an earlier payment instead: {said:?} {:?}", s.sh.desk.sh.wallet.as_ref().map(|w| &w.said));
}

#[test]
fn an_order_step_cut_off_is_listed_though_it_keeps_no_wallet_record() {
    if !alone(&name("an_order_step_cut_off_is_listed_though_it_keeps_no_wallet_record"), FLAG) {
        return;
    }
    use eravon_cli::deskops::underway;
    let s = Door::open("told-order", Seat::Buyer);
    let me = s.d.b.me.clone();
    let hash = format!("0x{:064x}", 7);
    let call = eravon_standard::call::Action::Commit { case_id: [1; 32], manifest: [2; 32] }.call(super::bench::case_at()).expect("a call");
    underway::note(1, &me, &call.to, &call.data, "0", None, 0, &hash).expect("nobody asked");
    assert!(!underway::holds(&hash), "a person's own step in the window is kept as before");
    let asker = std::sync::Arc::new(underway::Asker::default());
    underway::under(Some(asker.clone()), || underway::note(1, &me, &call.to, &call.data, "0", None, 0, &hash)).expect("noted");
    assert_eq!(asker.last().as_deref(), Some(hash.as_str()));
    let kinds = || eravon_wallet::tx::list(&s.d.b.data, &me).expect("the list").into_iter().filter(|t| t.hash == hash).map(|t| (t.kind.clone(), t.order.clone(), t.lost())).collect::<Vec<_>>();
    assert_eq!(kinds(), vec![("commit".to_string(), super::bench::case_at().to_ascii_lowercase(), false)], "victim: an agent told to look at wallet-tx for an order step that wallet-tx never lists");
    let again = format!("0x{:064x}", 8);
    underway::note(1, &me, &call.to, &call.data, "0", None, 0, &again).expect("sent again at a higher fee");
    assert!(underway::holds(&again) && !underway::holds(&hash), "victim: a person shown one step as two, one of them waiting for ever");
}

#[test]
fn a_read_asked_of_the_desktop_with_nodes_or_a_proxy_of_its_own_is_refused_and_told_the_way() {
    if !alone(&name("a_read_asked_of_the_desktop_with_nodes_or_a_proxy_of_its_own_is_refused_and_told_the_way"), FLAG) {
        return;
    }
    let mut s = Door::open("told-nodes", Seat::Buyer);
    let case = super::bench::case_at();
    for (verb, own) in [("note-list", None), ("wallet-tx", None), ("wallet-flows", None), ("wallet-bridge", None), ("wallet-bridge-next", None), ("chain-check", None), ("chain-add", None), ("update-check", None), ("settings-inbox-add", None), ("message-list", Some(("instance", case)))] {
        for (k, v) in [("endpoint", "http://127.0.0.1:9"), ("table", "/nowhere"), ("proxy", "http://127.0.0.1:9")] {
            let mut a: Vec<(&str, &str)> = own.into_iter().collect();
            a.push((k, v));
            let got = s.ask(verb, &a);
            assert_eq!(word(&got, "token"), "E_ARGS", "victim: an agent that names its nodes for one read and is answered by the desktop's, nothing said: {verb} {k} {got:?}");
            assert!(word(&got, "detail").contains(&format!("leave out --{k}")) && word(&got, "detail").contains("quit the desktop"), "{verb} {k} {got:?}");
        }
    }
    let quiet = s.ask("message-mute", &[("instance", case), ("on", "true"), ("endpoint", "http://127.0.0.1:9")]);
    assert_eq!(quiet.member("ok"), Some(&Value::Bool(true)), "a verb that asks no node takes it as before: {quiet:?}");
    let listed = s.ask("wallet-tx", &[]);
    assert!(listed.member("txs").is_some(), "without them it is read as before: {listed:?}");
}

#[test]
fn a_notice_no_station_took_is_listed_with_a_way_to_send_it_again_and_then_reaches_the_other_party() {
    if !alone(&name("a_notice_no_station_took_is_listed_with_a_way_to_send_it_again_and_then_reaches_the_other_party"), FLAG) {
        return;
    }
    let mut s = Door::open("told-notice", Seat::Buyer);
    let case = super::bench::case_at();
    let me = s.d.b.me.clone();
    let key = s.d.b.seller_key();
    s.d.b.refusing(&[key]);
    let off = s.ask("message-receiving", &[("instance", case), ("on", "false")]);
    assert_eq!((flag(&off, "receiving"), flag(&off, "told")), (Some(false), Some(false)), "{off:?}");
    let listed = s.ask("message-list", &[("instance", case), ("line", "all")]);
    let row = listed.member("messages").and_then(|m| m.as_arr()).into_iter().flatten().find(|m| word(m, "kind") == "system").cloned().expect("the notice is listed");
    let to = row.member("delivery").and_then(|d| d.member("to")).and_then(|t| t.as_arr()).cloned().unwrap_or_default();
    assert!(to.iter().any(|t| word(t, "seat") == "seller" && word(t, "state") == "failed" && flag(t, "resend") == Some(true)), "victim: one whose notice did not arrive and who cannot send it again from its row: {row:?}");
    s.d.b.pull_seller();
    assert!(!s.d.b.seller.book().member_closed(&me), "nothing has reached the seller");
    s.d.b.refusing(&[]);
    let again = s.ask("message-resend", &[("instance", case), ("message", &word(&row, "id"))]);
    assert_eq!(flag(&again, "ok"), Some(true), "{again:?}");
    s.d.b.pull_seller();
    assert!(s.d.b.seller.book().member_closed(&me), "sent again, the other party has it");

    let on = s.ask("message-receiving", &[("instance", case), ("on", "true")]);
    assert_eq!(flag(&on, "told"), Some(true), "{on:?}");
    s.d.b.pull_seller();
    s.ask("message-resend", &[("instance", case), ("message", &word(&row, "id"))]);
    s.d.b.pull_seller();
    assert!(!s.d.b.seller.book().member_closed(&me), "a notice a later one replaced changes nothing when it is sent again");
}
