mod common;

use common::{Home, PIN};

const NOW: &str = "1758412900";
const INSTANCE: &str = "0x00000000000000000000000000000000000000aa";

#[test]
fn the_seven_verbs_do_their_work_with_the_desktop_closed() {
    let h = Home::new("ship-by-command");
    let run = |verb: &str, more: &[&str]| {
        let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN];
        args.extend_from_slice(more);
        let r = h.run(&args, |_| {});
        (r.code, r.get("downToken"), format!("{} {}", r.text, r.err))
    };
    let ok = |verb: &str, more: &[&str]| {
        let (code, _, said) = run(verb, more);
        assert_eq!(code, 0, "victim: a buyer whose script keeps or sends an address while the desktop is shut: {verb}: {said}");
        said
    };
    ok("buyer-shipto-add", &["--label", "家", "--name", "林小满", "--country", "CN", "--phone", "13800138000", "--region", "广东省", "--city", "深圳市", "--district", "南山区", "--line1", "科苑南路 88 号", "--postcode", "518057"]);
    let list = ok("buyer-shipto-list", &[]);
    assert!(list.contains("家") && list.contains("••••8000") && !list.contains("科苑"), "{list}");
    let whole = ok("buyer-shipto-show", &["--label", "家"]);
    assert!(whole.contains("科苑南路 88 号") && whole.contains("+86 13800138000"), "{whole}");
    ok("buyer-shipto-edit", &["--label", "家", "--line1", "科苑南路 90 号"]);
    assert!(ok("buyer-shipto-show", &["--label", "家"]).contains("科苑南路 90 号"));
    assert!(ok("buyer-shipto-auto", &["--on", "true"]).contains("\"on\":true"));
    assert!(ok("buyer-shipto-auto", &["--send", "true"]).contains("\"due\":[]"));
    let (code, token, said) = run("buyer-shipto-send", &["--instance", INSTANCE, "--label", "家"]);
    assert!(code == 4 && token == "E_MSG_CHAIN_UNREAD", "the verb got as far as asking who is on the order, and this home has no node: {said}");
    ok("buyer-shipto-remove", &["--label", "家"]);
    assert_eq!(run("buyer-shipto-show", &["--label", "家"]).1, "E_SHIPTO_NOT_IN");
}
