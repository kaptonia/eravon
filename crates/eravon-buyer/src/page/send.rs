use std::rc::Rc;
use std::time::Duration;

use eravon_chain::sending as a2send;
use eravon_standard as a1;
use eravon_watch::order::Broadcast;
use eravon_watch::send::{self as watch, Voided};

use super::check::{sw, On};
use super::out::{Leg, Went};
use crate::fault::{Fault, R};
use crate::send::{self as cost, Cost, Opts};
use crate::shared::{self, Wire};

pub const WAIT_SECS: u64 = 60;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Try {
    pub nonce: u64,
    pub tx: String,
    pub max_fee: String,
    pub priority_fee: String,
    pub gas_limit: u64,
}

pub fn name_of(chain: u64, from: &str, call: &a1::call::Call, value: &str) -> R<String> {
    let mut b = chain.to_be_bytes().to_vec();
    b.extend_from_slice(&cost::account(from)?);
    b.extend_from_slice(&cost::account(&call.to)?);
    b.extend_from_slice(&call.data);
    b.extend_from_slice(&cost::word(value)?);
    Ok(eravon::hexfmt::encode(&eravon::cryptox::sha256(&b)[..16]).trim_start_matches("0x").to_string())
}

pub struct Key([u8; 32]);

impl Key {
    pub fn new(k: [u8; 32]) -> Key {
        Key(k)
    }
}

impl Key {
    pub fn bytes(&self) -> [u8; 32] {
        self.0
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        self.0.iter_mut().for_each(|b| *b = 0);
        let _ = std::hint::black_box(&self.0);
    }
}

#[derive(Clone, Debug)]
pub struct Signed {
    pub this: Try,
    pub raw: Vec<u8>,
    pub kept: bool,
}

#[derive(Clone, Debug)]
pub enum Said {
    Went { went: Went, this: Option<Try>, over: bool },
    Signed(Box<Signed>),
    Refused { stop: Fault, this: Try, used: bool, pooled: bool },
    Short { have: String, need: String },
}

pub type Reads = Box<dyn FnMut() -> Said>;

pub enum Ask {
    Read(Reads),
    Save(Vec<Try>),
    Done(Ended),
}

#[derive(Clone, Debug)]
pub struct Ended {
    pub went: Went,
    pub this: Option<Try>,
    pub short: Option<(String, String)>,
}

enum Stage {
    Fresh,
    Keeping(Box<Signed>, Option<Try>),
    Handing(Box<Signed>, Option<Try>),
    Clearing(Ended),
    Over,
}

pub struct Sending {
    on: On,
    leg: Rc<Leg>,
    key: Rc<Key>,
    own: Rc<dyn Fn() -> Vec<(u64, String)>>,
    tries: Vec<Try>,
    wait: u64,
    stage: Stage,
}

impl Sending {
    pub fn new(on: On, leg: Leg, key: Key, tries: Vec<Try>, wait: Option<u64>, own: Rc<dyn Fn() -> Vec<(u64, String)>>) -> Sending {
        Sending { on, leg: Rc::new(leg), key: Rc::new(key), own, tries, wait: wait.unwrap_or(WAIT_SECS), stage: Stage::Fresh }
    }

    pub fn first(&mut self) -> Ask {
        let (on, leg, key, tries, wait, own) = (self.on.clone(), self.leg.clone(), self.key.clone(), self.tries.clone(), self.wait, self.own.clone());
        Ask::Read(Box::new(move || {
            let w = on.wire();
            let said = if tries.is_empty() { signed(&w, &leg, &key, &leg.opts, &own(), true) } else { again(&w, &leg, &key, &tries, wait, &own()) };
            said.unwrap_or_else(not)
        }))
    }

