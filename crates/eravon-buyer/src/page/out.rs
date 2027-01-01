use std::cell::RefCell;

use eravon_chain::sending::Receipt;
use eravon_standard::call::Call;

use crate::fault::{Fault, R};
use crate::send::{Delivered, Opts, Sender, GAS_RECORD};
use crate::shared::Wire;
use crate::tx::Tag;

pub const LEG: &str = "E_WEB_LEG";

pub const MOVED: &str = "E_P6_STALE";

#[derive(Clone, Debug)]
pub struct Leg {
    pub from: String,
    pub call: Call,
    pub value: String,
    pub opts: Opts,
    pub tag: Option<Tag>,
}

#[derive(Clone, Debug)]
pub enum Went {
    Mined(String),
    Reverted(String),
    Unknown { tx: String, why: String },
    Not(Fault),
}

impl Went {
    fn delivered(&self) -> R<Delivered> {
        let of = |tx: &str, receipt: R<Option<Receipt>>| Delivered {
            tx_hash: tx.to_string(),
            endpoint: eravon_chain::seam::NodeAt::new(String::new()),
            receipt,
            nonce: 0,
            gas_limit: 0,
            fee_source: GAS_RECORD,
            gas_source: GAS_RECORD,
            max_fee: String::new(),
            priority_fee: String::new(),
            value: "0".into(),
            closing: None,
        };
        let landed = |tx: &str, status: u64| of(tx, Ok(Some(Receipt { tx_hash: tx.to_string(), block: 0, status, gas_used: 0, contract: String::new(), index: None })));
        match self {
            Went::Mined(tx) => Ok(landed(tx, 1)),
            Went::Reverted(tx) => Ok(landed(tx, 0)),
            Went::Unknown { tx, why } => Ok(of(tx, Err(Fault::Unconfirmed { tx_hash: tx.clone(), why: why.clone() }))),
            Went::Not(f) => Err(f.clone()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Gone {
    pub call: Call,
    pub went: Went,
}

struct Acting {
    done: Vec<Gone>,
    seen: Option<Vec<Leg>>,
    at: usize,
    want: Option<Leg>,
    key: Option<[u8; 32]>,
}

impl Drop for Acting {
    fn drop(&mut self) {
        if let Some(k) = self.key.as_mut() {
            k.iter_mut().for_each(|b| *b = 0);
            let _ = std::hint::black_box(&k);
        }
    }
}

thread_local! {
    static ACTING: RefCell<Option<Acting>> = const { RefCell::new(None) };
}

pub fn acting<T>(done: &[Gone], key: Option<[u8; 32]>, work: impl FnOnce() -> T) -> (T, Option<Leg>) {
    ACTING.set(Some(Acting { done: done.to_vec(), seen: None, at: 0, want: None, key }));
    let said = work();
    let leg = ACTING.with(|a| a.borrow_mut().take()).and_then(|mut a| a.want.take());
    (said, leg)
}

pub fn counting<T>(key: Option<[u8; 32]>, work: impl FnOnce() -> T) -> (T, Vec<Leg>) {
    ACTING.set(Some(Acting { done: Vec::new(), seen: Some(Vec::new()), at: 0, want: None, key }));
    let said = work();
    let legs = ACTING.with(|a| a.borrow_mut().take()).and_then(|mut a| a.seen.take()).unwrap_or_default();
    (said, legs)
}

pub(crate) fn key() -> Option<[u8; 32]> {
    ACTING.with(|a| a.borrow().as_ref().and_then(|a| a.key))
}

fn leg(from: &str, call: &Call, value: &str, opts: &Opts, tag: Option<&Tag>) -> R<Delivered> {
    let this = || Leg { from: from.to_string(), call: call.clone(), value: value.to_string(), opts: opts.clone(), tag: tag.cloned() };
    let gone = ACTING.with(|a| {
        let mut a = a.borrow_mut();
        let a = a.as_mut()?;
        if let Some(seen) = a.seen.as_mut() {
            seen.push(this());
            return Some(None);
        }
        let gone = a.done.get(a.at).cloned();
        match gone {
            Some(g) => {
                a.at += 1;
                Some(Some(g))
            }
            None => {
                a.want.get_or_insert_with(this);
                None
            }
        }
    });
    match gone {
        Some(Some(g)) if g.call != *call => Err(Fault::Named { name: MOVED, why: String::new() }),
        Some(Some(g)) => {
            eravon_chain::book::turns();
            g.went.delivered()
        }
        Some(None) => Went::Mined(String::new()).delivered(),
        None => Err(Fault::Named { name: LEG, why: String::new() }),
    }
}

pub fn deliver_key(_key_of: &dyn Fn() -> R<[u8; 32]>, o: &Opts, _w: &Wire, from: Sender<'_>, call: &Call, value: &str) -> R<Delivered> {
    leg(from.who, call, value, o, None)
}

pub fn landed(_w: &Wire, _block: u64) {}

#[derive(Clone, Copy, Debug)]
pub struct Keep<'a> {
    pub data: &'a str,
    pub writer: &'a str,
    pub owner: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub token: String,
    pub detail: String,
}

#[allow(clippy::too_many_arguments)]
pub fn post(_k: &Keep<'_>, _w: &Wire, from: &str, _key_of: &dyn Fn() -> R<[u8; 32]>, o: &Opts, call: &Call, value: &str, tag: &Tag) -> Result<String, Refused> {
    let d = leg(from, call, value, o, Some(tag)).map_err(|f| Refused { token: f.name().to_string(), detail: f.detail() })?;
    d.outcome().map_err(|(token, detail)| Refused { token, detail })
}
