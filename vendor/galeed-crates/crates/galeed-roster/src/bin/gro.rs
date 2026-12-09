#![forbid(unsafe_code)]

use galeed::json;
use std::io::Write;

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let code = match galeed_roster::harness::run(&args) {
        Ok(v) => match json::canonical(&v) {
            Ok(out) => {
                let mut so = std::io::stdout().lock();
                if so.write_all(&out).and_then(|()| so.flush()).is_ok() { 0 } else { 2 }
            }
            Err(t) => {
                eprintln!("gro: {}", t.name());
                2
            }
        },
        Err(m) => {
            eprintln!("gro: {}", m.0);
            2
        }
    };
    std::process::exit(code);
}
