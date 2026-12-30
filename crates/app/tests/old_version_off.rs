mod common;

use common::PIN;
use common::board::{Signed, shop};
use common::bundle::{cup, ids, import, pack, publish, sign_by_hand};

#[test]
fn taking_one_earlier_version_down_in_the_window_leaves_the_others_on_sale() {
    let s = shop();
    let revoked = |v: &Signed| s.board.lock().unwrap().revoked.contains(&v.terms_hash);
    let first = import(&s, &pack(&s, "one", "shop.example", true, &[cup("red", "12.5")]), &[]);
    let id = ids(&first)[0].clone();
    let one = sign_by_hand(&s, &id, 1, 10);
    let up = publish(&s, &first.get("fingerprint"));
    assert_eq!(up.code, 0, "{} {}", up.text, up.err);
    let newer = |name: &str, price: &str, v: u64| {
        let next = import(&s, &pack(&s, name, "shop.example", true, &[cup("red", price)]), &[]);
        assert_eq!(next.code, 0, "{} {}", next.text, next.err);
        let signed = sign_by_hand(&s, &id, v, 10 + v);
        let cut = s.on_chain("seller-product-post", &["--id", &id]);
        assert_eq!(cut.code, 0, "{} {}", cut.text, cut.err);
        signed
    };
    let (two, three) = (newer("two", "14", 2), newer("three", "15", 3));
    let set = s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", &s.url]);
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let old = || s.run("seller-product-updates", &[]).text.split("\"oldOnSale\":").nth(1).unwrap_or_default().to_string();
    assert!(old().contains(&one.terms_hash) && old().contains(&two.terms_hash) && !old().contains(&three.terms_hash), "{}", old());

    let script = s.h.root.join("steps.json");
    let version = format!("terms-{id}-v1");
    std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}},{{"do":"page","to":"goods"}},{{"do":"pd-open","id":"{id}"}},{{"do":"pd-revoke","ask":"true","version":"{version}"}},{{"do":"pd-revoke","version":"{version}"}}]}}"#)).expect("a script");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", s.h.data_s(), "--now", "1758413000", "--script", script.to_str().expect("utf-8"), "--budget-ms", "20000"])
        .env(eravon_os::HOME_VAR, &s.h.home)
        .output()
        .expect("the window's door runs");
    let said = String::from_utf8_lossy(&o.stdout).into_owned();
    assert_eq!((revoked(&one), revoked(&two), revoked(&three)), (true, false, false), "victim: a seller who takes the earlier price down and finds the product off sale with it: {said}");
    assert!(!old().contains(&one.terms_hash) && old().contains(&two.terms_hash), "the one taken down is told of no more: {}", old());
}
