use zikaron_webread::rpc::{Broke, Trouble};
use zikaron_webread::said::{self, Refusal, Reverted};
use zikaron_webread::wire::{self, Body, W};

use crate::seam::NodeAt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Transport(String),
    Endpoint(String),
    Execution(String),
    Disagree(String),
    WrongChain(String),
    Usage(String),
    Unread(String),
    Echo(String),
    OverAsks(String),
    LogIndex(String),
    Unconfirmed(String),
}

impl Fault {
    pub fn name(&self) -> &'static str {
        match self {
            Fault::Transport(_) => "E_CHAIN_TRANSPORT",
            Fault::Endpoint(_) => "E_CHAIN_ENDPOINT",
            Fault::Execution(_) => "E_CHAIN_EXECUTION",
            Fault::Disagree(_) => "E_CHAIN_DISAGREE",
            Fault::WrongChain(_) => "E_CHAIN_WRONG",
            Fault::Usage(_) => "E_CHAIN_USAGE",
            Fault::Unread(_) => "E_CHAIN_UNREAD",
            Fault::Echo(_) => "E_CHAIN_ECHO",
            Fault::OverAsks(_) => "E_CHAIN_OVER_ASKS",
            Fault::LogIndex(_) => "E_CHAIN_LOG_INDEX",
            Fault::Unconfirmed(_) => "E_V_UNCONFIRMED",
        }
    }

    pub fn chain_class(&self) -> Option<&'static str> {
        match self {
            Fault::Transport(_) => Some("transport"),
            Fault::Endpoint(_) => Some("endpoint"),
            Fault::Execution(_) => Some("execution"),
            _ => None,
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Fault::Transport(s)
            | Fault::Endpoint(s)
            | Fault::Execution(s)
            | Fault::Disagree(s)
            | Fault::WrongChain(s)
            | Fault::Usage(s)
            | Fault::Unread(s)
            | Fault::Echo(s)
            | Fault::OverAsks(s)
            | Fault::LogIndex(s)
            | Fault::Unconfirmed(s) => s.clone(),
        }
    }
}

pub type R<T> = Result<T, Fault>;

pub fn word(r: &Refusal) -> &'static str {
    match r {
        Refusal::Funds => "funds",
        Refusal::NonceUsed => "nonce-used",
        Refusal::Pending => "pending",
        Refusal::Underpriced => "underpriced",
        Refusal::GasTooLow => "gas-too-low",
        Refusal::Reverted => "reverted",
        Refusal::RateLimited => "rate-limited",
        Refusal::NoMethod => "no-method",
        Refusal::Auth => "auth",
        Refusal::WrongChain => "wrong-chain",
        Refusal::Coded(_) => "coded",
        Refusal::Other(_) => "other",
    }
}

fn of_word(first: &str, rest: &str) -> Option<Refusal> {
    Some(match first {
        "funds" => Refusal::Funds,
        "nonce-used" => Refusal::NonceUsed,
        "pending" => Refusal::Pending,
        "underpriced" => Refusal::Underpriced,
        "gas-too-low" => Refusal::GasTooLow,
        "reverted" => Refusal::Reverted,
        "rate-limited" => Refusal::RateLimited,
        "no-method" => Refusal::NoMethod,
        "auth" => Refusal::Auth,
        "wrong-chain" => Refusal::WrongChain,
        "coded" => Refusal::Coded(rest.to_string()),
        "other" => Refusal::Other(rest.to_string()),
        _ => return None,
    })
}

pub fn node_refusal(err: &str) -> Fault {
    let w = wire::parse(err.as_bytes());
    let r = refusal_here(err, w.as_ref());
    let code = match w.as_ref().and_then(|x| x.member("code")).map(|c| &c.body) {
        Some(Body::Num(n)) => n.clone(),
        _ => "?".to_string(),
    };
    let message = w.as_ref().and_then(|x| x.member("message")).and_then(|m| m.as_str()).map_or_else(|| err.to_string(), str::to_string);
    let mut text = format!("{} 码 {code}:{message}", word(&r));
    if r == Refusal::Reverted {
        if let Some(said) = said::reverted(err) {
            text.push_str(&format!(" · {}", evidence(&said)));
        }
        match revert_bytes(err) {
            Some(b) => {
                if let Some(name) = contract_error_in(&b) {
                    text.push_str(&format!(" · {SAID_CONTRACT}{name}"));
                }
            }
            None => text.push_str(&format!(" · {SAID_NO_DATA}")),
        }
    }
    let chain_range = code.parse::<i64>().ok().is_some_and(|c| c == 3 || (-32099..=-32000).contains(&c));
    let execution = match &r {
        Refusal::Coded(_) => chain_range,
        other => other.about_the_call(),
    };
    if execution { Fault::Execution(text) } else { Fault::Endpoint(text) }
}

