mod common;

use common::*;
use eravon_chain::send::{value_of_raw, Fees, Unsigned};

const TO: &str = "0x00000000000000000000000000000000000000b0";
const ORACLE: &str = "0x420000000000000000000000000000000000000f";
const HAD: u128 = 5_000_000_000_000_000;
const L1: u128 = 1_000_000_000_000;

fn scene(h: &Home, l1: u128) -> Scene {
    Scene { chain: Some(10), natives: vec![(h.address.to_ascii_lowercase(), format!("\"0x{HAD:x}\""))], call: Some(format!("{l1:064x}")), codes: vec![ORACLE.into()], ..Scene::default() }
}

fn send(h: &Home, n: &Node, to: &str, amount: Option<&str>) -> Ran {
    let mut a = vec!["buyer-wallet-send", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--endpoint", &n.url, "--chain", "10", "--to", to, "--send", "true", "--wait", "0", "--passcode", PIN];
    a.extend(amount.into_iter().flat_map(|x| ["--amount", x]));
    h.run(&a, |_| {})
}

fn at(n: &Node, i: usize) -> (u64, Fees, u128) {
    let raws = n.raws.lock().unwrap();
    (Unsigned::of_raw(&raws[i]).expect("a transaction").0.nonce, Fees::of_raw(&raws[i]).expect("fees"), value_of_raw(&raws[i]).expect("a value"))
}

fn replaces(now: Fees, was: Fees) -> bool {
    u128::from(now.max_fee) * 10 >= u128::from(was.max_fee) * 11 && u128::from(now.priority) * 10 >= u128::from(was.priority) * 11
}

#[test]
fn a_whole_balance_the_risen_data_fee_strands_is_replaced_by_the_next_run() {
    for holds in [false, true] {
        let h = Home::new(if holds { "stuck-held" } else { "stuck-unheld" });
        let n = node();
        n.set(scene(&h, L1));
        let one = send(&h, &n, TO, None);
        assert_eq!((one.code, n.broadcasts()), (0, 1), "{} {}", one.text, one.err);
        let risen = L1 * 21 / 10;
        n.set(Scene { holds, pending: Some(u64::from(holds)), ..scene(&h, risen) });
        let two = send(&h, &n, TO, None);
        assert_eq!((two.code, n.broadcasts()), (0, 2), "held {holds}: {} {}", two.text, two.err);
        let ((n1, f1, v1), (n2, f2, v2)) = (at(&n, 0), at(&n, 1));
        assert!(n1 == n2 && replaces(f2, f1), "held {holds}; victim: one who emptied a balance on Base and whose transaction hangs: every run after it is refused as underpriced: {f1:?} {f2:?}");
        assert!(f2.with_data(risen).cap_wei() + v2 <= HAD && v2 < v1 && v1 - v2 < v1 / 10, "all but the fee still goes, and it can be paid: {v1} {v2}");
        assert_eq!((two.get("amount"), two.get("txHash")), (v2.to_string(), n.hash(1)), "what is said is what went: {}", two.text);
    }
}

#[test]
fn one_a_node_holds_that_can_be_paid_is_waited_for_and_nothing_else_is_signed() {
    let h = Home::new("stuck-slow");
    let n = node();
    n.set(scene(&h, L1));
    let one = send(&h, &n, TO, None);
    n.set(Scene { holds: true, pending: Some(1), ..scene(&h, L1 * 11 / 10) });
    let two = send(&h, &n, TO, None);
    assert_eq!((two.code, n.broadcasts(), two.get("txHash"), two.get("amount")), (0, 1, one.get("txHash"), one.get("amount")), "victim: one whose good transaction is only slow, and who pays for a second: {} {}", two.text, two.err);
    let other = send(&h, &n, "0x00000000000000000000000000000000000000b7", None);
    assert_eq!(n.broadcasts(), 2, "{} {}", other.text, other.err);
    assert_eq!(at(&n, 1).0, 1, "to another address is another transaction, after the first");
}

#[test]
fn a_price_still_too_low_names_the_one_in_the_way_and_the_next_run_offers_more() {
    let h = Home::new("stuck-way");
    let n = node();
    n.set(scene(&h, L1));
    let one = send(&h, &n, TO, None);
    n.set(Scene { refuse: true, refused_with: Some("replacement transaction underpriced".into()), ..scene(&h, L1 * 21 / 10) });
    let two = send(&h, &n, TO, None);
    assert_eq!((two.code, two.get("reason").as_str(), two.get("tx")), (1, "E_SEND_IN_THE_WAY", one.get("txHash")), "victim: one told only the node's words, who tries the same thing again and again: {} {}", two.text, two.err);
    let said = two.get("detail");
    assert!(said.contains("等先前那一笔上链或被节点丢掉之后再试") && !said.contains("加价"), "victim: one who presses again, sees the same refusal and takes the promised higher price for broken: {said}");
    send(&h, &n, TO, None);
    assert!(n.broadcasts() == 3 && replaces(at(&n, 2).1, at(&n, 1).1), "a run after it still offers more");
}

#[test]
fn sending_a_whole_balance_again_from_the_list_says_to_send_all_once_more() {
    let h = Home::new("stuck-list");
    let n = node();
    let again = |tx: &str| h.run(&["buyer-direct-resend", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--endpoint", &n.url, "--chain", "10", "--tx", tx, "--wait", "0", "--passcode", PIN], |_| {});
    n.set(scene(&h, L1));
    let one = send(&h, &n, TO, None);
    n.set(scene(&h, L1 * 21 / 10));
    let r = again(&one.get("txHash"));
    assert_eq!((r.code, r.get("downToken").as_str(), n.broadcasts()), (1, "E_TX_ALL_SHORT", 1), "victim: one told only that the fee is short, who does not know that All gets past it: {} {}", r.text, r.err);
    let h = Home::new("stuck-list-part");
    let n = node();
    n.set(scene(&h, L1));
    let one = send(&h, &n, TO, Some("1000000000000"));
    n.set(Scene { natives: vec![(h.address.to_ascii_lowercase(), "\"0x5\"".into())], ..scene(&h, L1) });
    let r = h.run(&["buyer-direct-resend", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--endpoint", &n.url, "--chain", "10", "--tx", &one.get("txHash"), "--wait", "0", "--passcode", PIN], |_| {});
    assert!(r.code == 1 && r.get("downToken") != "E_TX_ALL_SHORT", "an amount written out that the balance does not hold is short, and not all: {} {}", r.text, r.err);
}

#[test]
fn an_amount_written_out_that_hangs_is_replaced_when_all_goes_to_the_same_address() {
    let h = Home::new("stuck-part");
    let n = node();
    n.set(scene(&h, L1));
    send(&h, &n, TO, Some("1000000000000"));
    n.set(Scene { holds: true, pending: Some(1), ..scene(&h, L1) });
    let r = send(&h, &n, TO, None);
    let ((n1, f1, v1), (n2, f2, v2)) = (at(&n, 0), at(&n, 1));
    assert!(n1 == n2 && replaces(f2, f1) && v2 > v1 * 100, "victim: one who then sends all, told a small part is all: {v1} {v2} {} {}", r.text, r.err);
}
