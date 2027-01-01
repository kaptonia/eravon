use std::sync::OnceLock;

use eravon_literals::json::Out;

use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::Flags;

pub const LOCAL: [&str; 56] = ["settings-endpoints", "chain-list", "chain-check", "chain-add", "chain-remove", "chain-home", "settings-rest-add", "settings-rest-remove", "settings-log-index-add", "settings-log-index-remove", "settings-rest-mode", "settings-log-asks", "face-consent", "home-measure", "home-change", "home-move", "self-check", "note-list", "book-list", "book-add", "book-rename", "book-readdress", "book-remove", "wallet-flows", "wallet-bridge", "wallet-bridge-next", "wallet-quote", "wallet-swap", "wallet-wrap", "wallet-unwrap", "wallet-allowance-revoke", "wallet-swap-cancel", "update-check", "update-fetch", "update-cancel", "update-install", "settings-update-check", "settings-update-fetch", "settings-update-small", "message-lines", "message-list", "message-inbox", "message-status", "message-read", "message-send", "message-send-file", "message-resend", "message-fetch", "message-mute", "message-receiving", "message-evidence", "settings-messages", "settings-inbox-add", "settings-inbox-remove", "settings-files-add", "settings-files-remove"];

pub const SELLER_LOCAL: [&str; 5] = ["wallet-balance", "wallet-tx", "order-label", "wallet-send", "receipt-paste"];

pub const BUYER_LOCAL: [&str; 13] = ["wallet-balance", "wallet-tx", "wallet-send", "withdraw-to", "order-label", "link-pay", "shipto-list", "shipto-show", "shipto-add", "shipto-edit", "shipto-remove", "shipto-auto", "shipto-send"];

pub const E_PAY_COUNT_MAX: &str = "E_PAY_COUNT_MAX";
pub const E_PAY_COUNT_STAGED: &str = "E_PAY_COUNT_STAGED";
pub const E_PAY_COUNT_SHORT: &str = "E_PAY_COUNT_SHORT";
pub const E_PAY_COUNT_WAIT: &str = "E_PAY_COUNT_WAIT";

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
    fn place(&self, data: &str);
    fn agent(&self, a: &crate::agentverbs::Asked) -> R<Out>;
}

static PORT: OnceLock<&'static dyn Port> = OnceLock::new();

pub fn install(p: &'static dyn Port) {
    let _ = PORT.set(p);
}

pub fn agent(a: &crate::agentverbs::Asked) -> Option<R<Out>> {
    let p = PORT.get()?;
    p.place(&a.data);
    Some(p.agent(a))
}

pub fn routed(seat: eravon_store::vault::Seat, verb: &str) -> bool {
    local(verb)
        || match seat {
            eravon_store::vault::Seat::Seller => SELLER_LOCAL.contains(&verb),
            eravon_store::vault::Seat::Buyer => BUYER_LOCAL.contains(&verb),
        }
}

pub fn place(seat: eravon_store::vault::Seat, verb: &str, f: &Flags) {
    if !routed(seat, verb) {
        return;
    }
    if let (Some(p), Some(data)) = (PORT.get(), f.one("--data")) {
        p.place(data);
    }
}

pub fn local(verb: &str) -> bool {
    LOCAL.contains(&verb)
}

pub fn local_seated(verb: &str) -> bool {
    crate::verbwire::split(verb).is_some_and(|(seat, v)| local(v) || (seat == crate::seam::SEAT_SELLER && SELLER_LOCAL.contains(&v)) || (seat == crate::seam::SEAT_BUYER && BUYER_LOCAL.contains(&v)))
}

pub const FLAGS: [&str; 80] = ["--seen", "--address", "--after", "--amount", "--amount-text", "--asks", "--base", "--candidate", "--chain", "--chain-kind", "--check", "--city", "--coins", "--count", "--country", "--customs-id", "--deadline-mins", "--default", "--district", "--endpoint", "--file", "--flow", "--from-block", "--from-chain", "--from-token", "--gas-limit", "--gasless", "--hidden", "--id", "--identity", "--instance", "--label", "--line", "--line1", "--line2", "--link", "--listing", "--max-fee", "--message", "--messages", "--name", "--new-home", "--new-label", "--nodes", "--note", "--on", "--out", "--payout", "--phone", "--postcode", "--preset", "--priority-fee", "--proxy", "--q", "--queue", "--receipt", "--region", "--registry", "--rest-key-file", "--role", "--roots", "--scan", "--send", "--slippage-bps", "--table", "--terms", "--text", "--through", "--to", "--to-again", "--to-chain", "--to-token", "--token", "--tx", "--units-text", "--unread", "--url", "--via", "--wait", "--was"];

pub const NODE_FLAGS: [&str; 4] = ["endpoint", "table", "proxy", "roots"];