pub const SAID_CONTRACT: &str = "contract error: ";
pub const SAID_NO_DATA: &str = "the node gave no revert data";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contract {
    Named(&'static str),
    NoData,
}

fn revert_bytes(err: &str) -> Option<Vec<u8>> {
    let w = wire::parse(err.as_bytes())?;
    let data = w.member("data")?;
    let text = data.as_str().or_else(|| data.member("data").and_then(|d| d.as_str()))?;
    eravon::hexfmt::decode(text.trim())
}

pub fn contract_error_in(b: &[u8]) -> Option<&'static str> {
    let sel: [u8; 4] = b.get(..4)?.try_into().ok()?;
    let name = eravon_literals::contract::name_of(&sel)?;
    if name != eravon_literals::contract::CALL_FAILED {
        return Some(name);
    }
    let body = &b[4..];
    let word = |at: usize| -> Option<usize> {
        let w = body.get(at..at.checked_add(32)?)?;
        w[..24].iter().all(|x| *x == 0).then(|| u64::from_be_bytes(w[24..].try_into().unwrap_or([0; 8]))).and_then(|n| usize::try_from(n).ok())
    };
    let inner = (|| {
        let off = word(32)?;
        let len = word(off)?;
        let start = off.checked_add(32)?;
        body.get(start..start.checked_add(len)?)
    })();
    Some(inner.and_then(contract_error_in).unwrap_or(name))
}

pub fn contract_said(detail: &str) -> Option<Contract> {
    if let Some((_, rest)) = detail.rsplit_once(SAID_CONTRACT) {
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        return eravon_literals::contract::known(&name).map(Contract::Named);
    }
    detail.contains(SAID_NO_DATA).then_some(Contract::NoData)
}

pub fn contract_of(f: &Fault) -> Option<Contract> {
    match f {
        Fault::Execution(d) => contract_said(d),
        _ => None,
    }
}

pub fn refusal_here(err: &str, w: Option<&W>) -> Refusal {
    let code = w.and_then(|x| x.member("code")).and_then(|c| match &c.body {
        Body::Num(n) => n.parse::<i64>().ok(),
        _ => None,
    });
    let says_reverted = w.and_then(|x| x.member("message")).and_then(|m| m.as_str()).is_some_and(|m| m.trim_start().to_lowercase().starts_with("execution reverted"));
    if code == Some(3) || says_reverted || said::reverted(err).is_some() {
        return Refusal::Reverted;
    }
    said::refusal_of(err)
}

fn evidence(r: &Reverted) -> String {
    match r {
        Reverted::Text(t) => format!("reason: {t}"),
        Reverted::Panic(code) => match panic_meaning(*code) {
            Some(m) => format!("panic 0x{code:02x}: {m}"),
            None => format!("panic 0x{code:02x}"),
        },
        Reverted::Custom(sel, n) => {
            let named = eravon_literals::contract::name_of(sel).map(|name| format!("{name} ")).unwrap_or_default();
            format!("custom error {named}{} with {n} bytes of arguments", eravon::hexfmt::encode(sel))
        }
        Reverted::Silent => "no reason given".into(),
        Reverted::Unreadable(h) => format!("revert data not readable: {h}"),
    }
}

fn panic_meaning(code: u64) -> Option<&'static str> {
    Some(match code {
        0x00 => "generic compiler panic",
        0x01 => "assertion failed",
        0x11 => "arithmetic overflow or underflow",
        0x12 => "division or modulo by zero",
        0x21 => "conversion to an enum out of range",
        0x22 => "storage byte array incorrectly encoded",
        0x31 => "pop on an empty array",
        0x32 => "array index out of bounds",
        0x41 => "too much memory allocated",
        0x51 => "call to a zero-initialized function",
        _ => return None,
    })
}

pub fn of_trouble(node: &NodeAt, t: Trouble) -> Fault {
    match t {
        Trouble::Node(e) => node_refusal(&e),
        Trouble::Transport(b) => match said::refusal(&Trouble::Transport(b.clone())) {
            Some(r) => Fault::Endpoint(format!("{} {}", word(&r), b.evidence())),
            None => match b {
                Broke::NotJson => Fault::Endpoint(format!("malformed {node} {}", b.evidence())),
                Broke::Shapeless { .. } => Fault::Endpoint(format!("malformed {}", b.evidence())),
                Broke::ReceiptNotKept { node, block } => Fault::Endpoint(format!("not-kept 节点 {node} 未保存块 {block} 里这笔交易的回执")),
                _ => Fault::Transport(b.evidence()),
            },
        },
    }
}

pub fn refusal(f: &Fault) -> Option<Refusal> {
    let (Fault::Execution(d) | Fault::Endpoint(d)) = f else { return None };
    let (first, rest) = d.split_once(' ').unwrap_or((d.as_str(), ""));
    of_word(first, rest)
}

pub fn refusal_word(name: &str, detail: &str) -> Option<Refusal> {
    let f = if name == Fault::Execution(String::new()).name() {
        Fault::Execution(detail.to_string())
    } else if name == Fault::Endpoint(String::new()).name() {
        Fault::Endpoint(detail.to_string())
    } else {
        return None;
    };
    refusal(&f)
}

pub fn reverted(f: &Fault) -> bool {
    refusal(f) == Some(Refusal::Reverted)
}

pub fn reverted_word(name: &str, detail: &str) -> bool {
    refusal_word(name, detail) == Some(Refusal::Reverted)
}
