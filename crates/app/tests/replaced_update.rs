mod common;

use common::board::{shop, ENDS};
use common::PIN;

const NOW: &str = "1758412900";

#[test]
fn an_update_that_read_no_chain_never_answers_a_product_on_the_replaced_contract_as_listed() {
    let s = shop();
    let (data, me) = (s.h.data_s().to_string(), s.h.address.clone());
    let set = s.run("seller-settings-endpoints", &["--chain", "1", "--nodes", "http://127.0.0.1:9"]);
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let v1 = s.version_on(eravon_literals::constants::FIRST_MAINNET.logic, 1, &me, ENDS);
    s.keep("poster", 1, &v1, ENDS);
    let up = s.on_chain("seller-product-post", &["--id", "poster"]);
    assert_eq!(up.code, 0, "{} {}", up.text, up.err);
    eravon_store::writer::let_go(&data);
    let item = |r: &common::Ran| {
        let i = r.out.member("items").and_then(|x| x.as_arr()).and_then(|a| a.first()).cloned().unwrap_or_else(|| panic!("listed: {} {}", r.text, r.err));
        let word = |k: &str| i.member(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
        let fault = i.member("fault").and_then(|f| f.member("token")).and_then(|x| x.as_str()).unwrap_or_default().to_string();
        (word("state"), i.member("reasons").and_then(|x| x.as_arr()).is_some_and(|a| a.iter().any(|x| x.as_str() == Some("standard"))), fault)
    };
    let waiting = |r: &common::Ran| r.out.member("lines").and_then(|x| x.as_arr()).and_then(|a| a.first()).and_then(|l| l.member("waiting")).and_then(|x| x.as_int());

    let first = s.run("seller-product-updates", &[]);
    assert_eq!((item(&first), waiting(&first)), (("unsigned".into(), true, String::new()), Some(1)), "victim: a seller told there is nothing to update before the first read: {}", first.text);

    let off = s.on_chain("seller-product-refresh", &["--endpoint", "http://127.0.0.1:9"]);
    let said = format!("{} {}", off.text, off.err);
    assert!(off.code != 0 && said.contains("E_CHAIN_UNREAD") && !said.contains("\"state\":\"done\""), "victim: a seller off the net who reads that the update went through: {said}");
    let after = s.run("seller-product-updates", &[]);
    let (state, standard, fault) = item(&after);
    assert!(state == "unsigned" && standard && !fault.is_empty(), "victim: a seller who reads it as listed and leaves, while nobody can pay by its link: {}", after.text);

    let script = s.h.root.join("steps.json");
    std::fs::write(&script, format!(r#"{{"steps":[{{"do":"pin","d":"{PIN}"}},{{"do":"unlock"}},{{"do":"page","to":"goods"}},{{"do":"relist-open"}}]}}"#)).expect("a script");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", &data, "--now", NOW, "--script", script.to_str().expect("utf-8"), "--budget-ms", "20000"])
        .env(eravon_os::HOME_VAR, &s.h.home)
        .output()
        .expect("the window's door runs");
    let said = String::from_utf8_lossy(&o.stdout).into_owned();
    let relist = said.rsplit("\"relist\":").next().unwrap_or_default().split("\"rows\":").next().unwrap_or_default().to_string();
    assert!(relist.contains("\"state\":\"unsigned\"") && relist.contains("\"standard\"") && relist.contains("\"token\":") && !relist.contains("\"done\""), "victim: the same seller at the window: {relist}");
}
