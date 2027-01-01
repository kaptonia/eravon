use crate::reads::Heard;
use crate::say::{arr_of, bool_of, str_of};
use crate::web::{Go, Reply, Web};
use eravon_literals::json::{read_raw, Raw};
use eravon_web_post::{Move as Moved, What};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub to: String,
    pub value: String,
    pub data: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Sent(Vec<String>),
    Refused,
    WrongChain,
    Account,
    Silent,
}

#[derive(Clone, Debug, Default)]
pub struct Purse {
    pub here: bool,
    pub whole_on: Vec<u64>,
    pub who: Option<String>,
}

fn read(h: Heard) -> Said {
    let Heard::Said(200, body) = h else { return Said::Silent };
    let Ok(v) = read_raw(&body) else { return Said::Silent };
    let sent: Vec<String> = arr_of(&v, "sent").iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    match str_of(&v, "why").as_deref() {
        None if !sent.is_empty() => Said::Sent(sent),
        _ if !sent.is_empty() => Said::Sent(sent),
        Some("refused") => Said::Refused,
        Some("chain") => Said::WrongChain,
        Some("account") => Said::Account,
        _ => Said::Silent,
    }
}

impl Web {
    pub(crate) fn purse_here(&self) -> bool {
        self.purse.here
    }

    pub(crate) fn purse_whole(&self, chain: u64) -> bool {
        self.purse.here && self.purse.whole_on.contains(&chain)
    }

    pub(crate) fn purse_said(&mut self, args: &Raw) -> Go {
        self.purse = Purse { here: bool_of(args, "here").unwrap_or(false), whole_on: arr_of(args, "whole").iter().filter_map(|c| c.as_u64().or_else(|| c.as_str()?.parse().ok())).collect(), who: str_of(args, "who") };
        Go::Done(Reply::stay())
    }

    pub(crate) fn asks_purse(&mut self, chain: u64, moves: Vec<Move>, then: impl FnOnce(&mut Web, Said) + 'static) -> u64 {
        self.asks_purse_from(chain, moves, None, then)
    }

    pub(crate) fn asks_purse_from(&mut self, chain: u64, moves: Vec<Move>, from: Option<String>, then: impl FnOnce(&mut Web, Said) + 'static) -> u64 {
        let whole = moves.len() > 1;
        let moves = moves.into_iter().map(|m| Moved { to: m.to, value: m.value, data: m.data }).collect();
        self.asks(What::Purse { chain, moves, whole, from }, move |w, h| then(w, read(h)))
    }
}
