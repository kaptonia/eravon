fn crates() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

const SNAPSHOT: &str = "../vendor/zikaron-crates/crates";

fn every_crate(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let all: Vec<std::path::PathBuf> = [root.to_path_buf(), root.join(SNAPSHOT)].iter().flat_map(|d| std::fs::read_dir(d).expect("crates").flatten()).map(|e| e.path()).collect();
    assert_eq!(all.iter().filter(|c| c.file_name().is_some_and(|n| n.to_string_lossy().starts_with("zikaron"))).count(), 5, "the snapshot's crates are walked: {all:?}");
    all
}

fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(listing) = std::fs::read_dir(dir) else { return };
    for e in listing.flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn uses_unsafe(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or("");
    code.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "unsafe")
}

#[test]
fn unsafe_is_only_in_the_platform_pieces() {
    let root = crates();
    let mut found = Vec::new();
    for c in every_crate(&root) {
        let name = c.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name == "eravon-os" || name == "zikaron-os" {
            continue;
        }
        let mut files = Vec::new();
        sources(&c.join("src"), &mut files);
        for f in files {
            let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            if rel.starts_with("app/src/platform/") {
                continue;
            }
            let text = std::fs::read_to_string(&f).expect("source");
            let shipped = if rel == "eravon-ui/src/secret.rs" { text.split("#[cfg(test)]").next().unwrap_or("") } else { text.as_str() };
            for (i, line) in shipped.lines().enumerate() {
                if uses_unsafe(line) && !line.contains("unsafe_code") {
                    found.push(format!("{rel}:{}", i + 1));
                }
            }
        }
    }
    assert!(found.is_empty(), "unsafe outside the platform pieces: {found:?}");
}

#[test]
fn every_crate_root_forbids_unsafe_but_the_platform_piece() {
    let root = crates();
    let mut roots = Vec::new();
    for c in every_crate(&root) {
        let src = c.join("src");
        for f in ["lib.rs", "main.rs"] {
            if src.join(f).is_file() {
                roots.push(src.join(f));
            }
        }
        if let Ok(bins) = std::fs::read_dir(src.join("bin")) {
            roots.extend(bins.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "rs")));
        }
    }
    assert!(roots.len() >= 18, "the crate roots were found: {roots:?}");
    for f in roots {
        let rel = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&f).expect("root");
        let want = match rel.as_str() {
            r if r.starts_with("eravon-os/") || r.contains("/zikaron-os/") => continue,
            "app/src/lib.rs" => "#![deny(unsafe_code)]",
            "eravon-ui/src/lib.rs" => "#![cfg_attr(not(test), forbid(unsafe_code))]",
            _ => "#![forbid(unsafe_code)]",
        };
        assert!(text.lines().any(|l| l.trim() == want), "{rel} carries `{want}`");
    }
    let app = std::fs::read_to_string(root.join("app/src/lib.rs")).expect("app root");
    assert!(app.contains("#[allow(unsafe_code)]\npub mod platform;"), "the app lifts the denial for its platform module alone");
    assert_eq!(app.matches("allow(unsafe_code)").count(), 1, "and nowhere else");
}
