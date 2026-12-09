use eravon_literals::json::In;
use std::path::PathBuf;

fn conformance(corpus: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../base/galeed-conformance").join(corpus)
}

fn predicted_manifest(corpus: &str, path: &str) -> String {
    let m = eravon_literals::json::read(&std::fs::read(conformance(corpus).join("manifest.json")).expect("语料清单")).expect("语料清单读得成");
    let case = m.get("cases").and_then(In::as_arr).expect("cases").iter().find(|c| c.get("path").and_then(In::as_str) == Some(path)).expect("那一案");
    case.get("predicted").and_then(|p| p.get("manifest")).and_then(In::as_str).expect("预测的摘要").to_string()
}

fn erv_check(file: &PathBuf) -> (Option<i32>, String) {
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_erv")).arg("check").arg(file).output().expect("起得动 erv");
    (o.status.code(), String::from_utf8_lossy(&o.stdout).to_string())
}

#[test]
fn erv_check_reads_a_manifest_in_either_spec_literal_written_by_another_tool() {
    for corpus in ["evidence-corpus", "evidence-corpus2"] {
        let path = "manifests/m001_ok_full.json";
        let file = conformance(corpus).join(path);
        let literal = if corpus == "evidence-corpus" { "courtevidence/1" } else { "courtevidence/2" };
        assert!(String::from_utf8_lossy(&std::fs::read(&file).expect("读")).contains(&format!("\"spec\":\"{literal}\"")), "{corpus} 那一份写的是 {literal}");
        let want = format!("{{\"manifest\":\"{}\",\"ok\":true}}", predicted_manifest(corpus, path));
        assert_eq!(erv_check(&file), (Some(0), want), "victim: a party holding a manifest another tool wrote in {literal}");
    }
}

#[test]
fn the_digest_any_entry_takes_reads_both_literals_and_the_home_writes_the_first() {
    let file = conformance("evidence-corpus2").join("manifests/m001_ok_full.json");
    let b = std::fs::read(&file).expect("读");
    let m = eravon_evidence::sheet::check(&b).expect("courtevidence/2 清单照读");
    let d = eravon_evidence::sheet::manifest(&b).expect("摘要");
    assert_eq!(eravon_galeed::hash::hex_encode(&d), predicted_manifest("evidence-corpus2", "manifests/m001_ok_full.json"));
    let again = eravon_evidence::sheet::build(&m).expect("本家重写");
    assert!(String::from_utf8_lossy(&again).contains("\"spec\":\"courtevidence/1\""), "本家写出的仍是 courtevidence/1");
}
