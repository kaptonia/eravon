mod common;

use common::{Home, PIN, tree};

const NOW: &str = "1758412900";
const INSTANCE: &str = "0x00000000000000000000000000000000000000aa";
const STREET: &str = "科苑南路 88 号";

fn drive(h: &Home, tag: &str, steps: &str) -> (Option<i32>, String) {
    let script = h.root.join(format!("{tag}.json"));
    std::fs::write(&script, format!("{{\"steps\":[{steps}]}}")).expect("the script");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", h.data_s(), "--script", script.to_str().expect("utf-8"), "--now", NOW, "--passcode", PIN])
        .env(eravon_os::HOME_VAR, &h.home)
        .output()
        .expect("the program runs");
    (out.status.code(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

#[test]
fn the_sellers_seat_is_refused_the_buyers_address_book_by_name_and_reads_and_writes_none_of_it() {
    let h = Home::new("ship-seller-seat");
    let seller = h.run(&["seller-seat-set", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    assert_eq!(seller.code, 0, "both seats stand: {} {}", seller.text, seller.err);
    let field = |k: &str, v: &str| format!("\"{k}\":\"{v}\"");
    let filled = [field("label", "家"), field("name", "林小满"), field("country", "CN"), field("phone", "13800138000"), field("region", "广东省"), field("city", "深圳市"), field("district", "南山区"), field("line1", STREET), field("postcode", "518057")].join(",");
    let on = |seat: &str, step: &str| format!(r#"{{"do":"seat","to":"{seat}"}},{{{step}}}"#);
    let cli = |verb: &str, more: &[&str]| {
        let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--label", "家"];
        args.extend_from_slice(more);
        h.run(&args, |_| {})
    };
    let made = cli("buyer-shipto-add", &["--name", "林小满", "--country", "CN", "--phone", "13800138000", "--region", "广东省", "--city", "深圳市", "--district", "南山区", "--line1", STREET, "--postcode", "518057"]);
    assert_eq!(made.code, 0, "the buyer keeps one: {} {}", made.text, made.err);
    let (code, out) = drive(&h, "read", &on("buyer", r#""do":"shipto-show","label":"家""#));
    assert_eq!(code, Some(0), "the same step goes through on the buyer's seat: {out}");

    let (code, out) = drive(&h, "there", r#"{"do":"seat","to":"seller"}"#);
    assert_eq!(code, Some(0), "the seller's seat opens: {out}");
    let kept = || tree(&h.data).into_iter().filter(|(p, _)| p.iter().any(|x| x == "buyer") && !p.to_string_lossy().contains("lock")).collect::<Vec<_>>();
    let before = kept();
    assert!(!before.is_empty(), "the buyer's records are on disk");
    let asked = [
        r#""do":"shipto-list""#.to_string(),
        r#""do":"shipto-show","label":"家""#.to_string(),
        format!(r#""do":"shipto-add",{}"#, filled.replace("家", "店")),
        r#""do":"shipto-edit","label":"家","line1":"别处 1 号""#.to_string(),
        r#""do":"shipto-remove","label":"家""#.to_string(),
        format!(r#""do":"shipto-open","instance":"{INSTANCE}""#),
        r#""do":"shipto-auto","on":"true""#.to_string(),
    ];
    for (i, step) in asked.iter().enumerate() {
        let (code, out) = drive(&h, &format!("asked-{i}"), &on("seller", step));
        assert!(code != Some(0) && out.contains("E_ARGS") && out.contains("kept on the buyer seat"), "victim: a buyer whose addresses are read or changed from the seller's seat of the same home: {step}: {out}");
        assert!(!out.contains(STREET) && !out.contains("林小满") && !out.contains("\"entries\""), "none of it is answered: {step}: {out}");
    }
    let after = kept();
    assert!(before == after, "nothing kept for the buyer changed: {:?}", after.iter().filter(|x| !before.contains(x)).map(|(p, _)| p).collect::<Vec<_>>());
    let there = cli("buyer-shipto-show", &[]);
    assert!(there.code == 0 && there.text.contains(STREET), "the buyer's is all there: {} {}", there.text, there.err);
}
