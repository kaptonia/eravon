#![forbid(unsafe_code)]

use eravon_cli::args::Args;
use eravon_cli::{out, verbs};

fn main() {
    app::cli_port::install();
    app::house::topup::install();
    eravon_cli::deskops::autodeliver::runs_by(app::house::post::auto::round);
    eravon_cli::deskops::buyerpage::beside_by(app::house::post::beside);
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let a = Args::read(argv);
    out::emit(verbs::run(&a))
}
