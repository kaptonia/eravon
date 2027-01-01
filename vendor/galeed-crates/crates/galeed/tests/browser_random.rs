use std::path::Path;

const SWITCH: &str = "browser-random";

fn read(rel: &str) -> String {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

#[test]
fn the_browsers_random_source_is_drawn_only_where_it_is_switched_on_and_nothing_here_switches_it_on() {
    let own = read("Cargo.toml");
    let line = own.lines().find(|l| l.starts_with(SWITCH)).expect("the switch");
    assert!(line.contains("\"getrandom/wasm_js\"") && line.contains("\"getrandom_of_curve/js\""), "{line}");
    assert!(!own.lines().any(|l| l.trim_start().starts_with("default =")), "off unless asked for: {own}");
    assert_eq!(own.matches("getrandom").count(), own.lines().filter(|l| l.contains("optional = true") || l.starts_with(SWITCH)).map(|l| l.matches("getrandom").count()).sum::<usize>(), "every one of them is optional");
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut seen = 0;
    for at in std::fs::read_dir(&crates).expect("the crates").flatten().map(|e| e.path().join("Cargo.toml")).filter(|p| p.is_file()) {
        let text = std::fs::read_to_string(&at).expect("a manifest");
        seen += 1;
        assert_eq!(text.matches(SWITCH).count(), usize::from(at.parent().is_some_and(|d| d.ends_with("galeed"))), "victim: a site whose page takes the reading library's file and is suddenly asked for something it never gave: {}", at.display());
    }
    assert!(seen > 20, "the manifests were found: {seen}");
}

#[test]
fn a_browser_without_a_random_source_is_an_error_and_never_a_weaker_source() {
    let src = read("src/cryptox.rs");
    let arms: Vec<&str> = src.split("pub fn random_bytes(").skip(1).map(|t| &t[..t.find("\n}\n").expect("its end")]).collect();
    let [here, none, browser] = arms.as_slice() else { panic!("three arms, one per way to build: {}", arms.len()) };
    assert!(here.contains("galeed_os::random(n)"), "{here}");
    assert!(browser.contains("getrandom::fill(&mut b).map_err(") && browser.contains("?;\n    Ok(b)"), "victim: a buyer whose key is made of bytes no random source gave: {browser}");
    assert!(none.contains("Err(") && !none.contains("Ok("), "{none}");
    for weak in ["now()", "Instant", "SystemTime", "performance", "Math"] {
        assert!(!browser.contains(weak), "{weak}");
    }
}
