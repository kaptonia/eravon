use eravon::json::Value;
use eravon_chain::sending as a2send;
use eravon_literals::json::Out;
use eravon_standard as a1;

use crate::fault::{Fault, R};
#[cfg(not(feature = "net"))]
use crate::page::eravon_send;
use crate::shared::Wire;

#[cfg(not(feature = "net"))]
pub use crate::page::out::{deliver_key, landed};

pub trait Flagged {
    fn opt(&self, name: &str) -> Option<String>;
    fn opt_int(&self, name: &str) -> R<Option<u64>>;
}

pub struct Delivered {
    pub tx_hash: String,
    pub endpoint: eravon_chain::seam::NodeAt,
    pub receipt: Result<Option<a2send::Receipt>, Fault>,
    pub nonce: u64,
    pub gas_limit: u64,
    pub fee_source: &'static str,
    pub gas_source: &'static str,
    pub max_fee: String,
    pub priority_fee: String,
    pub value: String,
    pub closing: Option<String>,
}

impl Delivered {
    pub fn verdict(&self) -> Verdict {
        match &self.receipt {
            Ok(Some(r)) if r.status == 1 => Verdict::Mined,
            Ok(Some(_)) => Verdict::Reverted,
            Ok(None) => Verdict::Unknown("没等收据(--wait 0)".into()),
            Err(Fault::Unconfirmed { why, .. }) => Verdict::Unknown(why.clone()),
            Err(e) => Verdict::Unknown(e.detail()),
        }
    }

    pub fn outcome(&self) -> Result<String, (String, String)> {
        match self.verdict() {
            Verdict::Mined => Ok(self.tx_hash.clone()),
            Verdict::Reverted => Err(("E_V_REVERTED".into(), format!("{} 被链回滚了", self.tx_hash))),
            Verdict::Unknown(why) => Err(("E_V_UNCONFIRMED".into(), format!("{} 发出去了而说不出成败:{why};别再发这一笔,先在链上核实", self.tx_hash))),
        }
    }
}

pub enum Verdict {
    Mined,
    Reverted,
    Unknown(String),
}

