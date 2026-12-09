#![forbid(unsafe_code)]

use galeed::json;
use std::io::Write;

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let contract = args.first().and_then(|a| a.to_str()).is_some_and(|c| galeed_evidence::harness::CONTRACT.contains(&c));
    let answered = galeed_evidence::harness::run(&args)
        .and_then(|v| if contract { Ok(v) } else { galeed::answer::stamp(v).map_err(|u| galeed_evidence::harness::Misuse(u.why().into())) });
    let code = match answered {
        Ok(v) => match json::canonical(&v) {
            Ok(out) => {
                let mut so = std::io::stdout().lock();
                if so.write_all(&out).and_then(|()| so.flush()).is_ok() { 0 } else { 2 }
            }
            Err(t) => {
                eprintln!("gev2: {}", t.name());
                2
            }
        },
        Err(m) => {
            eprintln!("gev2: {}", m.0);
            2
        }
    };
    std::process::exit(code);
}
