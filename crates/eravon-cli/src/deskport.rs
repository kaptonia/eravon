use std::sync::OnceLock;

use eravon_literals::json::Out;

use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::Flags;

pub const LOCAL: [&str; 12] = ["chain-list", "chain-check", "chain-add", "chain-remove", "settings-rest-add", "settings-rest-remove", "settings-rest-mode", "settings-log-asks", "face-consent", "home-measure", "home-change", "self-check"];

pub const E_NO_DESK: &str = "E_NO_DESK";

#[derive(Clone, Debug)]
pub struct Asked {
    pub seat: eravon_store::vault::Seat,
    pub verb: String,
    pub data: String,
    pub who: String,
    pub now: u64,
    pub passcode: Option<String>,
    pub sealed: Result<bool, Fault>,
    pub args: Vec<(String, String)>,
    pub at_desk: bool,
}

pub trait Port: Send + Sync {
    fn act(&self, a: &Asked) -> R<Out>;
}

static PORT: OnceLock<&'static dyn Port> = OnceLock::new();

pub fn install(p: &'static dyn Port) {
    let _ = PORT.set(p);
}

pub fn local(verb: &str) -> bool {
    LOCAL.contains(&verb)
}

pub fn local_seated(verb: &str) -> bool {
    crate::verbwire::split(verb).is_some_and(|(_, v)| local(v))
}

pub const FLAGS: [&str; 14] = ["--address", "--asks", "--base", "--chain", "--from-block", "--identity", "--label", "--new-home", "--nodes", "--on", "--preset", "--rest-key-file", "--role", "--token"];

pub fn args_of(f: &Flags) -> Vec<(String, String)> {
    FLAGS.iter().filter_map(|k| f.opt(k).map(|v| (k.trim_start_matches("--").to_string(), v))).collect()
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> R<Out> {
    let who = match c.who(f.one("--address")) {
        Err(_) if verb == "self-check" => String::new(),
        got => got?,
    };
    let Some(p) = PORT.get() else {
        return Err(Fault::Down { layer: "desk", token: E_NO_DESK.to_string(), why: "这个程序没有接上桌面的本机动作".to_string() });
    };
    let sealed = match c.unlock_err.borrow().clone() {
        Some(e) => Err(e),
        None => Ok(crate::home::opened_alone()),
    };
    p.act(&Asked { seat: c.seat, verb: verb.to_string(), data: c.data.clone(), who, now: c.now, passcode: f.one("--passcode").map(str::to_string), sealed, args: args_of(f), at_desk: false })
}

#[cfg(test)]
mod tests {
    #[test]
    fn with_no_port_a_local_verb_is_refused_by_name() {
        assert!(super::PORT.get().is_none(), "this crate's own tests install none");
        for v in super::LOCAL {
            assert!(super::local(v) && !super::local("settings-network"), "{v}");
        }
    }
}