pub fn series<'a>(calls: impl IntoIterator<Item = &'a a1::call::Call>, mut one: impl FnMut(&a1::call::Call) -> R<Delivered>) -> R<Vec<String>> {
    let calls: Vec<&a1::call::Call> = calls.into_iter().collect();
    let mut sent: Vec<(String, &'static str)> = Vec::new();
    for call in calls {
        let before = sent.len();
        let stop = match one(call) {
            Err(e) => e,
            Ok(d) => match d.verdict() {
                Verdict::Mined => {
                    sent.push((d.tx_hash.clone(), "mined"));
                    continue;
                }
                Verdict::Reverted => {
                    sent.push((d.tx_hash.clone(), "reverted"));
                    Fault::Reverted { tx_hash: d.tx_hash.clone() }
                }
                Verdict::Unknown(why) => {
                    sent.push((d.tx_hash.clone(), "unconfirmed"));
                    Fault::Unconfirmed { tx_hash: d.tx_hash.clone(), why }
                }
            },
        };
        return Err(if before == 0 { stop } else { Fault::Series { sent, stop: Box::new(stop) } });
    }
    Ok(sent.into_iter().map(|(tx, _)| tx).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Via {
    #[default]
    Table,
    One(String),
}

pub const GAS_ESTIMATE: &str = "estimate";

pub const GAS_GIVEN: &str = "given";

pub const GAS_FALLBACK: &str = "fallback";

pub const GAS_RECORD: &str = "record";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Opts {
    pub gas_limit: Option<u64>,
    pub gas_source: Option<&'static str>,
    pub fees: Option<(String, String)>,
    pub wait: Option<u64>,
    pub nonce: Option<u64>,
    pub l1_fee: Option<String>,
    pub via: Via,
    pub about: Option<crate::deskops::underway::About>,
    pub whole: bool,
}

impl Opts {
    pub fn gas_from(&self) -> &'static str {
        self.gas_source.unwrap_or(if self.gas_limit.is_some() { GAS_GIVEN } else { GAS_ESTIMATE })
    }

    pub fn of(f: &impl Flagged) -> R<Opts> {
        let fees = match (f.opt("--max-fee"), f.opt("--priority-fee")) {
            (Some(m), Some(p)) => Some((m, p)),
            (None, None) => None,
            _ => return Err(Fault::Arg("--max-fee 与 --priority-fee 要两个一起给".into())),
        };
        Ok(Opts { gas_limit: f.opt_int("--gas-limit")?, gas_source: None, fees, wait: f.opt_int("--wait")?, nonce: None, l1_fee: None, via: Via::Table, about: None, whole: false })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cost {
    pub gas_limit: u64,
    pub max_fee: [u8; 32],
    pub priority_fee: [u8; 32],
    pub fee_source: &'static str,
    pub gas_source: &'static str,
    pub balance: String,
    pub need: String,
    pub l1_fee: [u8; 32],
}

impl Cost {
    pub fn covered(&self) -> bool {
        covers(&self.balance, &self.need)
    }
}

pub fn fee_short(chain_id: u64, balance: &str, need: &str) -> Fault {
    Fault::Precheck { gate: crate::fault::GATE_FEE.into(), why: format!("{}{FEE_CHAIN}{chain_id}", fee_why(eravon_literals::constants::native_of(chain_id), balance, need)) }
}

pub fn afford(w: &Wire, who: &str, call: &a1::call::Call) -> R<()> {
    let c = cost(w, who, call, "0", &Opts::default())?;
    if c.covered() { Ok(()) } else { Err(fee_short(w.chain_id, &c.balance, &c.need)) }
}

pub enum Leg<'a> {
    Call(&'a a1::call::Call),
    Capped(&'a a1::call::Call, u64),
    Later(&'a a1::call::Call, u64),
}

impl Leg<'_> {
    pub fn call(&self) -> &a1::call::Call {
        match self {
            Leg::Call(c) | Leg::Capped(c, _) | Leg::Later(c, _) => c,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub legs: Vec<Opts>,
    pub cost: Cost,
}

impl Plan {
    pub fn afford(&self, chain_id: u64) -> R<()> {
        if self.cost.covered() { Ok(()) } else { Err(fee_short(chain_id, &self.cost.balance, &self.cost.need)) }
    }

    pub fn leg(&self, i: usize) -> Opts {
        self.legs.get(i).cloned().unwrap_or_default()
    }
}

pub fn capped_gas(leg: &Leg<'_>) -> Option<u64> {
    match leg {
        Leg::Capped(call, gas) => Some(gas.saturating_add(push_room(call))),
        Leg::Later(call, work) => Some(margin(*work).saturating_add(push_room(call))),
        Leg::Call(_) => None,
    }
}


pub fn plan(w: &Wire, who: &str, legs: &[Leg<'_>], base: &Opts) -> R<Plan> {
    let Some((lead, rest)) = legs.split_first() else { return Err(Fault::Arg("没有要发的笔".into())) };
    let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(Fault::from)?;
    let capped = |leg: &Leg<'_>| capped_gas(leg);
    let from = |leg: &Leg<'_>| match (base.gas_limit, leg) {
        (Some(_), _) => base.gas_from(),
        (None, Leg::Call(_)) => GAS_ESTIMATE,
        (None, _) => GAS_FALLBACK,
    };
    let lead_o = Opts { gas_limit: base.gas_limit.or(capped(lead)), gas_source: Some(from(lead)), ..base.clone() };
    let c = cost_at(w, head, who, lead.call(), "0", &lead_o)?;
    let fees = Some((dec(&c.max_fee), dec(&c.priority_fee)));
    let pin = |leg: &Leg<'_>, gas: u64, l1: &[u8; 32]| match leg {
        Leg::Later(..) => Opts { fees: fees.clone(), ..base.clone() },
        _ => Opts { gas_limit: Some(gas), gas_source: Some(from(leg)), fees: fees.clone(), l1_fee: Some(dec(l1)), ..base.clone() },
    };
    let mut out = vec![pin(lead, c.gas_limit, &c.l1_fee)];
    let mut total = c.gas_limit;
    let mut l1_all = c.l1_fee;
    let at = eravon_chain::seam::quantity(head);
    for leg in rest {
        let gas = match (base.gas_limit, capped(leg)) {
            (Some(g), _) | (None, Some(g)) => g,
            (None, None) => limit_at(w, head, who, leg.call(), "0")?,
        };
        let l1 = l1_for(w, &at, leg.call(), &[0u8; 32], gas, &c.max_fee, &c.priority_fee, base)?;
        l1_all = add_words(&l1_all, &l1);
        total = total.saturating_add(gas);
        out.push(pin(leg, gas, &l1));
    }
    let need = most_spent(&c.max_fee, total, &[0u8; 32], &l1_all);
    let gas_source = legs.iter().map(from).find(|x| *x == GAS_FALLBACK).unwrap_or(c.gas_source);
    Ok(Plan { legs: out, cost: Cost { gas_limit: total, gas_source, need, l1_fee: l1_all, ..c } })
}

pub fn cost(w: &Wire, who: &str, call: &a1::call::Call, value: &str, o: &Opts) -> R<Cost> {
    let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(Fault::from)?;
    cost_at(w, head, who, call, value, o)
}

pub fn cost_at(w: &Wire, head: u64, who: &str, call: &a1::call::Call, value: &str, o: &Opts) -> R<Cost> {
    let value_word = word(value)?;
    let at = eravon_chain::seam::quantity(head);
    let ctx = std::sync::Arc::new((w.clone(), who.to_string(), call.clone(), value.to_string(), o.clone(), at));
    let (c1, c2, c3) = (ctx.clone(), ctx.clone(), ctx);
    let (gas_limit, (fees_got, balance)) = eravon_chain::read::both(
        move || match c1.4.gas_limit {
            Some(g) => Ok(g),
            None => limit_at(&c1.0, head, &c1.1, &c1.2, &c1.3),
        },
        move || eravon_chain::read::both(move || fees(&c2.4, &c2.0, head), move || eravon_chain::read::balance(&c3.0.t, &c3.0.table, &c3.1, &c3.5).map_err(Fault::from)),
    );
    let gas_limit = gas_limit?;
    let (max_fee, priority_fee, fee_source) = fees_got?;
    let (balance, _) = balance?;
    let l1_fee = l1_for(w, &eravon_chain::seam::quantity(head), call, &value_word, gas_limit, &max_fee, &priority_fee, o)?;
    let need = most_spent(&max_fee, gas_limit, &value_word, &l1_fee);
    Ok(Cost { gas_limit, max_fee, priority_fee, fee_source, gas_source: o.gas_from(), balance, need, l1_fee })
}

impl Delivered {
    pub fn broadcast(&self) -> eravon_watch::order::Broadcast {
        eravon_watch::order::Broadcast { nonce: self.nonce, max_fee: self.max_fee.clone(), priority_fee: self.priority_fee.clone(), gas_limit: self.gas_limit }
    }
}

pub fn pending_of(b: &eravon_watch::order::Broadcast) -> Pending {
    Pending { nonce: b.nonce, max_fee: b.max_fee.clone(), priority_fee: b.priority_fee.clone(), gas_limit: b.gas_limit }
}

#[derive(Clone, Copy, Debug)]
pub struct Sender<'a> {
    pub data: &'a str,
    pub who: &'a str,
}

pub fn account(a: &str) -> R<[u8; 20]> {
    eravon::hexfmt::decode(a.trim()).and_then(|b| b.try_into().ok()).ok_or_else(|| Fault::Arg(format!("账户要是 0x 加四十位十六进制:{a}")))
}

pub fn hash_of(tx: &str) -> R<[u8; 32]> {
    eravon::hexfmt::decode(tx.trim()).and_then(|b| b.try_into().ok()).ok_or_else(|| Fault::Arg(format!("交易号要是 0x 加六十四位十六进制:{tx}")))
}

pub fn again_of(was: (&str, &str), now: (&str, &str)) -> R<((String, String), bool)> {
    let n = |x: &str| x.parse::<u128>().map_err(|_| Fault::Arg(format!("费率要是十进制整数:{x}")));
    if n(now.0)? <= n(was.0)? && n(now.1)? <= n(was.1)? {
        return Ok(((was.0.to_string(), was.1.to_string()), true));
    }
    Ok((replacing(was, now)?, false))
}

pub fn still_pooled(why: &str) -> bool {
    let w = why.to_ascii_lowercase();
    w.contains("replacement") && w.contains("underpriced")
}

pub fn refused_by(tx_hash: &str, each: &[(eravon_chain::seam::NodeAt, eravon_chain::fault::Fault)]) -> Fault {
    let said: Vec<String> = each.iter().map(|(n, f)| format!("{n}: {}", f.detail())).collect();
    let used = each.iter().any(|(_, f)| eravon_chain::fault::refusal(f) == Some(eravon_chain::said::Refusal::NonceUsed));
    let busy = !used && each.iter().any(|(_, f)| a2send::over_rate(f)) && !each.iter().any(|(_, f)| a2send::names_what_is_wrong(f));
    Fault::Refused { tx_hash: tx_hash.to_string(), why: said.join("; "), used, busy }
}

pub fn unheard(tx_hash: &str, f: eravon_chain::fault::Fault) -> Fault {
    match f {
        eravon_chain::fault::Fault::Unconfirmed(why) => Fault::Unconfirmed { tx_hash: tx_hash.to_string(), why },
        f => Fault::Unheard { tx_hash: tx_hash.to_string(), why: format!("{}:{}", f.name(), f.detail()) },
    }
}

pub fn dec(w: &[u8; 32]) -> String {
    eravon_terms::u256::U256::from_be(w).to_dec()
}

pub const REPLACE_BUMP_PERCENT: u128 = eravon_chain::send::REPLACE_BUMP_PERCENT as u128;

pub fn replacing(old: (&str, &str), now: (&str, &str)) -> R<(String, String)> {
    let r = eravon_chain::send::Fees::replacing(fees_in(old)?, fees_in(now)?);
    Ok((r.max_fee.to_string(), r.priority.to_string()))
}

pub fn fees_in((cap, tip): (&str, &str)) -> R<eravon_chain::send::Fees> {
    let n = |x: &str| x.parse::<u64>().map_err(|_| Fault::Arg(format!("费率要是十进制整数:{x}")));
    Ok(eravon_chain::send::Fees { max_fee: n(cap)?, priority: n(tip)?, gas_limit: 0, from_chain: true, data: 0 })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub nonce: u64,
    pub max_fee: String,
    pub priority_fee: String,
    pub gas_limit: u64,
}

pub fn replacement(w: &Wire, at: &Pending) -> R<Opts> {
    let f = eravon_chain::gas::suggested_fees(&w.t, &w.table)?;
    let fees = replacing((&at.max_fee, &at.priority_fee), (&f.cap, &f.tip))?;
    Ok(Opts { gas_limit: Some(at.gas_limit), gas_source: Some(GAS_RECORD), fees: Some(fees), wait: None, nonce: Some(at.nonce), l1_fee: None, via: Via::Table, about: None, whole: false })
}

pub fn pinned(o: &Opts, w: &Wire, who: &str, call: &a1::call::Call) -> R<(Opts, String)> {
    let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(Fault::from)?;
    let gas_limit = match o.gas_limit {
        Some(g) => g,
        None => limit_at(w, head, who, call, "0")?,
    };
    let (max_fee, priority_fee, _) = fees(o, w, head)?;
    let l1 = l1_for(w, &eravon_chain::seam::quantity(head), call, &[0u8; 32], gas_limit, &max_fee, &priority_fee, o)?;
    let most = most_spent(&max_fee, gas_limit, &[0u8; 32], &l1);
    Ok((Opts { gas_limit: Some(gas_limit), gas_source: Some(o.gas_from()), fees: Some((dec(&max_fee), dec(&priority_fee))), l1_fee: Some(dec(&l1)), ..o.clone() }, most))
}

pub const E_L1_FEE: &str = "E_L1_FEE";

pub fn l1_refused(why: String) -> Fault {
    Fault::Down { layer: "A2", token: E_L1_FEE.into(), why }
}

pub fn l1_asked(w: &Wire, at: &str, method: &str, params: &Value) -> R<Value> {
    let first = params.as_arr().and_then(|p| p.first());
    match method {
        "eth_getCode" => {
            let addr = first.and_then(Value::as_str).unwrap_or_default();
            let (code, _) = eravon_chain::read::code(&w.t, &w.table, addr, at).map_err(|f| l1_refused(format!("问不到这一笔的 L1 数据费,一笔也没发:{}:{}", f.name(), f.detail())))?;
            Ok(Value::Str(eravon::hexfmt::encode(&code)))
        }
        "eth_call" => {
            let field = |k: &str| first.and_then(|o| o.member(k)).and_then(Value::as_str).unwrap_or_default().to_string();
            let (said, _) = eravon_chain::read::call(&w.t, &w.table, &field("to"), &field("data"), at).map_err(|f| l1_refused(format!("问不到这一笔的 L1 数据费,一笔也没发:{}:{}", f.name(), f.detail())))?;
            Ok(Value::Str(said.trim().to_string()))
        }
        _ => Err(l1_refused(format!("问不到这一笔的 L1 数据费,一笔也没发:{method}"))),
    }
}

pub fn l1_fee(w: &Wire, at: &str, tx: &eravon_chain::send::Unsigned) -> R<[u8; 32]> {
    let shape = |method: &str, said: &Value| l1_refused(format!("L1 数据费的答不是一个数({method}):{said:?},一笔也没发"));
    let fee = eravon_chain::send::data_fee(tx, &mut |method, params| l1_asked(w, at, method, params), &shape)?;
    let mut out = [0u8; 32];
    out[16..].copy_from_slice(&fee.to_be_bytes());
    Ok(out)
}

pub fn l1_draft(chain_id: u64, tip: &[u8; 32], max_fee: &[u8; 32], gas: u64, to: &str, value: &[u8; 32], data: &[u8]) -> R<eravon_chain::send::Unsigned> {
    let low = |w: &[u8; 32], what: &str| -> R<u64> {
        if w[..24].iter().any(|b| *b != 0) {
            return Err(l1_refused(format!("{what} 超出一笔交易能写的范围,一笔也没发")));
        }
        Ok(u64::from_be_bytes(w[24..].try_into().unwrap_or([0; 8])))
    };
    if value[..16].iter().any(|b| *b != 0) {
        return Err(l1_refused("金额超出一笔交易能写的范围,一笔也没发".to_string()));
    }
    let to: [u8; 20] = eravon::hexfmt::decode(to).and_then(|b| b.try_into().ok()).ok_or_else(|| l1_refused(format!("收方不是地址:{to}")))?;
    Ok(eravon_chain::send::Unsigned {
        chain_id,
        nonce: u64::MAX,
        max_priority_fee: low(tip, "小费")?,
        max_fee: low(max_fee, "费率上限")?,
        gas,
        to,
        value: u128::from_be_bytes(value[16..].try_into().unwrap_or([0; 16])),
        data: data.to_vec(),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn l1_for(w: &Wire, at: &str, call: &a1::call::Call, value: &[u8; 32], gas: u64, max_fee: &[u8; 32], tip: &[u8; 32], o: &Opts) -> R<[u8; 32]> {
    if let Some(x) = &o.l1_fee {
        return word(x);
    }
    l1_fee(w, at, &l1_draft(w.chain_id, tip, max_fee, gas, &call.to, value, &call.data)?)
}

pub fn add_words(a: &[u8; 32], b: &[u8; 32]) -> [u8; 32] {
    let (sum, over) = eravon_terms::u256::U256::from_be(a).overflowing_add(&eravon_terms::u256::U256::from_be(b));
    if over { [0xff; 32] } else { sum.to_be() }
}

pub fn most_spent(max_fee: &[u8; 32], gas_limit: u64, value: &[u8; 32], l1: &[u8; 32]) -> String {
    let limbs = |w: &[u8; 32]| -> Vec<u128> { (0..8).map(|i| u32::from_be_bytes(w[28 - 4 * i..32 - 4 * i].try_into().unwrap_or([0; 4])) as u128).collect() };
    let mut acc = vec![0u128; 12];
    let (fee, val, l1) = (limbs(max_fee), limbs(value), limbs(l1));
    let gl = [(gas_limit & 0xffff_ffff) as u128, (gas_limit >> 32) as u128];
    for (i, f) in fee.iter().enumerate() {
        for (j, g) in gl.iter().enumerate() {
            acc[i + j] += f * g;
        }
    }
    for (i, v) in val.iter().enumerate() {
        acc[i] += v;
    }
    for (i, v) in l1.iter().enumerate() {
        acc[i] += v;
    }
    for i in 0..acc.len() - 1 {
        let carry = acc[i] >> 32;
        acc[i] &= 0xffff_ffff;
        acc[i + 1] += carry;
    }
    let mut digits: Vec<u8> = Vec::new();
    let mut n = acc;
    while n.iter().any(|x| *x != 0) {
        let mut rem = 0u128;
        for x in n.iter_mut().rev() {
            let cur = (rem << 32) | *x;
            *x = cur / 10;
            rem = cur % 10;
        }
        digits.push(b'0' + rem as u8);
    }
    if digits.is_empty() {
        digits.push(b'0');
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

pub const FEE_HAVE: &str = "余额 ";

pub const FEE_NEED: &str = " wei 付不起这一笔最多要花的 ";

pub const FEE_TAIL: &str = " wei";

pub const FEE_CHAIN: &str = " · chain ";

pub fn fee_why(native: Option<&str>, balance: &str, need: &str) -> String {
    let coin = native.map(|n| format!("{n} ")).unwrap_or_default();
    format!("{coin}{FEE_HAVE}{balance}{FEE_NEED}{need}{FEE_TAIL}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeeGap {
    pub wei: String,
    pub have: u128,
    pub native: Option<String>,
    pub chain: Option<u64>,
}

pub fn fee_native(detail: &str) -> Option<Option<String>> {
    let (gate, why) = crate::fault::precheck_of(detail)?;
    if gate != crate::fault::GATE_FEE {
        return None;
    }
    Some(why.split_once(FEE_HAVE).map(|(c, _)| c.trim()).filter(|c| !c.is_empty()).map(str::to_string))
}

pub fn fee_gap(detail: &str) -> Option<FeeGap> {
    let (gate, why) = crate::fault::precheck_of(detail)?;
    if gate != crate::fault::GATE_FEE {
        return None;
    }
    let (coin, rest) = why.split_once(FEE_HAVE)?;
    let (have, rest) = rest.split_once(FEE_NEED)?;
    let (need, tail) = rest.split_once(FEE_TAIL)?;
    let (have, need) = (have.parse::<u128>().ok()?, need.parse::<u128>().ok()?);
    let native = Some(coin.trim()).filter(|c| !c.is_empty()).map(str::to_string);
    let chain = tail.strip_prefix(FEE_CHAIN).and_then(|c| c.trim().parse().ok());
    Some(FeeGap { wei: need.saturating_sub(have).to_string(), have, native, chain })
}

pub fn have_want(said: &str) -> Option<(String, String)> {
    let low = said.to_ascii_lowercase();
    let at = low.find("insufficient funds")?;
    let number = |mark: &str| -> Option<String> {
        let rest = &low[at..][low[at..].find(mark)? + mark.len()..];
        let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
        (!n.is_empty()).then_some(n)
    };
    Some((number("have ")?, number("want ")?))
}

pub fn covers(balance: &str, need: &str) -> bool {
    let digits = |d: &str| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit());
    let wide = |d: &str| d.parse::<u128>().unwrap_or(u128::MAX);
    let need = if digits(need) { wide(need) } else { u128::MAX };
    let have = if digits(balance) { wide(balance) } else { 0 };
    eravon_send::batch::funds_check(need, have).is_ok()
}

pub fn estimated(w: &Wire, who: &str, call: &a1::call::Call, value: &str, planned: Opts) -> R<Opts> {
    Ok(Opts { gas_limit: Some(limit(w, who, call, value)?), gas_source: Some(GAS_ESTIMATE), ..planned })
}

pub fn limit(w: &Wire, who: &str, call: &a1::call::Call, value: &str) -> R<u64> {
    let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(Fault::from)?;
    limit_at(w, head, who, call, value)
}

pub fn limit_at(w: &Wire, head: u64, who: &str, call: &a1::call::Call, value: &str) -> R<u64> {
    let value_q = quantity(&word(value)?);
    let (estimated, _) = eravon_chain::gas::estimate_pinned(&w.t, &w.table, head, Some(who), &call.to, Some(&value_q), Some(&call.hex()))?;
    Ok(margin(estimated).saturating_add(push_room(call)).saturating_add(route_room(w, call)?))
}

pub fn route_room(w: &Wire, call: &a1::call::Call) -> R<u64> {
    if call.data.get(..4) != Some(&a1::sol::REDRAW.selector()[..]) {
        return Ok(0);
    }
    let st = a1::chain::status(&w.t, &w.table, &call.to)?.value;
    let router = st.get(a1::chain::status_col::ROUTER).ok_or_else(|| a1::fault::Fault::Abi("status 没有答 router".into()))?.addr()?;
    if router == [0u8; 20] {
        return Ok(0);
    }
    let read = a1::chain::call_read(&w.t, &w.table, &call.to, &a1::sol::ROUTE_GAS.selector(), &[a1::abi::Ty::Uint])?.value;
    let g = read.first().ok_or_else(|| a1::fault::Fault::Abi("routeGas 的答是空的".into()))?.small()?;
    route_gas_held(g)
}

pub fn route_gas_held(g: u64) -> R<u64> {
    let law = eravon_literals::constants::ROUTE_GAS;
    if g != law {
        return Err(Fault::Precheck { gate: crate::fault::GATE_ROUTE.into(), why: format!("实例的 routeGas() 答 {g},法定 {law};不是本标准的实例,一笔也没发") });
    }
    Ok(g + g / 63)
}

pub const PUSH_GAS: u64 = 1_000_000;

pub const PUSHES: [(&a1::sol::Fun, u64); 13] = [
    (&a1::sol::CONFIRM, 3),
    (&a1::sol::CONFIRM_BY_SIG, 3),
    (&a1::sol::SETTLE, 3),
    (&a1::sol::REFUND, 3),
    (&a1::sol::REFUND_BY_SIG, 3),
    (&a1::sol::ADVANCE, 3),
    (&a1::sol::REDRAW, 3),
    (&a1::sol::DISPUTE, 3),
    (&a1::sol::DISPUTE_BY_SIG, 3),
    (&a1::sol::SWEEP, 2),
    (&a1::sol::CANCEL, 1),
    (&a1::sol::INIT, 1),
    (&a1::sol::JUDGE_FACE[2], 1),
];

pub fn push_room(call: &a1::call::Call) -> u64 {
    let Some(sel) = call.data.get(..4) else { return 0 };
    let pushes = PUSHES.iter().find(|(f, _)| sel == f.selector()).map_or(0, |(_, n)| *n);
    pushes * (PUSH_GAS + PUSH_GAS / 63)
}

pub fn margin(estimated: u64) -> u64 {
    eravon_chain::send::limit_for(estimated)
}

pub fn fees(o: &Opts, w: &Wire, head: u64) -> R<([u8; 32], [u8; 32], &'static str)> {
    match &o.fees {
        Some((m, p)) => Ok((word(m)?, word(p)?, "given")),
        None => {
            let f = eravon_chain::gas::suggested_fees_at(&w.t, &w.table, head)?;
            Ok((word(&f.cap)?, word(&f.tip)?, f.tip_from.word()))
        }
    }
}

pub fn quantity(w: &[u8; 32]) -> String {
    let mut body = String::with_capacity(64);
    for b in w {
        body.push_str(&format!("{b:02x}"));
    }
    let trimmed = body.trim_start_matches('0');
    format!("0x{}", if trimmed.is_empty() { "0" } else { trimmed })
}

pub fn word(s: &str) -> R<[u8; 32]> {
    match s.strip_prefix("0x") {
        Some(h) => {
            let b = a1::order::bytes_of("数", &format!("0x{h}"))?;
            if b.len() > 32 {
                return Err(Fault::Arg(format!("{s} 超过三十二字节")));
            }
            let mut w = [0u8; 32];
            w[32 - b.len()..].copy_from_slice(&b);
            Ok(w)
        }
        None => {
            let n: u128 =
                s.parse().map_err(|_| Fault::Arg(format!("要是十进制整数或 0x 十六进制:{s}")))?;
            let mut w = [0u8; 32];
            w[16..].copy_from_slice(&n.to_be_bytes());
            Ok(w)
        }
    }
}

impl Delivered {
    pub fn rows(&self) -> Vec<(&'static str, Out)> {
        let mut m = vec![
            ("endpoint", Out::S(self.endpoint.said())),
            ("feeSource", Out::S(self.fee_source.to_string())),
            ("gasLimit", Out::N(self.gas_limit)),
            ("gasSource", Out::S(self.gas_source.to_string())),
            ("nonce", Out::N(self.nonce)),
            ("sent", Out::B(true)),
            ("txHash", Out::S(self.tx_hash.clone())),
        ];
        if let Some(c) = &self.closing {
            m.push(("recordOpen", Out::S(c.clone())));
        }
        m.push((
            "receipt",
            match &self.receipt {
                Ok(None) => Out::O(vec![("waited", Out::B(false))]),
                Err(e) => Out::O(vec![
                    ("detail", Out::S(e.detail())),
                    ("token", Out::S(e.name().to_string())),
                    ("waited", Out::B(true)),
                ]),
                Ok(Some(r)) => Out::O(vec![
                    ("block", Out::N(r.block)),
                    ("gasUsed", Out::N(r.gas_used)),
                    ("status", Out::N(r.status)),
                    ("waited", Out::B(true)),
                ]),
            },
        ));
        m
    }
}
