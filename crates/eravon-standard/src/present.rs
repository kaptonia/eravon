use eravon_chain as a2;
use eravon_chain::endpoints::Table;
use eravon_chain::transport::Transport;
use eravon_literals::constants as k7;
use eravon_vault::chainx::Checked;

use crate::abi::{self, Ty, Val};
use crate::chain::{self, TokenProbe};
use crate::multi::{self, Ask};
use crate::{call, order, sol};

pub use eravon_vault::own::STANDARD_REGISTRY as ANCHORS;

pub fn anchors_from(chain_id: u64, registry: &str) -> Option<u64> {
    eravon_vault::deploy::KNOWN.iter().filter(|d| d.chain_id == chain_id && d.registry.eq_ignore_ascii_case(registry)).map(|d| d.from_block).min()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contract {
    Deployer,
    Multicall,
    Standard,
    Panel,
    Verifier,
    Board,
    Book,
    Registry,
    Token,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    CodeAt,
    Pinned(&'static str),
    Coin,
}

impl Contract {
    pub const ALL: [Contract; 9] = [
        Contract::Deployer,
        Contract::Multicall,
        Contract::Standard,
        Contract::Panel,
        Contract::Verifier,
        Contract::Board,
        Contract::Book,
        Contract::Registry,
        Contract::Token,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Contract::Deployer => "deployer",
            Contract::Multicall => "multicall",
            Contract::Standard => "standard",
            Contract::Panel => "panel",
            Contract::Verifier => "verifier",
            Contract::Board => "board",
            Contract::Book => "book",
            Contract::Registry => "registry",
            Contract::Token => "token",
        }
    }

    pub fn at(self) -> Option<&'static str> {
        match self {
            Contract::Deployer => Some(k7::PUBLIC_DEPLOYER),
            Contract::Multicall => k7::MULTICALL3.get().copied(),
            Contract::Standard => Some(k7::STANDARD_TABLE.logic),
            Contract::Panel => Some(k7::PANEL),
            Contract::Verifier => Some(k7::VERIFIER),
            Contract::Board => Some(k7::BOARD),
            Contract::Book => Some(k7::SUCCESSION_BOOK),
            Contract::Registry => Some(k7::judge_registry()),
            Contract::Token => None,
        }
    }

    pub fn way(self) -> Way {
        match self {
            Contract::Panel => Way::Pinned(k7::PANEL_CODE_HASH),
            Contract::Verifier => Way::Pinned(k7::VERIFIER_CODE_HASH),
            Contract::Board => Way::Pinned(k7::BOARD_CODE_HASH),
            Contract::Book => Way::Pinned(k7::BOOK_CODE_HASH),
            Contract::Token => Way::Coin,
            _ => Way::CodeAt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    NoCode,
    NotPinned,
    NotToken,
    NoDecimals,
    OtherChain,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub contract: Contract,
    pub at: String,
    pub checked: Checked,
    pub lack: Option<Lack>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presence {
    pub verdicts: Vec<Verdict>,
    pub guild_lane: Option<bool>,
    pub block_ms: Option<u64>,
    pub decimals: Vec<(String, u8)>,
}

impl Presence {
    pub fn passed(&self) -> bool {
        self.verdicts.iter().all(|v| v.checked.passed())
    }

    pub fn missing(&self) -> Vec<&Verdict> {
        self.verdicts.iter().filter(|v| !v.checked.passed()).collect()
    }
}

pub const LANE_BACK: u64 = 8;
pub const LANE_POINTS: u64 = 3;
pub const PACE_SPAN: u64 = 32;

pub fn check<T: Transport>(t: &T, table: &Table, tokens: &[String]) -> Presence {
    check_each(t, table, tokens, &|_| {})
}

pub fn check_each<T: Transport>(t: &T, table: &Table, tokens: &[String], done: &dyn Fn(usize)) -> Presence {
    crate::mark::mark(crate::mark::FEATURE);
    let mut verdicts = Vec::new();
    let mut decimals = Vec::new();
    for (i, c) in Contract::ALL.into_iter().enumerate() {
        match (c.way(), c.at()) {
            (Way::Coin, _) => verdicts.extend(coins(t, table, tokens, &mut decimals)),
            (Way::CodeAt, Some(at)) => verdicts.push(code_at(t, table, c, at)),
            (Way::Pinned(pin), Some(at)) => verdicts.push(pinned(table, c, at, pin)),
            (_, None) => verdicts.push(Verdict { contract: c, at: String::new(), checked: Checked::NoContract, lack: Some(Lack::NoCode) }),
        }
        done(i + 1);
    }
    Presence { verdicts, guild_lane: guild_lane(t, table), block_ms: block_ms(t, table), decimals }
}

fn lack_of(c: &Checked) -> Option<Lack> {
    match c {
        Checked::Pass(_) => None,
        Checked::NoContract => Some(Lack::NoCode),
        Checked::NotPinned => Some(Lack::NotPinned),
        Checked::OtherChain(_) => Some(Lack::OtherChain),
        Checked::Down(_) => Some(Lack::Down),
    }
}

fn of_fault(f: &a2::fault::Fault) -> Checked {
    match f {
        a2::fault::Fault::WrongChain(d) => Checked::OtherChain(d.clone()),
        _ => Checked::Down(Vec::new()),
    }
}

fn code_at<T: Transport>(t: &T, table: &Table, c: Contract, at: &str) -> Verdict {
    let checked = match a2::read::code(t, table, at, a2::seam::TAG_LATEST) {
        Ok((code, _)) if code.is_empty() => Checked::NoContract,
        Ok((_, r)) => Checked::Pass(r.endpoints.max(1)),
        Err(e) => of_fault(&e),
    };
    Verdict { contract: c, at: at.to_ascii_lowercase(), lack: lack_of(&checked), checked }
}

fn pinned(table: &Table, c: Contract, at: &str, pin: &str) -> Verdict {
    let addr = order::addr_of("合约", at).unwrap_or([0u8; 20]);
    let nodes: Vec<String> = table.list.iter().filter(|n| a2::rest::of_lane(n).is_none()).cloned().collect();
    let checked = eravon_vault::chainx::contract_check(table.on, &addr, &nodes, &pin.to_ascii_lowercase());
    Verdict { contract: c, at: at.to_ascii_lowercase(), lack: lack_of(&checked), checked }
}

fn coins<T: Transport>(t: &T, table: &Table, tokens: &[String], read: &mut Vec<(String, u8)>) -> Vec<Verdict> {
    if tokens.is_empty() {
        return vec![Verdict { contract: Contract::Token, at: String::new(), checked: Checked::NoContract, lack: Some(Lack::NotToken) }];
    }
    tokens
        .iter()
        .map(|at| {
            let (checked, lack) = match chain::token_probe(t, table, at) {
                TokenProbe::Decimals { single, decimals } => {
                    read.push((at.to_ascii_lowercase(), decimals));
                    (Checked::Pass(if single { 1 } else { table.len() }), None)
                }
                TokenProbe::NoCode => (Checked::NoContract, Some(Lack::NotToken)),
                TokenProbe::NoDecimals => (Checked::NoContract, Some(Lack::NoDecimals)),
                TokenProbe::Unreachable(why) if why.starts_with("E_CHAIN_WRONG") => (Checked::OtherChain(why), Some(Lack::OtherChain)),
                TokenProbe::Unreachable(_) => (Checked::Down(Vec::new()), Some(Lack::Down)),
            };
            Verdict { contract: Contract::Token, at: at.to_ascii_lowercase(), checked, lack }
        })
        .collect()
}

fn uint_of(b: &[u8]) -> Option<u64> {
    abi::decode(&[Ty::Uint], b).ok()?.first()?.small().ok()
}

fn hash_of(b: &[u8]) -> Option<String> {
    let v = abi::decode(&[Ty::B32], b).ok()?;
    Some(order::hex_of(&v.first()?.word().ok()?))
}

fn header_hash<T: Transport>(t: &T, table: &Table, n: u64) -> Option<String> {
    let (b, _) = a2::read::block_by_number(t, table, n).ok()?;
    b.get("hash").and_then(|x| x.as_str()).map(str::to_ascii_lowercase)
}

pub fn guild_lane<T: Transport>(t: &T, table: &Table) -> Option<bool> {
    let to = k7::MULTICALL3.get().copied()?;
    let (head, _) = a2::read::height(t, table).ok()?;
    let n = head.checked_sub(LANE_BACK).filter(|n| *n > LANE_POINTS)?;
    let mut asks = vec![Ask { to: to.to_string(), data: call::view(sol::MULTICALL3_BLOCK_NUMBER).ok()? }];
    for i in 1..=LANE_POINTS {
        asks.push(Ask { to: to.to_string(), data: call::with(sol::MULTICALL3_BLOCK_HASH, &[Val::u64(n - i)]).ok()? });
    }
    let got = multi::read(t, table, &asks, &a2::seam::quantity(n)).ok()??;
    let said = |i: usize| got.value.get(i).cloned().flatten();
    if uint_of(&said(0)?)? != n {
        return None;
    }
    for i in 1..=LANE_POINTS {
        let inside = hash_of(&said(i as usize)?)?;
        if header_hash(t, table, n - i)? != inside {
            return None;
        }
    }
    Some(true)
}

pub fn block_ms<T: Transport>(t: &T, table: &Table) -> Option<u64> {
    let (head, _) = a2::read::height(t, table).ok()?;
    let top = head.checked_sub(LANE_BACK)?;
    let low = top.checked_sub(PACE_SPAN)?;
    let mut stamps = Vec::new();
    for b in low..=top {
        let (h, _) = a2::read::block_by_number(t, table, b).ok()?;
        stamps.push(a2::seam::read_quantity(h.get("timestamp").and_then(|x| x.as_str())?).ok()?);
    }
    pace_of(&stamps)
}

pub fn pace_of(stamps: &[u64]) -> Option<u64> {
    let gaps: Vec<u64> = stamps.windows(2).map(|w| w[1].checked_sub(w[0])).collect::<Option<Vec<u64>>>()?;
    if gaps.is_empty() {
        return None;
    }
    let zero = gaps.iter().filter(|g| **g == 0).count();
    if zero * 2 > gaps.len() {
        let span = stamps.last()?.checked_sub(*stamps.first()?)?;
        return Some(span.checked_mul(1000)? / gaps.len() as u64).filter(|ms| *ms > 0);
    }
    gaps.iter().copied().filter(|g| *g > 0).min()?.checked_mul(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nine_kinds_are_checked_three_ways_at_the_constant_addresses() {
        assert_eq!(Contract::ALL.len(), 9);
        let pinned: Vec<Contract> = Contract::ALL.iter().copied().filter(|c| matches!(c.way(), Way::Pinned(_))).collect();
        assert_eq!(pinned, vec![Contract::Panel, Contract::Verifier, Contract::Board, Contract::Book]);
        let code_at: Vec<Contract> = Contract::ALL.iter().copied().filter(|c| c.way() == Way::CodeAt).collect();
        assert_eq!(code_at, vec![Contract::Deployer, Contract::Multicall, Contract::Standard, Contract::Registry]);
        assert_eq!(Contract::Token.way(), Way::Coin);
        assert_eq!(Contract::Token.at(), None, "a settlement token has no constant address");
        assert_eq!(Contract::Registry.at(), Some(k7::judge_registry()));
        assert_eq!(Contract::Standard.at(), Some(k7::STANDARD_TABLE.logic));
        for c in Contract::ALL.iter().filter(|c| **c != Contract::Token) {
            assert!(c.at().is_some_and(|a| a.len() == 42), "{} stands at a constant address", c.word());
        }
        for c in pinned {
            let Way::Pinned(h) = c.way() else { unreachable!() };
            assert!(h.len() == 66 && h.starts_with("0x"), "{} is pinned by its code hash", c.word());
        }
    }

    #[test]
    fn the_pace_is_the_slot_and_a_missed_slot_does_not_raise_it() {
        let slots = |gaps: &[u64]| gaps.iter().fold(vec![1_700_000_000u64], |mut v, g| { v.push(v.last().unwrap() + g); v });
        assert_eq!(pace_of(&slots(&[12; 32])), Some(12_000));
        assert_eq!(pace_of(&slots(&[12, 24, 12, 36, 12, 12])), Some(12_000), "missed slots leave the slot length");
        assert_eq!(pace_of(&slots(&[2; 32])), Some(2_000));
        assert_eq!(pace_of(&slots(&[0, 0, 1, 0, 0, 0, 1, 0])), Some(250), "mostly zero gaps: the span over the blocks");
        assert_eq!(pace_of(&slots(&[0, 0, 0])), None, "no time passed: not measured");
        assert_eq!(pace_of(&[1_700_000_000]), None, "one block: not measured");
        assert_eq!(pace_of(&[1_700_000_012, 1_700_000_000]), None, "time going back: not measured");
    }

    #[test]
    fn a_check_passes_only_when_every_kind_passed() {
        let v = |c: Contract, checked: Checked| Verdict { contract: c, at: String::new(), lack: lack_of(&checked), checked };
        let all: Vec<Verdict> = Contract::ALL.iter().map(|c| v(*c, Checked::Pass(2))).collect();
        assert!(Presence { verdicts: all.clone(), guild_lane: None, block_ms: None, decimals: Vec::new() }.passed());
        for (i, c) in Contract::ALL.iter().enumerate() {
            let mut one = all.clone();
            one[i] = v(*c, Checked::NoContract);
            let p = Presence { verdicts: one, guild_lane: Some(true), block_ms: Some(12_000), decimals: Vec::new() };
            assert!(!p.passed());
            assert_eq!(p.missing().iter().map(|m| m.contract).collect::<Vec<_>>(), vec![*c], "the one missing is named");
        }
        assert_eq!(lack_of(&Checked::NotPinned), Some(Lack::NotPinned));
        assert_eq!(lack_of(&Checked::Pass(1)), None);
    }
}