    pub fn said(&mut self, said: Said) -> Ask {
        match (std::mem::replace(&mut self.stage, Stage::Over), said) {
            (Stage::Fresh, Said::Signed(s)) => {
                let last = self.tries.last().cloned();
                if !s.kept {
                    return self.hands(s, last);
                }
                let mut all = self.tries.clone();
                all.push(s.this.clone());
                self.stage = Stage::Keeping(s, last);
                Ask::Save(all)
            }
            (Stage::Handing(_, last), Said::Refused { stop, this, used, pooled }) => {
                let fresh = last.is_none();
                let same = last.as_ref().is_some_and(|l| l.tx == this.tx);
                let stop = match last {
                    Some(l) if pooled => Fault::TxNotYet { tx_hash: l.tx, waited: 0 },
                    _ => stop,
                };
                let ended = Ended { went: Went::Not(stop), this: Some(this.clone()), short: None };
                if fresh && used || !fresh && pooled && !same {
                    self.tries.retain(|t| t.tx != this.tx);
                    self.stage = Stage::Clearing(ended);
                    return Ask::Save(self.tries.clone());
                }
                Ask::Done(ended)
            }
            (_, Said::Went { went, this, over }) => {
                let ended = Ended { went, this, short: None };
                if over {
                    self.tries.clear();
                    self.stage = Stage::Clearing(ended);
                    return Ask::Save(Vec::new());
                }
                Ask::Done(ended)
            }
            (_, Said::Short { have, need }) => Ask::Done(Ended { went: Went::Not(cost::fee_short(self.on.table.on, &have, &need)), this: None, short: Some((have, need)) }),
            (_, Said::Refused { stop, this, .. }) => Ask::Done(Ended { went: Went::Not(stop), this: Some(this), short: None }),
            (_, Said::Signed(_)) => Ask::Done(Ended { went: Went::Not(Fault::State(String::new())), this: None, short: None }),
        }
    }

    pub fn saved(&mut self, took: bool) -> Ask {
        match std::mem::replace(&mut self.stage, Stage::Over) {
            Stage::Keeping(s, last) if took => {
                self.tries.push(s.this.clone());
                self.hands(s, last)
            }
            Stage::Keeping(s, _) => Ask::Done(Ended { went: Went::Not(Fault::Named { name: E_UNKEPT, why: format!("{} was signed and could not be kept; not a byte of it was handed over", s.this.tx) }), this: None, short: None }),
            Stage::Clearing(ended) => Ask::Done(ended),
            _ => Ask::Done(Ended { went: Went::Not(Fault::State(String::new())), this: None, short: None }),
        }
    }

    fn hands(&mut self, s: Box<Signed>, last: Option<Try>) -> Ask {
        let (on, this, raw, wait) = (self.on.clone(), s.this.clone(), s.raw.clone(), self.wait);
        self.stage = Stage::Handing(s, last);
        Ask::Read(Box::new(move || handed(&on.wire(), &this, &raw, wait)))
    }
}

pub const E_UNKEPT: &str = "E_WEB_STORE";

fn not(f: Fault) -> Said {
    Said::Went { went: Went::Not(f), this: None, over: false }
}

fn landed(r: &a2send::Receipt, this: &Try) -> Said {
    let went = if r.status == 1 { Went::Mined(this.tx.clone()) } else { Went::Reverted(this.tx.clone()) };
    Said::Went { went, this: Some(this.clone()), over: true }
}

fn waited(w: &Wire, this: &Try, secs: u64) -> Said {
    if secs == 0 {
        return Said::Went { went: Went::Unknown { tx: this.tx.clone(), why: NOT_WAITED.into() }, this: Some(this.clone()), over: false };
    }
    let f = match a2send::await_receipt_within(&w.t, &w.table, &this.tx, Duration::from_secs(secs)) {
        Ok(Some(r)) => return landed(&r, this),
        Ok(None) => Fault::TxNotYet { tx_hash: this.tx.clone(), waited: secs },
        Err(f) => cost::unheard(&this.tx, f),
    };
    let why = match &f {
        Fault::Unconfirmed { why, .. } => why.clone(),
        f => f.detail(),
    };
    Said::Went { went: Went::Unknown { tx: this.tx.clone(), why }, this: Some(this.clone()), over: false }
}

const NOT_WAITED: &str = "没等收据(--wait 0)";

fn handed(w: &Wire, this: &Try, raw: &[u8], wait: u64) -> Said {
    match a2send::send_everywhere_said(&w.t, &w.table, raw, &this.tx) {
        Ok(_) => waited(w, this, wait),
        Err(a2send::Unsent::Refused(each)) => {
            let stop = cost::refused_by(&this.tx, &each);
            let (used, pooled) = match &stop {
                Fault::Refused { used, why, .. } => (*used, cost::still_pooled(why)),
                _ => (false, false),
            };
            Said::Refused { stop, this: this.clone(), used, pooled }
        }
        Err(a2send::Unsent::Failed(f)) => Said::Went { went: Went::Not(cost::unheard(&this.tx, f)), this: Some(this.clone()), over: false },
    }
}

