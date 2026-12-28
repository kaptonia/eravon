mod common;
#[path = "seat/buyer.rs"]
mod seat;

use common::board::{ENDS, LATER, NOW, shop};
use common::{PHRASE, PIN};
use eravon::json::Value;

fn found<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, x)| x).or_else(|| m.iter().find_map(|(_, x)| found(x, k))),
        Value::Arr(a) => a.iter().find_map(|x| found(x, k)),
        _ => None,
    }
}

#[test]
fn a_buyer_reads_when_each_refund_rung_holds_before_paying() {
    let s = shop();
    let (_, link) = seat::put_out(&s, 1, ENDS);
    let made = s.h.run(&["buyer-vault-init", "--chain", "1", "--data", s.h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    let r = common::board::opened(&s.h, &s, &link);
    let rungs = found(&r.out, "rungs").and_then(|x| x.as_arr()).unwrap_or_else(|| panic!("the page is answered: {} {}", r.text, r.err));
    let notes: Vec<&str> = rungs.iter().filter_map(|x| x.member("note").and_then(|n| n.as_str())).collect();
    assert_eq!(notes, ["驳回", "全额退款"], "victim: an agent paying for its owner by percentages alone: {}", r.text);

    let set = s.h.run(&["buyer-settings-endpoints", "--data", s.h.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--chain", "1", "--nodes", &s.url], |_| {});
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let script = s.h.root.join("steps.json");
    std::fs::write(&script, format!(r#"{{"steps":[{{"do":"seat","to":"buyer"}},{{"do":"page","to":"paylink"}},{{"do":"pl-open","link":"{link}"}}]}}"#)).expect("a script");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", s.h.data_s(), "--now", LATER, "--passcode", PIN, "--script", script.to_str().expect("utf-8"), "--budget-ms", "20000"])
        .env(eravon_os::HOME_VAR, &s.h.home)
        .output()
        .expect("the window's door runs");
    let v = common::answer(&o.stdout);
    let rungs = v.member("paylink").and_then(|p| found(p, "rungs")).and_then(|x| x.as_arr()).unwrap_or_else(|| panic!("the pay page: {}", String::from_utf8_lossy(&o.stdout)));
    let said = String::from_utf8_lossy(&eravon::json::canon_bytes(&Value::Arr(rungs.clone()))).into_owned();
    assert!(said.contains("驳回") && said.contains("全额退款"), "{said}");
}
