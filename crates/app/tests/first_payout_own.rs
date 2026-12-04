use std::path::PathBuf;
use std::process::Command;

const PIN: &str = "Qw7Rt2Lp";
const NOW: &str = "1758412800";

struct Bench {
    root: PathBuf,
    data: PathBuf,
    home: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let root = std::env::temp_dir().join(format!("ev-fpo-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (data, home) = (root.join("data"), root.join("home"));
        std::fs::create_dir_all(&data).expect("data root");
        std::fs::create_dir_all(&home).expect("home");
        Bench { root, data, home }
    }

    fn drive(&self, tag: &str, steps: &str) -> String {
        let script = self.root.join(format!("{tag}.json"));
        std::fs::write(&script, format!("{{\"steps\":[{steps}]}}")).expect("script");
        let out = Command::new(env!("CARGO_BIN_EXE_eravon-app"))
            .args(["drive", "--data", self.data.to_str().expect("utf-8"), "--script", script.to_str().expect("utf-8"), "--now", NOW])
            .env("HOME", &self.home)
            .output()
            .expect("the binary runs");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert_eq!(out.status.code(), Some(0), "{tag}: {text}");
        text
    }

    fn cli(&self, args: &[&str]) -> (i32, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_eravon")).args(args).env("HOME", &self.home).output().expect("eravon runs");
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn member(out: &str, k: &str) -> String {
    let v = eravon::json::parse_tests_1_3(out.as_bytes()).unwrap_or_else(|_| panic!("not one value: {out}"));
    match v.member(k) {
        Some(eravon::json::Value::Str(s)) => s.clone(),
        Some(eravon::json::Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

#[test]
fn the_first_run_payout_step_takes_the_seller_key_by_its_switch_and_lays_no_address() {
    let b = Bench::new("own");
    let lead = format!(
        r#"{{"do":"first"}},{{"do":"set-pin","d":"{PIN}"}},{{"do":"set-pin","d":"{PIN}"}},{{"do":"set-way","to":"http://127.0.0.1:9"}},{{"do":"way","w":"gen"}},{{"do":"reveal"}},{{"do":"verify"}},{{"do":"answer"}},{{"do":"role","to":"seller"}}"#
    );
    b.drive("own", &format!(r#"{lead},{{"do":"payout","a":"0x00000000000000000000000000000000000000b2","own":"true"}}"#));
    let data = b.data.to_str().expect("utf-8");
    let (code, shown) = b.cli(&["seller-payout-show", "--data", data, "--writer", "t", "--now", NOW, "--passcode", PIN]);
    assert_eq!(code, 0, "{shown}");
    assert_eq!(member(&shown, "payoutOwn"), "true", "victim: a seller who wants the seller key to take the payout from the first run: {shown}");
    assert_eq!(member(&shown, "payout"), member(&shown, "key"), "the payout in force is the seller key: {shown}");
    assert!(!shown.contains("00000000000000000000000000000000000000b2"), "the address typed before the switch was turned on is not laid: {shown}");
}

#[test]
fn the_first_run_model_lets_the_step_on_with_the_switch_or_both_cells_filled() {
    let mut f = app::house::first::First::new("");
    assert!(!f.ready(), "nothing given");
    f.set_payout("0x00000000000000000000000000000000000000b2");
    assert!(!f.ready(), "the address typed once");
    f.set_own(true);
    assert!(f.ready(), "the switch alone lets the step on");
    f.set_own(false);
    f.set_again("0x00000000000000000000000000000000000000b2");
    assert!(f.ready(), "both cells filled");
}
