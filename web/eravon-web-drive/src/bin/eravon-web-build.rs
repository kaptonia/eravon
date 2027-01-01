use std::path::{Path, PathBuf};
use std::process::Command;

const AT: &str = "/tmp/eravon-web-src";
const MODULE: &str = "eravon_web_module.wasm";
const SAYS: &str = "eravon-web-build [--source <folder>] [--into <folder>]";

fn stop(why: impl std::fmt::Display) -> ! {
    eprintln!("{why}");
    std::process::exit(1)
}

fn given(k: &str) -> Option<PathBuf> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    if all.len() % 2 != 0 || all.iter().step_by(2).any(|a| !["--source", "--into"].contains(&a.as_str())) {
        stop(SAYS);
    }
    all.iter().position(|a| a == k).map(|i| PathBuf::from(&all[i + 1]))
}

struct Held;

impl Drop for Held {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(AT);
    }
}

#[cfg(unix)]
fn held(source: &Path) -> Held {
    if let Err(e) = std::os::unix::fs::symlink(source, AT) {
        let to = std::fs::read_link(AT).map(|p| p.display().to_string()).unwrap_or_default();
        stop(format!("{AT} is taken ({e}); it leads to {to:?}. Another build is under way, or one was stopped: remove it if none is"));
    }
    Held
}

#[cfg(not(unix))]
fn held(_: &Path) -> Held {
    stop("build it on Linux or macOS")
}

fn printed(of: &mut Command) -> String {
    let o = of.output().unwrap_or_else(|e| stop(e));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn main() {
    let source = given("--source").unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))).canonicalize().unwrap_or_else(|e| stop(e));
    let into = given("--into").unwrap_or_else(|| source.join("web/target/pack"));
    std::fs::create_dir_all(&into).unwrap_or_else(|e| stop(e));
    let into = into.canonicalize().unwrap_or_else(|e| stop(e));
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cargo"))).unwrap_or_else(|| stop("neither CARGO_HOME nor HOME is set"));
    let rust = printed(Command::new("rustc").current_dir(source.join("web")).args(["--print", "sysroot"]));
    let away = [(AT.to_string(), "/eravon"), (source.display().to_string(), "/eravon"), (into.display().to_string(), "/target"), (home.display().to_string(), "/cargo"), (rust, "/rust")];
    let flags: Vec<String> = away.iter().map(|(from, to)| format!("--remap-path-prefix={from}={to}")).collect();
    let _held = held(&source);
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    for (k, _) in std::env::vars().filter(|(k, _)| k.starts_with("CARGO_PROFILE_") || k.starts_with("CARGO_ENCODED") || k == "RUSTFLAGS" || k == "CARGO_BUILD_RUSTFLAGS") {
        cargo.env_remove(k);
    }
    let done = cargo
        .current_dir("/")
        .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\u{1f}"))
        .env("CARGO_TARGET_DIR", &into)
        .args(["build", "--release", "--locked", "--target", "wasm32-unknown-unknown", "-p", "eravon-web-module", "--manifest-path"])
        .arg(format!("{AT}/web/Cargo.toml"))
        .status()
        .unwrap_or_else(|e| stop(e));
    if !done.success() {
        drop(_held);
        stop("the core does not build");
    }
    let at = into.join("wasm32-unknown-unknown/release").join(MODULE);
    let bytes = std::fs::read(&at).unwrap_or_else(|e| stop(e));
    let user = std::env::var("USER").unwrap_or_default();
    let named: Vec<String> = [source.display().to_string(), home.display().to_string(), AT.to_string(), if user.len() > 3 { user } else { String::new() }].into_iter().filter(|n| !n.is_empty() && bytes.windows(n.len()).any(|w| w == n.as_bytes())).collect();
    if !named.is_empty() {
        drop(_held);
        stop(format!("the module names this computer: {named:?}"));
    }
    println!("{} {} bytes", at.display(), bytes.len());
}
