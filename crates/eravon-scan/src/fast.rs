use std::collections::BTreeSet;

use eravon_chain::endpoints::Table;
use eravon_chain::transport::Transport;
use eravon_galeed::Value;
use eravon_galeed_scan::fast::{self as structural, Step};

use crate::fault::R;
use crate::ledger::{Evidence, Ledger, Reader, Untested};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Undecided {
    Unproved(Vec<String>),
    Stopped(Vec<String>),
}

#[derive(Clone, Debug)]
pub enum Fast {
    Read(Ledger),
    Undecided(Ledger, Undecided),
}

impl Fast {
    pub fn ledger(&self) -> &Ledger {
        match self {
            Fast::Read(l) | Fast::Undecided(l, _) => l,
        }
    }

    pub fn undecided(&self) -> Option<&Undecided> {
        match self {
            Fast::Read(_) => None,
            Fast::Undecided(_, u) => Some(u),
        }
    }
}

pub fn settle(read: &mut dyn FnMut(&dyn Fn(&Untested) -> bool) -> R<Ledger>, wants: &dyn Fn(&Untested) -> bool) -> R<Fast> {
    let mut more: BTreeSet<String> = BTreeSet::new();
    loop {
        let m = more.clone();
        let pick = |u: &Untested| m.contains(&u.hash) || u.bytes.as_deref().is_some_and(structural::always) || wants(u);
        let l = read(&pick)?;
        if !l.unproved.is_empty() {
            let hashes = l.unproved.clone();
            return Ok(Fast::Undecided(l, Undecided::Unproved(hashes)));
        }
        if !structural_check() {
            return Ok(Fast::Read(l));
        }
        let Some(f) = l.input() else { return Ok(Fast::Read(l)) };
        let left: Vec<structural::Untested> = l.untested.iter().map(|u| structural::Untested { hash: u.hash.clone(), bytes: u.bytes.clone() }).collect();
        let step = structural::settle(&f, &left, &|h: &str, _: Option<&[u8]>| m.contains(h));
        match step {
            Step::Read => return Ok(Fast::Read(l)),
            Step::Prove(h) => {
                let before = more.len();
                more.extend(h.iter().cloned());
                if more.len() == before {
                    return Ok(Fast::Undecided(l, Undecided::Stopped(h.into_iter().collect())));
                }
            }
        }
    }
}

fn structural_check() -> bool {
    true
}


pub fn read<T: Transport>(t: &T, table: &Table, ev: &dyn Evidence, head: u64, root: &str, basis: &Value, wants: &dyn Fn(&Untested) -> bool) -> R<Fast> {
    let mut r = Reader::over(t, table, ev, head, root, basis)?;
    settle(&mut |pick| r.judge(Some(pick), None), wants)
}

pub fn wants_entry(entry_id: &str) -> impl Fn(&Untested) -> bool + '_ {
    move |u: &Untested| u.hash.eq_ignore_ascii_case(entry_id)
}
