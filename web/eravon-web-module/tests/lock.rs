#[test]
fn nothing_that_opens_a_socket_or_touches_a_disk_is_built_into_the_module() {
    let dir = env!("CARGO_MANIFEST_DIR");
    let out = std::process::Command::new(env!("CARGO")).current_dir(dir).args(["tree", "--offline", "--locked", "--target", "wasm32-unknown-unknown", "-p", "eravon-web-module", "-e", "normal", "--prefix", "none", "--format", "{p}"]).output().expect("cargo runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let tree = String::from_utf8_lossy(&out.stdout).into_owned();
    let names: std::collections::BTreeSet<&str> = tree.lines().filter_map(|l| l.split(' ').next()).collect();
    for yes in ["eravon-buyer", "eravon-chain-page", "eravon-standard", "eravon-scan", "eravon-cands", "eravon-watch", "eravon-dispute", "eravon-orders", "zikaron-webread"] {
        assert!(names.contains(yes), "the page judges with the app's own crates: {yes}");
    }
    for no in ["eravon-chain", "eravon-net", "eravon-os", "eravon-vault", "eravon-store", "zikaron-net", "rustls", "ring"] {
        assert!(!names.contains(no), "victim: a visitor who loads a program the browser cannot run: {no}");
    }
}
