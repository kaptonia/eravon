mod common;
#[path = "seat/buyer.rs"]
mod seat;

use common::board::{ENDS, LATER, shop};
use common::{Home, PHRASE, PIN};
use seat::{Buyer, put_out};


#[test]
fn an_order_link_that_meets_an_unsaved_product_opens_its_order_once_the_product_is_settled() {
    let s = shop();
    let made = s.h.run(&["buyer-vault-init", "--chain", "1", "--data", s.h.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    let (v, link) = put_out(&s, 1, ENDS);
    let entropy = eravon_vault::cryptx::entropy_of(PHRASE).expect("the words");
    let key = eravon_vault::cryptx::derive(&entropy, &eravon_vault::family::path(eravon_vault::vault::role_of(eravon_store::vault::Seat::Buyer))).expect("the buyer's key");
    let at = |h: &Home| Home { root: h.root.clone(), home: h.home.clone(), data: h.data.clone(), address: made.get("address").to_ascii_lowercase() };
    let b = std::mem::ManuallyDrop::new(Buyer { h: at(&s.h), key, s: &s });
    let sd = b.order(&v, &link, ENDS - 1);
    let got = b.import(&[&s.url], "o1", &sd);
    assert_eq!(got.code, 0, "{} {}", got.text, got.err);
    let instance = sd.instance.to_ascii_lowercase();
    let sets = [s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", &s.url]), s.h.run(&["buyer-settings-endpoints", "--data", s.h.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--chain", "1", "--nodes", &s.url], |_| {})];
    assert!(sets.iter().all(|r| r.code == 0), "{} {}", sets[1].text, sets[1].err);

    let drive = |more: &str| {
        let script = s.h.root.join("steps.json");
        std::fs::write(&script, format!(r#"{{"steps":[{{"do":"seat","to":"seller"}},{{"do":"page","to":"goods"}},{{"do":"pe-new"}},{{"do":"pe-set","k":"name","v":"cup"}},{{"do":"url","u":"eravon://order?i={instance}&c=1&seat=buyer"}}{more}]}}"#)).expect("a script");
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
            .args(["drive", "--data", s.h.data_s(), "--now", LATER, "--passcode", PIN, "--script", script.to_str().expect("utf-8"), "--budget-ms", "20000"])
            .env(eravon_os::HOME_VAR, &s.h.home)
            .output()
            .expect("the window's door runs");
        let t = String::from_utf8_lossy(&o.stdout).into_owned();
        assert_eq!(o.status.code(), Some(0), "{t}");
        t
    };
    let opened = |t: &str| {
        let v = common::answer(t.as_bytes());
        v.member("buyerOrders").and_then(|b| b.member("open")).and_then(|o| o.member("instance")).and_then(|i| i.as_str()).is_some_and(|i| i == instance)
    };

    let asked = drive("");
    assert!(asked.contains(r#""seat":"seller""#) && asked.contains("保存或放弃商品改动后,将打开这笔订单"), "victim: a seller asked to save a product and not told it is for the order just clicked: {asked}");
    let stays = drive(r#",{"do":"pe-ask","a":"stay"}"#);
    assert!(stays.contains(r#""seat":"seller""#) && !opened(&stays), "one who goes on editing is left to it: {stays}");
    for more in [r#",{"do":"pe-ask","a":"discard"}"#, r#",{"do":"pe-ask","a":"save"}"#, r#",{"do":"pe-ask","a":"stay"},{"do":"pe-save"}"#] {
        let t = drive(more);
        assert!(opened(&t), "victim: a user who saves the product and has to go back and press the order link again ({more}): {t}");
    }
}
