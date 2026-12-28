mod common;

use common::{PIN, quoted};
use common::board::{Signed, shop};
use common::bundle::{acts, cup, ids, import, pack, publish, rows, said, sign_by_hand};

#[test]
fn a_changed_bundle_updates_what_it_changed_and_goes_on_from_where_it_stopped() {
    let s = shop();
    let posts = || {
        let next = s.next_posts().len();
        s.board.lock().unwrap().posts.len() - next
    };
    let revoked = |v: &Signed| s.board.lock().unwrap().revoked.contains(&v.terms_hash);

    let first = import(&s, &pack(&s, "one", "shop.example", true, &[cup("red", "12.5"), cup("blue", "12.5"), cup("green", "12.5")]), &[]);
    assert_eq!((first.code, acts(&first)), (0, vec!["new".to_string(); 3]), "{} {}", first.text, first.err);
    let at = ids(&first);
    let fp = first.get("fingerprint");
    let early = publish(&s, &fp);
    assert!(early.code != 0 && posts() == 0, "victim: a seller whose bundle went up in part while one of its products could not be signed: {}", early.text);

    let old: Vec<Signed> = (0..3).map(|i| sign_by_hand(&s, &at[i], 1, 10 + i as u64)).collect();
    let up = publish(&s, &fp);
    assert!(up.code == 0 && posts() == 3 && rows(&up, "pieces").iter().all(|p| !said(p, "postedTx").is_empty()), "{} {}", up.text, up.err);

    let far = import(&s, &pack(&s, "far", "other.example", true, &[cup("red", "9")]), &["--dry-run", "true"]);
    assert_eq!(acts(&far), ["new"], "victim: a seller on two websites whose product on one was changed by the other: {}", far.text);
    let same = import(&s, &pack(&s, "same", "SHOP.example", true, &[cup("red", "12.50"), cup("blue", "12.5"), cup("green", "12.5")]), &[]);
    assert_eq!(acts(&same), ["same", "same", "same"], "the same products under another address of the same website: {}", same.text);
    let idle = publish(&s, &same.get("fingerprint"));
    assert!(idle.code == 0 && rows(&idle, "pieces").is_empty() && posts() == 3, "victim: a seller paying gas for products nobody changed: {}", idle.text);

    let next = pack(&s, "two", "shop.example", true, &[cup("red", "14"), cup("blue", "12.5"), cup("black", "15")]);
    let seen = import(&s, &next, &["--dry-run", "true"]);
    assert_eq!(acts(&seen), ["update", "same", "new", "remove"], "{} {}", seen.text, seen.err);
    let red = rows(&seen, "products")[0].member("changed").and_then(|c| c.as_arr()).map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>());
    assert_eq!(red, Some(vec!["price"]), "{}", seen.text);
    let wrong = import(&s, &next, &["--keep", &at[1]]);
    assert!(wrong.code != 0 && wrong.text.contains("--keep"), "a product the bundle does not take down is not one to keep: {}", wrong.text);
    let two = import(&s, &next, &[]);
    assert_eq!(two.code, 0, "{} {}", two.text, two.err);
    let (fp, black) = (two.get("fingerprint"), ids(&two).into_iter().find(|x| !at.contains(x)).expect("the new one"));
    let price = |id: &str| eravon_goods::goods::load(s.h.data_s(), &s.h.address, id).expect("what is on sale").price;
    assert_eq!((price(&at[0]).as_str(), price(&at[1]).as_str()), ("12.5", "12.5"), "importing changes nothing on sale");

    let red = sign_by_hand(&s, &at[0], 2, 20);
    let half = publish(&s, &fp);
    assert!(half.code != 0 && posts() == 3 && !revoked(&old[0]) && !revoked(&old[2]), "victim: a seller whose old products came down while a new one could not be signed: {}", half.text);
    sign_by_hand(&s, &black, 1, 21);

    let cut = s.on_chain("seller-product-post", &["--id", &at[0]]);
    assert!(cut.code == 0 && posts() == 4 && !revoked(&old[0]), "the new version is up and the old one still sells: {}", cut.text);
    let down = format!("seller-product-publish --bundle {fp} --send true");
    let told = s.run("seller-product-updates", &[]);
    for r in [&cut, &told] {
        assert!(r.text.contains("\"oldOnSale\":[{") && r.text.contains(&old[0].terms_hash) && r.text.contains(&down), "victim: a seller who changed the price by hand and is never told buyers can still pay the old one: {}", r.text);
    }
    let done = publish(&s, &fp);
    assert_eq!(done.code, 0, "{} {}", done.text, done.err);
    assert_eq!(posts(), 5, "victim: a seller who went on after a break and paid for the same version twice: {}", done.text);
    assert_eq!((revoked(&old[0]), revoked(&old[1]), revoked(&old[2]), revoked(&red)), (true, false, true, false), "victim: a buyer who still ordered at the old price: {}", done.text);
    assert!(done.text.contains("\"done\":true"), "{}", done.text);
    assert_eq!(s.next_posts().len(), 1, "victim: a buyer holding the old link of a product a bundle signed again, left at a dead page: {}", done.text);
    let told = s.run("seller-product-updates", &[]);
    assert!(told.text.contains("\"oldOnSale\":[]"), "{}", told.text);
    let again = publish(&s, &fp);
    assert!(again.code == 0 && rows(&again, "pieces").is_empty() && posts() == 5, "{}", again.text);

    let back = import(&s, &pack(&s, "three", "shop.example", true, &[cup("red", "14"), cup("blue", "12.5"), cup("green", "12.5")]), &["--keep", &black]);
    assert_eq!(acts(&back), ["same", "same", "new", "remove"], "a product taken down by a bundle is put up again by one that lists it: {}", back.text);
    let kept = publish(&s, &back.get("fingerprint"));
    assert!(kept.code != 0 && kept.text.contains(&at[2]), "the one to put up again waits to be signed: {}", kept.text);

    let set = s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", &s.url]);
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let four = quoted(&pack(&s, "four", "shop.example", true, &[cup("red", "14")]));
    let window = |steps: &str| {
        let script = s.h.root.join("steps.json");
        std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}},{{"do":"page","to":"goods"}},{steps}]}}"#)).expect("a script");
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
            .args(["drive", "--data", s.h.data_s(), "--now", "1758413000", "--script", script.to_str().expect("utf-8"), "--budget-ms", "20000"])
            .env(eravon_os::HOME_VAR, &s.h.home)
            .output()
            .expect("the window's door runs");
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let seen = window(&format!(r#"{{"do":"pe-bundle-import","file":{four}}},{{"do":"pe-bundle-keep","id":"{black}","keep":"true"}},{{"do":"pe-bundle-publish"}}"#));
    let page = seen.split("\"bundle\":{").nth(1).unwrap_or_default().split("\"ready\"").next().unwrap_or_default().to_string();
    assert!(page.contains(r#""act":"same""#) && page.matches(r#""act":"remove""#).count() == 2 && page.contains(r#""keep":true"#), "victim: a seller who unticked a product and saw it go down all the same: {page} {seen}");
    assert!(posts() == 5 && !revoked(&old[1]), "asking what it costs sends nothing: {seen}");
    let gone = window(&format!(r#"{{"do":"pe-bundle-import","file":{four}}},{{"do":"pe-bundle-keep","id":"{black}","keep":"true"}},{{"do":"pe-bundle-publish"}},{{"do":"pe-publish-send"}}"#));
    assert!(revoked(&old[1]) && posts() == 5 && s.board.lock().unwrap().revoked.len() == 3, "the one left ticked goes down and nothing else moves: {gone}");
}
