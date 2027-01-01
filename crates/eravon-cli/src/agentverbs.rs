use crate::args::Args;
use crate::codes::Reason;
use crate::deskport::E_NO_DESK;
use crate::fault::{Fault, R};
use crate::out::{self, Answer};
use eravon_literals::json::Out;
use eravon_store::vault::Seat;

pub const VERBS: [&str; 2] = ["agent-pair", "agent-import"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Pair { wallet: String, seat: Seat },
    Import { line: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub step: Step,
    pub data: String,
    pub passcode_file: String,
    pub take_over: bool,
    pub now: u64,
}

fn asked(a: &Args) -> Asked {
    let data = a.need("data");
    if !std::path::Path::new(&data).is_absolute() {
        out::misuse(Reason::Args, out::Subject::flag("data"), out::Said::Words("要从根目录写起的完整路径", "a full path, from the root"));
    }
    let take_over = match a.one("take-over").as_deref() {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => out::misuse(Reason::Args, out::Subject::flag("take-over"), out::Said::Words("只收 true 或 false", "true or false")),
    };
    let step = match a.verb() {
        "agent-pair" => {
            let seat = eravon_buyer::agent::seat_of(&a.need("seat")).unwrap_or_else(|| out::misuse(Reason::Args, out::Subject::flag("seat"), out::Said::Words("只收 buyer 或 seller", "buyer or seller")));
            Step::Pair { wallet: a.need("wallet"), seat }
        }
        _ => Step::Import { line: a.need("line") },
    };
    Asked { step, data, passcode_file: a.need("passcode-file"), take_over, now: a.now().unwrap_or_else(crate::verbs::now_secs) }
}

pub fn run(a: &Args) -> Answer {
    eravon_literals::trace::entry("eravon", eravon_literals::trace::Feature::V1, a.verb());
    let q = asked(a);
    if let Step::Import { line } = &q.step {
        eravon_literals::echo::hide(line, &format!("({} characters)", line.chars().count()));
    }
    let r: R<Out> = crate::deskport::agent(&q).unwrap_or_else(|| Err(Fault::Down { layer: "desk", token: E_NO_DESK.to_string(), why: a.verb().to_string() }));
    crate::verbwire::answer_of(&r.unwrap_or_else(|e| crate::answer::refuse(&e)))
}
