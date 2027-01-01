mod wasm;

use std::path::Path;
use std::process::Command;

const ASKED: [&str; 7] = [
    "__wbindgen_externref_xform__.__wbindgen_externref_table_grow",
    "__wbindgen_externref_xform__.__wbindgen_externref_table_set_null",
    "__wbindgen_placeholder__.__wbg___wbindgen_jspi_spawn_poll_186c854bb4cd8b1a",
    "__wbindgen_placeholder__.__wbg___wbindgen_throw_5d9e815e6fdf150f",
    "__wbindgen_placeholder__.__wbg_getRandomValues_436a51d0629d84e1",
    "__wbindgen_placeholder__.__wbindgen_describe",
    "__wbindgen_placeholder__.__wbindgen_object_drop_ref",
];

#[test]
fn the_module_builds_for_a_browser_and_asks_it_for_randomness_alone() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let out = here.join("target/browser-build");
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    for (k, _) in std::env::vars().filter(|(k, _)| k.starts_with("CARGO_PROFILE_") || k.starts_with("CARGO_ENCODED") || k == "RUSTFLAGS") {
        cargo.env_remove(k);
    }
    let built = cargo.current_dir(&here).env("CARGO_TARGET_DIR", &out).args(["build", "--release", "--locked", "--offline", "--target", "wasm32-unknown-unknown", "-p", "eravon-web-module"]).output().expect("cargo starts");
    assert!(built.status.success(), "victim: a page whose core took in something a browser has not:\n{}", String::from_utf8_lossy(&built.stderr));
    let module = std::fs::read(out.join("wasm32-unknown-unknown/release/eravon_web_module.wasm")).expect("the module");
    let mut asked = wasm::imports(&module).expect("a module that reads");
    asked.sort();
    let mut calls = wasm::exported_calls(&module).expect("a module that reads");
    calls.sort();
    assert_eq!(asked, ASKED, "no clock, no file, no socket: only `getRandomValues` does anything, and a second random source brings in twenty more");
    calls.retain(|c| !c.starts_with("__"));
    assert_eq!(calls, ["answer", "boot", "file", "free", "given", "heard", "kept", "out", "page", "room", "saved", "step", "tick"]);
}