pub const QUIET: [&str; 29] = ["book-list", "book-readdress", "book-remove", "book-rename", "chain-home", "chain-list", "face-consent", "home-change", "home-measure", "home-move", "message-mute", "message-read", "message-status", "self-check", "settings-endpoints", "settings-log-asks", "settings-log-index-add", "settings-log-index-remove", "settings-rest-add", "settings-rest-mode", "settings-rest-remove", "settings-update-check", "settings-update-fetch", "settings-update-small", "shipto-add", "shipto-edit", "shipto-list", "shipto-remove", "shipto-show"];

pub const CARRIED: [&str; 7] = ["wallet-allowance-revoke", "wallet-quote", "wallet-send", "wallet-swap", "wallet-unwrap", "wallet-wrap", "withdraw-to"];

pub fn asks_nodes(verb: &str, args: &[(String, String)]) -> bool {
    let given = |k: &str| args.iter().any(|(x, v)| x == k && !v.trim().is_empty());
    match verb {
        "book-add" => given("instance"),
        "message-status" => args.iter().any(|(k, v)| k == "check" && v == "true"),
        v => !QUIET.contains(&v),
    }
}

pub fn carries_nodes(verb: &str) -> bool {
    CARRIED.contains(&verb)
}

pub fn args_of(f: &Flags) -> Vec<(String, String)> {
    FLAGS.iter().flat_map(|k| f.many(k).into_iter().map(move |v| (k.trim_start_matches("--").to_string(), v))).collect()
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

    #[test]
    fn a_refusal_names_the_switch_as_the_desktop_does() {
        use crate::out::Said;
        use eravon_vault::fault::{translate, Known};
        use eravon_vault::lang::{Key, TABLE};
        let (_, zh, en) = TABLE.iter().find(|r| r.0 == Key::SetCliAlone).copied().expect("the switch has a name");
        let said = [Said::DoorAlone, Said::CredentialExpired, Said::CredentialMissing, Said::CredentialShape].map(Said::words).into_iter().chain([Known::CliAloneOn, Known::CliAloneDropped, Known::CredentialReclaimed].map(translate));
        for (z, e) in said {
            assert!(z.contains(&format!("「{zh}」")) && e.contains(&format!("“{en}”")), "victim: a person told to turn on a switch that is nowhere in Settings: {z} / {e}");
        }
    }

    #[test]
    fn every_verb_a_seat_is_said_to_have_is_answered_on_that_seat() {
        let none = crate::shared::Flags::read(&[]).expect("no flags");
        let mut lost = Vec::new();
        for verb in crate::verbs::VERBS.iter() {
            let Some((seat, v)) = crate::verbwire::split(verb) else { continue };
            let got = if seat == crate::seam::SEAT_BUYER { crate::buyer::run(v, &none) } else { crate::seller::run(v, &none) };
            if got.is_err_and(|m| m == eravon_literals::misuse::Misuse::verb(Some(v))) {
                lost.push(verb.to_string());
            }
        }
        assert!(lost.is_empty(), "victim: a buyer who names a judge from the command line with the desktop closed, by a verb the contract lists, and is told there is no such verb: {lost:?}");
    }

    #[test]
    fn a_seat_verb_takes_a_log_index_exactly_when_it_does_not_run_on_the_desktop() {
        for verb in crate::verbs::VERBS.iter().filter(|v| crate::verbwire::split(v).is_some()) {
            if crate::verbwire::split(verb).is_some_and(|(_, v)| crate::deskops::web::by_hand(v)) {
                continue;
            }
            let takes = crate::verbs::accepts(verb, false).unwrap_or_default().contains(&"log-index");
            assert_eq!(takes, !super::local_seated(verb), "{verb}: victim, a script that gives --log-index and is refused past the usage layer or has it dropped");
            if let Some(home) = crate::verbs::accepts(verb, true) {
                assert_eq!(home.contains(&"log-index"), takes, "{verb}: the desktop row takes what the verb takes");
            }
        }
    }

    #[test]
    fn every_flag_a_local_verb_takes_reaches_the_house() {
        let by_ctx = ["--data", "--passcode", "--rest-keys", "--logic", "--now", "--writer", "--desktop"];
        for (seat, mine) in [(crate::seam::SEAT_SELLER, &super::SELLER_LOCAL[..]), (crate::seam::SEAT_BUYER, &super::BUYER_LOCAL[..])] {
            for v in super::LOCAL.iter().chain(mine.iter()) {
                let Some(row) = crate::schema::args_at(seat, v) else { continue };
                for (flag, _) in row {
                    assert!(super::FLAGS.contains(&flag) || by_ctx.contains(&flag), "{seat}-{v} {flag}: victim, a person whose flag is dropped on the way to the desktop and the default goes through");
                }
            }
        }
    }
}