fn again(w: &Wire, leg: &Leg, key: &Key, tries: &[Try], wait: u64, own: &[(u64, String)]) -> R<Said> {
    let Some(last) = tries.last() else { return signed(w, leg, key, &leg.opts, own, true) };
    eravon_chain::read::ahead_receipts(&w.t, &w.table, &tries.iter().map(|t| t.tx.clone()).collect::<Vec<_>>());
    for t in tries {
        match a2send::receipt(&w.t, &w.table, &t.tx).map_err(|f| cost::unheard(&t.tx, f)) {
            Ok(None) => {}
            Ok(Some(r)) => return Ok(landed(&r, t)),
            Err(Fault::Unconfirmed { why, .. }) => return Ok(Said::Went { went: Went::Unknown { tx: t.tx.clone(), why }, this: Some(t.clone()), over: false }),
            Err(f) => return Err(f),
        }
    }
    for t in tries {
        let (held, _) = eravon_chain::read::transaction(&w.t, &w.table, &t.tx).map_err(|f| cost::unheard(&t.tx, f))?;
        if !matches!(held, eravon_literals::json::In::Null) {
            return Ok(waited(w, t, wait));
        }
    }
    let at = Broadcast { nonce: last.nonce, max_fee: last.max_fee.clone(), priority_fee: last.priority_fee.clone(), gas_limit: last.gas_limit };
    match watch::void_check(&leg.from, &sw(w), &last.tx, &at).map_err(|(token, why)| Fault::Down { layer: "S4", token, why })? {
        Voided::Void => Ok(Said::Went { went: Went::Not(Fault::SentVoid { tx_hash: last.tx.clone(), nonce: last.nonce }), this: Some(last.clone()), over: true }),
        Voided::Held(why) => Err(Fault::Down { layer: "S4", token: watch::NOT_VOID.to_string(), why }),
        Voided::Unused { .. } => {
            let o = &leg.opts;
            let now = match &o.fees {
                Some(given) => given.clone(),
                None => {
                    let (head, _) = eravon_chain::read::height(&w.t, &w.table)?;
                    let (cap, tip, _) = cost::fees(o, w, head)?;
                    (cost::dec(&cap), cost::dec(&tip))
                }
            };
            let (fees, no_higher) = cost::again_of((&last.max_fee, &last.priority_fee), (&now.0, &now.1))?;
            let gas_limit = o.gas_limit.unwrap_or(last.gas_limit);
            let o = Opts { nonce: Some(last.nonce), fees: Some(fees), gas_limit: Some(gas_limit), gas_source: Some(if o.gas_limit.is_some() { o.gas_from() } else { cost::GAS_RECORD }), ..o.clone() };
            signed(w, leg, key, &o, own, !(no_higher && gas_limit == last.gas_limit))
        }
    }
}

pub fn over(on: &On, from: &str, tries: &[Try]) -> bool {
    let w = on.wire();
    if tries.iter().any(|t| matches!(a2send::receipt(&w.t, &w.table, &t.tx), Ok(Some(_)))) {
        return true;
    }
    tries.iter().all(|t| {
        let at = Broadcast { nonce: t.nonce, max_fee: t.max_fee.clone(), priority_fee: t.priority_fee.clone(), gas_limit: t.gas_limit };
        watch::void_check(from, &sw(&w), &t.tx, &at) == Ok(Voided::Void)
    })
}

fn signed(w: &Wire, leg: &Leg, key: &Key, o: &Opts, own: &[(u64, String)], kept: bool) -> R<Said> {
    let value = cost::word(&leg.value)?;
    a1::gate::sender_current(&w.t, &w.table, &leg.from, &leg.call)?;
    let c = cost::cost(w, &leg.from, &leg.call, &leg.value, o)?;
    if !c.covered() {
        return Ok(Said::Short { have: c.balance, need: c.need });
    }
    let Cost { gas_limit, max_fee, priority_fee, .. } = c;
    let nonce = match o.nonce {
        Some(n) => match a2send::nonce_gap(&w.t, &w.table, &leg.from, own, n) {
            Ok(Some(g)) => return Err(Fault::Down { layer: "S4", token: watch::NONCE_GAP.into(), why: watch::gap_says(&g) }),
            _ => n,
        },
        None => a2send::next_nonce(&w.t, &w.table, &leg.from, own)?,
    };
    let tx = a1::tx::assemble(w.chain_id, nonce, &priority_fee, &max_fee, gas_limit, &leg.call.to, &value, &leg.call.data)?;
    let sig = a1::order::bytes_of("签名", &shared::sign(&key.0, &tx.digest())?)?;
    let raw = tx.raw(&sig)?;
    let this = Try { nonce, tx: eravon_chain::seam::hex_of(&tx.hash(&sig)?), max_fee: cost::dec(&max_fee), priority_fee: cost::dec(&priority_fee), gas_limit };
    Ok(Said::Signed(Box::new(Signed { this, raw, kept })))
}
