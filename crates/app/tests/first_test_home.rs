use std::path::PathBuf;
use std::process::Command;

const PIN: &str = "48261537";
const WORDS: &str = "test test test test test test test test test test test junk";

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn home(tag: &str) -> Home {
    let root = std::env::temp_dir().join(format!("ev-first-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for d in ["user", "data"] {
        std::fs::create_dir_all(root.join(d)).expect("a folder");
    }
    Home(root)
}

fn run(h: &Home, args: &[&str]) -> eravon::json::Value {
    let data = h.0.join("data").display().to_string();
    let mut a = args.to_vec();
    a.extend(["--data", &data, "--writer", "w", "--now", "1758412800", "--passcode", PIN]);
    let out = Command::new(env!("CARGO_BIN_EXE_eravon")).args(&a).env(eravon_os::HOME_VAR, h.0.join("user")).output().expect("the binary runs");
    eravon::json::parse_tests_1_3(&out.stdout).unwrap_or_else(|_| panic!("{a:?}: {} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn testing(h: &Home, seat: &str) -> bool {
    match run(h, &[&format!("{seat}-chain-list")]).member("testMode") {
        Some(eravon::json::Value::Bool(b)) => *b,
        other => panic!("{seat}: {other:?}"),
    }
}

#[test]
fn a_first_key_made_from_the_command_line_stands_on_its_networks_on_both_seats() {
    for (tag, first, mode) in [("seller", "seller-vault-init", "on"), ("buyer", "buyer-vault-init", "on"), ("main", "seller-vault-init", "off")] {
        let h = home(tag);
        let made = run(&h, &[first, "--test-mode", mode, "--phrase", WORDS]);
        assert_eq!(made.member("ok"), Some(&eravon::json::Value::Bool(true)), "{made:?}");
        assert_eq!((testing(&h, "seller"), testing(&h, "buyer")), (mode == "on", mode == "on"), "{first} {mode}: victim: a person trying the product on test networks whose other seat opens on the main ones and pays real money");
    }
}
