use crate::say::{obj, say, text, Lang, Word};
use eravon_literals::json::Out;
use eravon_standard::tokens::{self, Words};

pub fn words(l: Lang) -> Words<'static> {
    if l == Lang::Zh { tokens::ZH } else { tokens::EN }
}

pub fn coin(chain: u64, token: &str, l: Lang) -> String {
    tokens::name(&tokens::current(), chain, token, &words(l))
}

#[derive(Clone, Copy, Debug)]
pub struct Coin<'a> {
    pub chain: u64,
    pub token: &'a str,
    pub decimals: Option<u64>,
    pub lang: Lang,
}

impl Coin<'_> {
    pub fn both(&self, raw: &str) -> (String, String) {
        if raw.is_empty() {
            return Default::default();
        }
        let rows = tokens::current();
        let d = tokens::decimals_of(&rows, self.chain, self.token, self.decimals);
        tokens::pair(raw, d, Some(&tokens::name(&rows, self.chain, self.token, &words(self.lang))), &words(self.lang))
    }

    pub fn shown(&self, raw: &str) -> String {
        self.both(raw).0
    }

    pub fn full(&self, raw: &str) -> String {
        self.both(raw).1
    }

    pub fn out(&self, raw: &str) -> Out {
        obj(vec![("shown", text(self.shown(raw)))])
    }
}

pub fn native(raw: &str, chain: u64, l: Lang) -> String {
    let symbol = eravon_literals::constants::network_of(chain).map_or("ETH", |n| n.native);
    tokens::pair(raw, Some(18), Some(symbol), &words(l)).0
}

pub fn lasts(secs: u64, l: Lang) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3_600, secs % 3_600 / 60);
    let parts: Vec<String> = [(d, Word::CliLastsDays), (h, Word::CliLastsHours), (m, Word::CliLastsMinutes)].into_iter().filter(|(n, _)| *n > 0).map(|(n, w)| format!("{n} {}", say(w, l).to_lowercase())).collect();
    if parts.is_empty() { format!("0 {}", say(Word::CliLastsMinutes, l).to_lowercase()) } else { parts.join(" ") }
}

pub fn dot(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a} \u{b7} {b}"),
    }
}

pub fn short(a: &str) -> String {
    tokens::short(a)
}

pub fn due(at: u64, now: u64) -> Out {
    obj(vec![("at", text(crate::when::minute(at))), ("left", Out::N(at.saturating_sub(now))), ("secs", crate::when::secs(at))])
}

pub fn row(k: impl Into<String>, v: impl Into<String>) -> Out {
    Out::A(vec![text(k), text(v)])
}

pub fn code(payload: &str) -> Out {
    if payload.is_empty() {
        return Out::Null;
    }
    match eravon_qr::make(payload.as_bytes()) {
        Ok(c) => obj(vec![("rows", Out::A(c.modules.iter().map(|r| text(r.iter().map(|b| if *b { '1' } else { '0' }).collect::<String>())).collect()))]),
        Err(_) => Out::Null,
    }
}
