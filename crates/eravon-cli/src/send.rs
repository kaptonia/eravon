use std::time::Duration;

use eravon_chain::sending as a2send;
use eravon_standard as a1;

use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::{self, Flags, Wire};

pub use eravon_buyer::send::*;

impl Flagged for Flags {
    fn opt(&self, name: &str) -> Option<String> {
        Flags::opt(self, name)
    }

    fn opt_int(&self, name: &str) -> R<Option<u64>> {
        Flags::opt_int(self, name)
    }
}

const WAIT_SECS: u64 = 60;

const TICK: Duration = Duration::from_millis(200);

pub fn asked(f: &Flags) -> bool {
    f.one("--send") == Some("true")
}

pub fn deliver(
    c: &Ctx,
    f: &Flags,
    w: &Wire,
    who: &str,
    call: &a1::call::Call,
    value: &str,
) -> R<Delivered> {
    let o = Opts::of(f)?;
    hand(c, f, w, who, call, value, &o, None)
}

pub fn deliver_pinned(c: &Ctx, f: &Flags, w: &Wire, who: &str, call: &a1::call::Call, value: &str, o: &Opts) -> R<Delivered> {
    hand(c, f, w, who, call, value, o, None)
}

pub fn deliver_landed(c: &Ctx, f: &Flags, w: &Wire, who: &str, call: &a1::call::Call, value: &str, land: Land<'_>) -> R<Delivered> {
    deliver_with(c, f, w, who, call, value, Some(land))
}

pub fn deliver_with(c: &Ctx, f: &Flags, w: &Wire, who: &str, call: &a1::call::Call, value: &str, land: Option<Land<'_>>) -> R<Delivered> {
    let o = Opts::of(f)?;
    hand(c, f, w, who, call, value, &o, land)
}

pub fn deliver_again(c: &Ctx, f: &Flags, w: &Wire, who: &str, call: &a1::call::Call, at: &Pending, land: Option<Land<'_>>) -> R<Delivered> {
    let o = Opts { wait: Opts::of(f)?.wait, ..replacement(w, at)? };
    hand(c, f, w, who, call, "0", &o, land)
}

pub fn deliver_lost(c: &Ctx, f: &Flags, w: &Wire, who: &str, call: &a1::call::Call, at: &Pending, land: Option<Land<'_>>) -> R<Delivered> {
    let o = lost_again(w, &Opts::of(f)?, at)?;
    hand(c, f, w, who, call, "0", &o, land)
}

pub fn lost_again(w: &Wire, o: &Opts, at: &Pending) -> R<Opts> {
    let was = eravon_send::sent::Carried { max_fee: at.max_fee.clone(), priority_fee: at.priority_fee.clone(), gas_limit: at.gas_limit, from: String::new(), to: String::new() };
    let (fees, _) = again_fees(w, o, &was)?;
    Ok(Opts { nonce: Some(at.nonce), fees: Some(fees), gas_limit: o.gas_limit.or(Some(at.gas_limit)), ..o.clone() })
}

#[allow(clippy::too_many_arguments)]
fn hand(c: &Ctx, _f: &Flags, w: &Wire, who: &str, call: &a1::call::Call, value: &str, o: &Opts, land: Option<Land<'_>>) -> R<Delivered> {
    eravon_vault::session::need_open(&*c.session(None)?).map_err(crate::home::down)?;
    let from = Sender { data: &c.data, who };
    let send = |key_of: &dyn Fn() -> R<[u8; 32]>, land: Option<Land<'_>>| match land {
        Some(l) => deliver_key_landed(key_of, o, w, from, call, value, l),
        None => direct(key_of, o, w, from, call, value),
    };
    send(&|| c.key(who, None), land)
}

pub type Land<'a> = &'a mut dyn FnMut(u64, &str, &eravon_watch::order::Broadcast) -> R<()>;

pub fn deliver_key(key_of: &dyn Fn() -> R<[u8; 32]>, o: &Opts, w: &Wire, from: Sender<'_>, call: &a1::call::Call, value: &str) -> R<Delivered> {
    direct(key_of, o, w, from, call, value)
}

pub fn direct(key_of: &dyn Fn() -> R<[u8; 32]>, o: &Opts, w: &Wire, from: Sender<'_>, call: &a1::call::Call, value: &str) -> R<Delivered> {
    direct_noted(key_of, o, w, from, call, value, &|_| Ok(()))
}

pub fn resumes(key: &[u8; 32], chain: u64, who: &str, call: &a1::call::Call, value: &str) -> R<bool> {
    let machine = eravon_store::writer::machine_dir().map_err(|e| record_fault(e.detail()))?;
    let dir = eravon_send::sent::place(&machine, chain, &account(who)?, &account(&call.to)?, &call.data, &word(value)?);
    Ok(!eravon_send::sent::records(&dir, &eravon_send::sent::Seal::of(key, &dir)).map_err(record_fault)?.is_empty())
}

pub fn direct_noted(key_of: &dyn Fn() -> R<[u8; 32]>, o: &Opts, w: &Wire, from: Sender<'_>, call: &a1::call::Call, value: &str, note: &dyn Fn(&str) -> R<()>) -> R<Delivered> {
    let machine = eravon_store::writer::machine_dir().map_err(|e| Fault::Io(format!("直发的记录没处放:{}", e.detail())))?;
    let instead = if o.whole && o.nonce.is_none() { instead(&machine, key_of, o, w, from.who, call, value)? } else { None };
    let (o, value) = instead.as_ref().map_or((o, value), |i| (&i.o, i.value.as_str()));
    let dir = eravon_send::sent::place(&machine, w.chain_id, &account(from.who)?, &account(&call.to)?, &call.data, &word(value)?);
    crate::deskops::direct::note_chain(&machine, &dir, w.chain_id).map_err(record_fault)?;
    let keeps = crate::deskops::direct::Keeps::of(&machine, &dir, crate::deskops::direct::Call { to: call.to.clone(), data: call.data.clone(), value: value.to_string() }).map_err(record_fault)?;
    let got = direct_at(&dir, Some(&keeps), key_of, o, w, from, call, value, note);
    if let Ok(k) = key_of() {
        crate::deskops::direct::tidy(&machine, &dir, &eravon_send::sent::Seal::of(&k, &dir));
    }
    let got = got.map_err(|f| match (f, instead.as_ref().and_then(|i| i.over.clone())) {
        (Fault::Refused { why, .. }, Some(tx_hash)) if still_pooled(&why) => Fault::InTheWay { tx_hash, why },
        (f, _) => f,
    })?;
    if o.nonce.is_none() {
        crate::deskops::underway::over(&dir);
    }
    Ok(got)
}

struct Earlier {
    nonce: u64,
    tx: String,
    value: u128,
    fees: eravon_chain::send::Fees,
}

struct Instead {
    o: Opts,
    value: String,
    over: Option<String>,
}

fn earlier(machine: &std::path::Path, key: &[u8; 32], chain: u64, who: &str, call: &a1::call::Call) -> R<Vec<Earlier>> {
    use crate::deskops::direct;
    let mut out = Vec::new();
    for (dir, recs) in eravon_send::sent::open(machine, key).map_err(record_fault)? {
        let same = |c: &direct::Call| c.data == call.data && c.to.eq_ignore_ascii_case(&call.to);
        let there = (direct::chain_of(machine, &dir) == Some(chain)).then(|| direct::call_of(machine, &dir).ok().flatten()).flatten().filter(same);
        let Some(value) = there.and_then(|c| c.value.parse::<u128>().ok()) else { continue };
        for r in recs.iter().filter(|r| r.carried.from.eq_ignore_ascii_case(who)) {
            let fees = eravon_chain::send::Fees { gas_limit: r.carried.gas_limit, ..fees_in((&r.carried.max_fee, &r.carried.priority_fee))? };
            out.push(Earlier { nonce: r.nonce, tx: r.tx_hex(), value, fees });
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn instead(machine: &std::path::Path, key_of: &dyn Fn() -> R<[u8; 32]>, o: &Opts, w: &Wire, who: &str, call: &a1::call::Call, value: &str) -> R<Option<Instead>> {
    let (Some((cap, tip)), Some(gas_limit), Ok(asked)) = (&o.fees, o.gas_limit, value.parse::<u128>()) else { return Ok(None) };
    let mut there = earlier(machine, &key_of()?, w.chain_id, who, call)?;
    if there.is_empty() {
        return Ok(None);
    }
    let (used, _) = a2send::settled_nonce(&w.t, &w.table, who, eravon_chain::seam::TAG_LATEST)?;
    let Some(nonce) = there.iter().map(|e| e.nonce).filter(|n| *n >= used).min() else { return Ok(None) };
    there.retain(|e| e.nonce == nonce);
    there.sort_by_key(|e| e.fees.max_fee);
    let held = there.iter().rev().find(|e| a2send::held_by_any(&w.t, &w.table, &e.tx));
    let (Some(last), Some(top)) = (held.or(there.last()), there.iter().map(|e| e.fees).reduce(eravon_chain::send::Fees::higher)) else { return Ok(None) };
    let have = eravon_chain::read::balance(&w.t, &w.table, who, "latest")?.0.parse::<u128>().map_err(|_| Fault::State(format!("{who} 的余额读不成整数")))?;
    let data = o.l1_fee.as_deref().unwrap_or("0").parse::<u128>().unwrap_or(0);
    let now = eravon_chain::send::Fees { gas_limit, data, ..fees_in((cap, tip))? };
    let cost = last.fees.with_data(data).cap_wei();
    let paid = cost.saturating_add(last.value) <= have && asked.saturating_sub(last.value) <= cost;
    let lands = || held.is_some() || there.len() == 1 && eravon_chain::clock::base_fee(&w.t, &w.table).is_none_or(|b| last.fees.max_fee >= b);
    let words = |f: eravon_chain::send::Fees| Some((f.max_fee.to_string(), f.priority.to_string()));
    let about = |v: u128| o.about.clone().map(|a| crate::deskops::underway::About { amount: v.to_string(), ..a });
    if paid && lands() {
        let o = Opts { fees: words(last.fees), gas_limit: Some(last.fees.gas_limit), gas_source: Some(GAS_RECORD), about: about(last.value), ..o.clone() };
        return Ok(Some(Instead { o, value: last.value.to_string(), over: None }));
    }
    let raised = eravon_chain::send::Fees { gas_limit, ..eravon_chain::send::Fees::replacing(top, now) };
    let left = have.saturating_sub(raised.emptying().cap_wei()).min(asked);
    let (fees, value) = if left > 0 { (raised, left) } else { (now, asked) };
    let o = Opts { nonce: Some(nonce), fees: words(fees), about: about(value), ..o.clone() };
    Ok(Some(Instead { o, value: value.to_string(), over: held.or(there.first()).map(|e| e.tx.clone()) }))
}

pub fn record_fault(said: String) -> Fault {
    Fault::Io(format!("直发的记录读写不成:{said}"))
}

#[allow(clippy::too_many_arguments)]
fn direct_at(dir: &std::path::Path, keeps: Option<&crate::deskops::direct::Keeps>, key_of: &dyn Fn() -> R<[u8; 32]>, o: &Opts, w: &Wire, by: Sender<'_>, call: &a1::call::Call, value: &str, note: &dyn Fn(&str) -> R<()>) -> R<Delivered> {
    use crate::deskops::underway;
    use eravon_send::sent;
    let who = by.who;
    let dir = dir.to_path_buf();
    let seal = std::rc::Rc::new(sent::Seal::of(&key_of()?, &dir));
    let open = if o.nonce.is_none() { sent::records(&dir, &seal).map_err(record_fault)? } else { Vec::new() };
    let open = if o.nonce.is_none() && open.is_empty() { underway::owed(&dir, who, &call.to).into_iter().collect() } else { open };
    let (from, to) = (who.to_ascii_lowercase(), call.to.to_ascii_lowercase());
    let before: Vec<(u64, String)> = open.iter().map(|r| (r.nonce, r.tx_hex())).collect();
    let kept = |more: Option<(u64, String)>| keeps.map(|k| k.sealed(before.iter().cloned().chain(more).collect())).transpose();
    let record = |dir: &std::path::Path| {
        let dir = dir.to_path_buf();
        let (from, to, seal, kept) = (from.clone(), to.clone(), seal.clone(), &kept);
        move |n: u64, tx: &str, b: &eravon_watch::order::Broadcast| {
            let c = sent::Carried { max_fee: b.max_fee.clone(), priority_fee: b.priority_fee.clone(), gas_limit: b.gas_limit, from: from.clone(), to: to.clone() };
            let h = hash_of(tx)?;
            let call = kept(Some((n, tx.to_ascii_lowercase())))?;
            sent::land_carried(&dir, &seal, n, &h, &c).map_err(record_fault)?;
            call.iter().try_for_each(|x| x.land())?;
            underway::owe(&dir, o.about.as_ref(), &sent::Rec { nonce: n, tx: h, carried: c })?;
            if let Ok(machine) = eravon_store::writer::machine_dir() {
                crate::deskops::direct::note_tx(&machine, tx, n, &from).map_err(record_fault)?;
            }
            note(tx)
        }
    };
    let closed = |d: R<Delivered>| -> R<Delivered> {
        let mut x = d?;
        if matches!(x.receipt, Ok(Some(_))) {
            let landed = hash_of(&x.tx_hash).and_then(|h| {
                let others: Vec<(u64, [u8; 32])> = open.iter().filter(|r| r.tx != h && r.nonce == x.nonce).map(|r| (r.nonce, r.tx)).collect();
                sent::void(&dir, &seal, &others).map_err(record_fault)?;
                sent::done(&dir, &seal, &h).map_err(record_fault)
            });
            x.closing = landed.err().map(|e| format!("{}:{}", e.name(), e.detail()));
        }
        Ok(x)
    };
    let Some(last) = open.last().cloned() else {
        let got = deliver_key_landed(key_of, o, w, by, call, value, &mut record(&dir));
        if let (None, Err(Fault::Refused { tx_hash, used: true, .. })) = (o.nonce, &got) {
            sent::void(&dir, &seal, &[(0, hash_of(tx_hash)?)]).map_err(record_fault)?;
            underway::drop_owed(&dir);
        }
        return closed(got);
    };
    let answered = |r: &sent::Rec, receipt: Result<Option<a2send::Receipt>, Fault>| Delivered {
        tx_hash: r.tx_hex(),
        endpoint: eravon_chain::seam::NodeAt::new(String::new()),
        receipt,
        nonce: r.nonce,
        gas_limit: r.carried.gas_limit,
        fee_source: "record",
        gas_source: GAS_RECORD,
        max_fee: r.carried.max_fee.clone(),
        priority_fee: r.carried.priority_fee.clone(),
        value: value.to_string(),
        closing: None,
    };
    kept(None)?.iter().try_for_each(|x| x.land())?;
    underway::told_of(&last.tx_hex());
    underway::owe(&dir, o.about.as_ref(), &last)?;
    eravon_chain::read::ahead_receipts(&w.t, &w.table, &open.iter().map(|r| r.tx_hex()).collect::<Vec<_>>());
    for r in &open {
        match a2send::receipt(&w.t, &w.table, &r.tx_hex()).map_err(|f| unheard(&r.tx_hex(), f)) {
            Ok(None) => {}
            Ok(Some(got)) => {
                landed(w, got.block);
                return closed(Ok(answered(r, Ok(Some(got)))));
            }
            Err(f @ Fault::Unconfirmed { .. }) => return Ok(answered(r, Err(f))),
            Err(f) => return Err(f),
        }
    }
    for r in &open {
        let one = match &o.via {
            Via::One(row) => Some(row.clone()).filter(|row| a2send::held_at(&w.t, &eravon_chain::seam::NodeAt::new(row.clone()), &r.tx_hex())),
            Via::Table => None,
        };
        if one.is_none() {
            let (held, _) = eravon_chain::read::transaction(&w.t, &w.table, &r.tx_hex()).map_err(|f| unheard(&r.tx_hex(), f))?;
            if matches!(held, eravon_literals::json::In::Null) {
                continue;
            }
        }
        let wait = o.wait.unwrap_or(WAIT_SECS);
        let Some(url) = one.or_else(|| w.table.list.first().cloned()).filter(|_| wait > 0) else { return Ok(answered(r, Ok(None))) };
        let at = eravon_chain::seam::NodeAt::new(url.clone());
        let mut d = answered(r, waited(w, &at, &r.tx_hex(), wait).map(Some));
        d.endpoint = at;
        return closed(Ok(d));
    }
    let at = eravon_watch::order::Broadcast { nonce: last.nonce, max_fee: last.carried.max_fee.clone(), priority_fee: last.carried.priority_fee.clone(), gas_limit: last.carried.gas_limit };
    let ww = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let all: Vec<(u64, [u8; 32])> = open.iter().map(|x| (x.nonce, x.tx)).collect();
    match eravon_watch::send::void_check(who, &ww, &last.tx_hex(), &at).map_err(|(n, d)| Fault::Down { layer: "S4", token: n, why: d })? {
        eravon_watch::send::Voided::Void => {
            sent::void(&dir, &seal, &all).map_err(record_fault)?;
            underway::drop_owed(&dir);
            Err(Fault::SentVoid { tx_hash: last.tx_hex(), nonce: last.nonce })
        }
        eravon_watch::send::Voided::Held(d) => Err(Fault::Down { layer: "S4", token: eravon_watch::send::NOT_VOID.to_string(), why: d }),
        eravon_watch::send::Voided::Unused { .. } => {
            let (fees, no_higher) = again_fees(w, o, &last.carried)?;
            let gas_limit = o.gas_limit.unwrap_or(last.carried.gas_limit);
            let replay = no_higher && gas_limit == last.carried.gas_limit;
            let again = Opts { nonce: Some(last.nonce), fees: Some(fees), gas_limit: Some(gas_limit), gas_source: Some(if o.gas_limit.is_some() { o.gas_from() } else { GAS_RECORD }), ..o.clone() };
            let got = if replay { deliver_key_landed(key_of, &again, w, by, call, value, &mut |_, _, _| Ok(())) } else { deliver_key_landed(key_of, &again, w, by, call, value, &mut record(&dir)) };
            match got {
                Err(Fault::Refused { tx_hash, why, .. }) if still_pooled(&why) => {
                    if hash_of(&tx_hash)? != last.tx {
                        sent::void(&dir, &seal, &[(last.nonce, hash_of(&tx_hash)?)]).map_err(record_fault)?;
                    }
                    Err(Fault::TxNotYet { tx_hash: last.tx_hex(), waited: 0 })
                }
                other => closed(other),
            }
        }
    }
}

pub fn ours_in_flight(data: &str, who: &str, chain: u64) -> Vec<(u64, String)> {
    eravon_watch::order::all(data, who)
        .unwrap_or_default()
        .into_iter()
        .filter(|o| eravon_watch::poll::order_chain(data, who, o) == chain)
        .filter_map(|o| Some((o.pending_at()?.nonce, o.pending()?.1)))
        .collect()
}

pub fn again_fees(w: &Wire, o: &Opts, was: &eravon_send::sent::Carried) -> R<((String, String), bool)> {
    let now = match &o.fees {
        Some(given) => given.clone(),
        None => {
            let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(Fault::from)?;
            let (m, p, _) = fees(o, w, head)?;
            (dec(&m), dec(&p))
        }
    };
    again_of((&was.max_fee, &was.priority_fee), (&now.0, &now.1))
}

struct Handed {
    nonce: u64,
    tx: String,
    nodes: Vec<String>,
}

type Line = std::sync::Arc<std::sync::Mutex<Vec<Handed>>>;

fn line_of(chain: u64, who: &str) -> Line {
    static LINES: std::sync::Mutex<std::collections::BTreeMap<(u64, String), Line>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    LINES.lock().unwrap_or_else(|e| e.into_inner()).entry((chain, who.to_ascii_lowercase())).or_default().clone()
}

pub fn posted(e: Fault) -> eravon_watch::Why {
    match e {
        Fault::Down { token, why, .. } if token == eravon_watch::send::NONCE_GAP => (token, why),
        e => (e.name().to_string(), e.detail()),
    }
}

fn past_gaps(w: &Wire, who: &str, own: &[(u64, String)], nonce: u64) -> R<u64> {
    match a2send::nonce_gap(&w.t, &w.table, who, own, nonce) {
        Ok(Some(g)) => Err(Fault::Down { layer: "S4", token: eravon_watch::send::NONCE_GAP.into(), why: eravon_watch::send::gap_says(&g) }),
        Ok(None) | Err(_) => Ok(nonce),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn deliver_key_landed(
    key_of: &dyn Fn() -> R<[u8; 32]>,
    o: &Opts,
    w: &Wire,
    from: Sender<'_>,
    call: &a1::call::Call,
    value: &str,
    land: Land<'_>,
) -> R<Delivered> {
    let who = from.who;
    let value_word = word(value)?;
    a1::gate::sender_current(&w.t, &w.table, who, call)?;
    let mut c = cost(w, who, call, value, o)?;
    if !c.covered() {
        crate::topup::short(w, who, &c.balance, &c.need, &[call])?;
        c = cost(w, who, call, value, o)?;
        if !c.covered() {
            return Err(crate::topup::left(w, who, &c.balance, &c.need, &[call]));
        }
    }
    crate::topup::met();
    let Cost { gas_limit, max_fee, priority_fee, fee_source, gas_source, .. } = c;

    let line = line_of(w.chain_id, who);
    let mut line = line.lock().unwrap_or_else(|e| e.into_inner());
    let handed = line.iter().filter(|h| h.nodes == w.table.list).map(|h| (h.nonce, h.tx.clone()));
    let direct = crate::deskops::direct::flying(w.chain_id, who, &key_of()?);
    let orders = ours_in_flight(from.data, who, w.chain_id);
    let own: Vec<(u64, String)> = orders.into_iter().chain(crate::deskops::underway::flying(w.chain_id, who)).chain(direct).chain(handed).collect();
    let nonce = match (o.nonce, &o.via) {
        (Some(n), _) => past_gaps(w, who, &own, n)?,
        (None, Via::Table) => a2send::next_nonce(&w.t, &w.table, who, &own)?,
        (None, Via::One(row)) => {
            let public = a2send::next_nonce(&w.t, &w.table, who, &own)?;
            let private = a2send::next_nonce_at(&w.t, &eravon_chain::seam::NodeAt::new(row.clone()), who, "pending").unwrap_or(0);
            public.max(private)
        }
    };

    let tx = a1::tx::assemble(
        w.chain_id,
        nonce,
        &priority_fee,
        &max_fee,
        gas_limit,
        &call.to,
        &value_word,
        &call.data,
    )?;

    crate::stop::leave()?;
    let key = key_of()?;
    let sig_hex = shared::sign(&key, &tx.digest())?;
    let sig = a1::order::bytes_of("签名", &sig_hex)?;
    let raw = tx.raw(&sig)?;
    let tx_hash = eravon_chain::seam::hex_of(&tx.hash(&sig)?);
    let (max_fee, priority_fee) = (dec(&max_fee), dec(&priority_fee));

    let carried = eravon_watch::order::Broadcast { nonce, max_fee: max_fee.clone(), priority_fee: priority_fee.clone(), gas_limit };

    let mut noted = |n: u64, tx: &str, b: &eravon_watch::order::Broadcast| {
        land(n, tx, b)?;
        crate::deskops::underway::note(w.chain_id, who, &call.to, &call.data, value, o.about.as_ref(), n, tx)
    };
    let sent = land_then_hand(&mut noted, &carried, w, &raw, &tx_hash, &o.via);
    line.push(Handed { nonce, tx: tx_hash, nodes: w.table.list.clone() });
    drop(line);
    let sent = sent?;
    let receipt = settle(o.wait, w, &sent);
    Ok(Delivered {
        tx_hash: sent.tx_hash,
        endpoint: sent.endpoint,
        receipt,
        nonce,
        gas_limit,
        fee_source,
        gas_source,
        max_fee,
        priority_fee,
        value: value.to_string(),
        closing: None,
    })
}

fn land_then_hand(land: Land<'_>, carried: &eravon_watch::order::Broadcast, w: &Wire, raw: &[u8], tx_hash: &str, via: &Via) -> R<a2send::Sent> {
    land(carried.nonce, tx_hash, carried).map_err(|e| Fault::Io(format!("签好的 {tx_hash} 没记下,一个字节也没交出去:{}:{}", e.name(), e.detail())))?;
    hand_by(w, raw, tx_hash, via)
}

fn hand_by(w: &Wire, raw: &[u8], tx_hash: &str, via: &Via) -> R<a2send::Sent> {
    match via {
        Via::Table => a2send::send_everywhere_said(&w.t, &w.table, raw, tx_hash).map_err(|u| match u {
            a2send::Unsent::Refused(each) => refused_by(tx_hash, &each),
            a2send::Unsent::Failed(f) => unheard(tx_hash, f),
        }),
        Via::One(row) => {
            let at = eravon_chain::seam::NodeAt::new(row.clone());
            let unheard = |f: &eravon_chain::fault::Fault| Fault::Unheard { tx_hash: tx_hash.to_string(), why: format!("{tx_hash} 只交给 {at},它没收下({}:{});签好的字节已记下,别家一个字节也没收到。同一条命令再跑即再交给它,或给 --via table 照节点表交给各家", f.name(), f.detail()) };
            a2send::send_to_one_said(&w.t, &at, raw, tx_hash).map_err(|u| match u {
                a2send::Unsent::Refused(each) => refused_by(tx_hash, &each),
                a2send::Unsent::Failed(f) => unheard(&f),
            })
        }
    }
}


pub fn bump(key_of: &dyn Fn() -> R<[u8; 32]>, w: &Wire, from: Sender<'_>, call: &a1::call::Call, value: &str, at: &Pending) -> R<Delivered> {
    deliver_key(key_of, &replacement(w, at)?, w, from, call, value)
}

fn settle(wait: Option<u64>, w: &Wire, sent: &a2send::Sent) -> R<Option<a2send::Receipt>> {
    let wait = wait.unwrap_or(WAIT_SECS);
    match wait {
        0 => Ok(None),
        n => waited(w, &sent.endpoint, &sent.tx_hash, n).map(Some),
    }
}

pub fn landed(w: &Wire, block: u64) {
    eravon_scan::floor::landed_here(w.chain_id, block, &w.table);
}

pub fn looked_for(w: &Wire, tx_hash: &str) -> R<a2send::Receipt> {
    let row = w.table.list.first().cloned().ok_or_else(|| unheard(tx_hash, eravon_chain::fault::Fault::Usage(String::new())))?;
    waited(w, &eravon_chain::seam::NodeAt::new(row), tx_hash, WAIT_SECS)
}

fn waited(w: &Wire, at: &eravon_chain::seam::NodeAt, tx_hash: &str, secs: u64) -> R<a2send::Receipt> {
    match a2send::await_receipt_within(&w.t, &w.table, at, tx_hash, Duration::from_secs(secs), TICK) {
        Ok(Some(r)) => {
            landed(w, r.block);
            Ok(r)
        }
        Ok(None) => Err(Fault::TxNotYet { tx_hash: tx_hash.to_string(), waited: secs }),
        Err(f) => Err(unheard(tx_hash, f)),
    }
}


#[cfg(test)]
mod push_tests {
    use super::*;

    #[test]
    fn a_call_that_pushes_gets_room_for_each_push() {
        let call = |f: &a1::sol::Fun| a1::call::Call { to: String::new(), data: f.selector().to_vec() };
        let one = PUSH_GAS + PUSH_GAS / 63;
        assert_eq!(push_room(&call(&a1::sol::CONFIRM)), 3 * one);
        assert_eq!(push_room(&call(&a1::sol::ADVANCE)), 3 * one);
        assert_eq!(push_room(&call(&a1::sol::SWEEP)), 2 * one);
        assert_eq!(push_room(&call(&a1::sol::CANCEL)), one);
        assert_eq!(push_room(&call(&a1::sol::DISPUTE)), 3 * one);
        assert_eq!(push_room(&call(&a1::sol::DISPUTE_BY_SIG)), 3 * one);
        assert_eq!(push_room(&call(&a1::sol::CLAIM_DELIVERY)), 0);
        assert_eq!(push_room(&a1::call::Call { to: String::new(), data: vec![1] }), 0);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_fee_refusal_says_how_much_is_short() {
        let f = Fault::Precheck { gate: crate::fault::GATE_FEE.into(), why: super::fee_why(Some("ETH"), "10", "25") };
        assert_eq!(super::fee_gap(&f.detail()), Some(super::FeeGap { wei: "15".into(), have: 10, native: Some("ETH".into()), chain: None }));
        assert_eq!(super::fee_gap(&super::fee_short(10, "10", "25").detail()).and_then(|g| g.chain), Some(10), "victim: one told to add ETH without being told on which chain");
        let later = format!("{};前面 1 笔已上链:0xab", f.detail());
        assert_eq!(super::fee_gap(&later).map(|g| g.wei), Some("15".into()), "a note after the reason keeps the gap");
        let bare = Fault::Precheck { gate: crate::fault::GATE_FEE.into(), why: super::fee_why(None, "10", "25") };
        assert_eq!(super::fee_gap(&bare.detail()), Some(super::FeeGap { wei: "15".into(), have: 10, native: None, chain: None }), "a chain without a known coin names none");
        let g = Fault::Precheck { gate: "funds".into(), why: super::fee_why(Some("ETH"), "10", "25") };
        assert_eq!(super::fee_gap(&g.detail()), None);
    }

    #[test]
    fn a_routed_draw_takes_the_law_route_gas_and_nothing_else() {
        let g = eravon_literals::constants::ROUTE_GAS;
        assert_eq!(route_gas_held(g).expect("法定"), g + g / 63);
        assert!(matches!(route_gas_held(g - 1), Err(Fault::Precheck { ref gate, .. }) if gate == "route"));
        assert!(matches!(route_gas_held(0), Err(Fault::Precheck { .. })));
    }

    use super::*;

    fn sent(tx: &str, status: Option<u64>) -> R<Delivered> {
        let receipt = match status {
            Some(s) => Ok(Some(a2send::Receipt { tx_hash: tx.into(), block: 1, status: s, gas_used: 1, contract: String::new(), index: None })),
            None => Err(Fault::Io("等收据超时".into())),
        };
        Ok(Delivered { tx_hash: tx.into(), endpoint: eravon_chain::seam::NodeAt::new(""), receipt, nonce: 0, gas_limit: 0, fee_source: "given", gas_source: GAS_GIVEN, max_fee: "0".into(), priority_fee: "0".into(), value: "0".into(), closing: None })
    }

    #[test]
    fn a_series_stopped_part_way_names_what_is_on_chain_and_keeps_the_stopping_word() {
        let calls = [a1::call::Call { to: "0x01".into(), data: Vec::new() }, a1::call::Call { to: "0x02".into(), data: Vec::new() }, a1::call::Call { to: "0x03".into(), data: Vec::new() }];
        let run = |answers: Vec<R<Delivered>>| {
            let mut it = answers.into_iter();
            series(calls.iter(), |_| it.next().unwrap())
        };
        assert_eq!(run(vec![sent("0xa", Some(1)), sent("0xb", Some(1)), sent("0xc", Some(1))]), Ok(vec!["0xa".into(), "0xb".into(), "0xc".into()]));
        let e = run(vec![sent("0xa", Some(1)), sent("0xb", Some(0))]).unwrap_err();
        assert_eq!(e.name(), "E_V_REVERTED", "回滚照名,不改写成参数错");
        assert_eq!(e, Fault::Series { sent: vec![("0xa".into(), "mined"), ("0xb".into(), "reverted")], stop: Box::new(Fault::Reverted { tx_hash: "0xb".into() }) });
        let e = run(vec![sent("0xa", Some(1)), sent("0xb", None)]).unwrap_err();
        assert_eq!(e.name(), "E_V_UNCONFIRMED");
        let e = run(vec![sent("0xa", Some(1)), Err(Fault::Precheck { gate: "funds".into(), why: "不够".into() })]).unwrap_err();
        assert!(matches!(&e, Fault::Series { sent, .. } if sent == &vec![("0xa".to_string(), "mined")]), "第二笔发不出,第一笔照报:{e:?}");
        assert_eq!(run(vec![sent("0xa", Some(0))]).unwrap_err(), Fault::Reverted { tx_hash: "0xa".into() }, "第一笔就停,只是它自己的拒因");
    }

    #[test]
    fn a_replacement_rises_a_tenth_over_both_fields() {
        assert_eq!(replacing(("1000", "100"), ("0", "0")).unwrap(), ("1100".into(), "110".into()));
        assert_eq!(replacing(("1001", "101"), ("0", "0")).unwrap(), ("1102".into(), "112".into()), "向上取整");
        assert_eq!(replacing(("1", "0"), ("0", "0")).unwrap(), ("2".into(), "1".into()), "至少加一 wei");
        assert_eq!(replacing(("1000", "100"), ("5000", "300")).unwrap(), ("5000".into(), "300".into()), "现价更高取现价");
        assert_eq!(replacing(("1000", "1000"), ("0", "0")).unwrap(), ("1100".into(), "1100".into()));
        assert_eq!(replacing(("1000", "2000"), ("0", "0")).unwrap(), ("1100".into(), "1100".into()), "小费不过上限");
        assert!(replacing(("x", "1"), ("0", "0")).is_err());
    }

    #[test]
    fn the_gas_limit_is_one_and_a_half_times_the_estimate() {
        assert_eq!(margin(21_000), 31_500);
        assert_eq!(margin(3), 5);
        assert_eq!((margin(11_184_811), margin(eravon_chain::send::GAS_LIMIT), margin(eravon_chain::send::GAS_LIMIT + 1)), (eravon_chain::send::GAS_LIMIT, eravon_chain::send::GAS_LIMIT, 25_165_826));
        assert_eq!(margin(u64::MAX), u64::MAX);
    }

    #[test]
    fn the_balance_must_cover_the_most_the_transaction_can_spend() {
        let w = |n: u128| {
            let mut x = [0u8; 32];
            x[16..].copy_from_slice(&n.to_be_bytes());
            x
        };
        assert_eq!(most_spent(&w(3_000_000_000), 31_500, &w(0), &w(0)), "94500000000000");
        assert_eq!(most_spent(&w(2), 3, &w(4), &w(0)), "10");
        assert_eq!(most_spent(&w(2), 3, &w(4), &w(7)), "17", "victim: a person on OP whose send is refused by the node because the L1 data fee was left out");
        assert_eq!(most_spent(&[0xff; 32], u64::MAX, &[0xff; 32], &[0xff; 32]).len(), 97, "不回绕");
        assert!(covers("10", "10") && covers("11", "10") && !covers("9", "10") && covers("100", "99") && !covers("0", "1"));
    }

    fn node() -> (String, std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>) {
        node_with(Vec::new())
    }

    fn node_with(over: Vec<(&'static str, &'static str)>) -> (String, std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>) {
        node_by(move |m, _| over.iter().find(|(k, _)| *k == m).map(|(_, v)| v.to_string()))
    }

    fn node_by(over: impl Fn(&str, usize) -> Option<String> + Send + Sync + 'static) -> (String, std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>) {
        use std::io::{Read, Write};
        let over = std::sync::Arc::new(over);
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().expect("addr").port();
        let log = asked.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let log = log.clone();
                let over = over.clone();
                std::thread::spawn(move || {
                    let mut s = s;
                    let mut seen = Vec::new();
                    let mut buf = [0u8; 4096];
                    let body = loop {
                        match s.read(&mut buf) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => seen.extend_from_slice(&buf[..n]),
                        }
                        let text = String::from_utf8_lossy(&seen).to_string();
                        if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                            let len = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                            if rest.len() >= len {
                                break rest[..len].to_string();
                            }
                        }
                    };
                    let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").to_string();
                    let method = body.split("\"method\":\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
                    let params = body.split("\"params\":").nth(1).unwrap_or("").to_string();
                    let nth = {
                        let mut l = log.lock().unwrap();
                        let n = l.iter().filter(|(m, _)| *m == method).count();
                        l.push((method.clone(), params.clone()));
                        n
                    };
                    let ok = |v: &str| format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{v}}}");
                    let said = match (method.as_str(), over(&method, nth)) {
                        (_, Some(v)) if v.starts_with('!') => format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{{\"code\":-32000,\"message\":\"{}\"}}}}", &v[1..]),
                        (_, Some(v)) => ok(&v),
                        ("eth_chainId", _) => ok("\"0x7a69\""),
                        ("eth_blockNumber", _) => ok("\"0x20\""),
                        ("eth_getTransactionCount", _) => ok("\"0x0\""),
                        ("eth_estimateGas", _) => ok("\"0x5208\""),
                        ("eth_getBlockByNumber", _) => ok("{\"number\":\"0x20\",\"baseFeePerGas\":\"0x1\"}"),
                        ("eth_feeHistory", _) => ok("{\"reward\":[[\"0x1\"]]}"),
                        ("eth_getBalance", _) if params.contains("\"0x20\"") => ok("\"0xffffffffffffffff\""),
                        ("eth_getBalance", _) => ok("\"0x0\""),
                        ("eth_call", _) => ok("\"0x\""),
                        ("eth_getCode", _) => ok("\"0x\""),
                        _ => format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{{\"code\":-32000,\"message\":\"insufficient funds for gas * price + value\"}}}}"),
                    };
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).as_bytes());
                });
            }
        });
        (format!("http://127.0.0.1:{port}"), asked)
    }

    fn wire(at: &str) -> Wire {
        eravon_chain::patience::set_waits(Some(Duration::ZERO));
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport").with_timeout(Duration::from_secs(5));
        Wire { t, table: eravon_chain::endpoints::Table::new(1, vec![at.to_string()]).expect("a table"), source: crate::home::Source::Inline, chain_id: 31337, logic: String::new(), registries: Vec::new() }
    }

    fn from(who: &str) -> Sender<'_> {
        Sender { data: "/nowhere", who }
    }

    fn key() -> ([u8; 32], String) {
        let k = [0x11u8; 32];
        (k, shared::address_of(&k).expect("an address"))
    }

    fn call() -> a1::call::Call {
        a1::call::Call { to: "0x00000000000000000000000000000000000000d1".into(), data: vec![0xab] }
    }

    #[test]
    fn on_base_and_arbitrum_an_all_zero_tip_is_zero_and_an_absent_fee_oracle_is_zero() {
        for (chain, id) in [(8453u64, "\"0x2105\""), (42_161, "\"0xa4b1\"")] {
            let (at, asked) = node_with(vec![("eth_chainId", id), ("eth_feeHistory", "{\"reward\":[[\"0x0\"],[\"0x0\"],[\"0x0\"]]}"), ("eth_getCode", "\"0x\""), ("eth_call", "\"0x\"")]);
            let mut w = wire(&at);
            w.chain_id = chain;
            w.table = eravon_chain::endpoints::Table::new(chain, vec![at.clone()]).expect("a table");
            let (cap, tip, _) = fees(&Opts::default(), &w, 0x20).expect("the fees are read");
            assert_eq!(tip, [0u8; 32], "victim: a person on chain {chain} whose node suggests no tip and who is made to pay one");
            assert_ne!(cap, [0u8; 32], "chain {chain}: the cap still covers the base fee");
            let tx = l1_draft(chain, &[0u8; 32], &cap, 21_000, "0x00000000000000000000000000000000000000d1", &[0u8; 32], &[0xab]).expect("a draft");
            assert_eq!(l1_fee(&w, "0x20", &tx).expect("no oracle code is no fee"), [0u8; 32], "victim: a person on chain {chain} refused a send because no L1 fee oracle answers");
            let oracle = eravon::hexfmt::encode(&eravon_chain::send::DATA_FEE_ORACLE);
            assert!(asked.lock().unwrap().iter().any(|(m, p)| m == "eth_getCode" && p.to_ascii_lowercase().contains(&oracle)), "chain {chain}: the oracle is looked for, not skipped by chain number");
        }
    }

    #[test]
    fn a_record_that_does_not_land_sends_not_a_byte() {
        let (at, asked) = node();
        let (k, who) = key();
        let o = Opts { wait: Some(0), ..Opts::default() };
        let got = deliver_key_landed(&|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &mut |_, _, _| Err(Fault::Io("盘满".into())));
        let e = got.err().expect("refused");
        assert_eq!(e.name(), "E_V_IO", "{e:?}");
        assert!(e.detail().contains("一个字节也没交出去") && e.detail().contains("盘满"), "{}", e.detail());
        assert!(asked.lock().unwrap().iter().all(|(m, _)| m != "eth_sendRawTransaction"), "nothing handed: {:?}", asked.lock().unwrap());
    }

    #[test]
    fn the_record_lands_before_the_bytes_are_handed() {
        let (at, asked) = node();
        let (k, who) = key();
        let o = Opts { wait: Some(0), ..Opts::default() };
        let mut when: Option<(usize, u64, String)> = None;
        let log = asked.clone();
        let got = deliver_key_landed(&|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &mut |n, tx, b| {
            when = Some((log.lock().unwrap().len(), n, tx.to_string()));
            assert_eq!(b.nonce, n);
            Ok(())
        });
        assert!(got.is_err(), "the node refuses the broadcast");
        let (landed_at, nonce, tx) = when.expect("landed");
        let asked = asked.lock().unwrap();
        let handed: Vec<usize> = asked.iter().enumerate().filter(|(_, (m, _))| m == "eth_sendRawTransaction").map(|(i, _)| i).collect();
        assert_eq!(handed.len(), 1, "{asked:?}");
        assert!(landed_at <= handed[0], "landed before the bytes went out: {landed_at} vs {handed:?}");
        assert_eq!(nonce, 0);
        assert!(tx.starts_with("0x") && tx.len() == 66, "{tx}");
    }

    #[test]
    fn two_sends_of_one_key_at_once_take_two_nonces_though_the_node_counts_neither_yet() {
        let landed = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(u64, String)>::new()));
        let last = landed.clone();
        let (at, asked) = node_by(move |m, _| match m {
            "eth_sendRawTransaction" => {
                std::thread::sleep(Duration::from_millis(100));
                last.lock().unwrap().last().map(|(_, tx)| format!("\"{tx}\""))
            }
            "eth_getTransactionByHash" => Some("{\"blockNumber\":null}".into()),
            _ => None,
        });
        let k = [0x5au8; 32];
        let who = shared::address_of(&k).expect("an address");
        let o = Opts { wait: Some(0), ..Opts::default() };
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    deliver_key_landed(&|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &mut |n, tx, _| {
                        landed.lock().unwrap().push((n, tx.to_string()));
                        Ok(())
                    })
                    .expect("handed over")
                });
            }
        });
        let nonces: Vec<u64> = landed.lock().unwrap().iter().map(|(n, _)| *n).collect();
        assert_eq!(nonces, vec![0, 1, 2], "victim: a seller whose window posts a product while a case is claimed: both took one nonce and the claim never went out");
        assert_eq!(asked.lock().unwrap().iter().filter(|(m, _)| m == "eth_sendRawTransaction").count(), 3);
    }

    #[test]
    fn fees_estimate_and_balance_are_asked_at_one_pinned_head() {
        let (at, asked) = node();
        let (k, who) = key();
        let o = Opts { wait: Some(0), ..Opts::default() };
        let got = deliver_key_landed(&|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &mut |_, _, _| Ok(()));
        let asked = asked.lock().unwrap();
        assert!(!matches!(&got, Err(Fault::Precheck { .. })), "the balance gate passed: {:?}", got.err());
        let at_of = |m: &str| asked.iter().filter(|(x, _)| x == m).map(|(_, p)| p.clone()).collect::<Vec<_>>();
        for m in ["eth_getBalance", "eth_estimateGas", "eth_getBlockByNumber", "eth_feeHistory"] {
            let ps = at_of(m);
            assert!(!ps.is_empty() && ps.iter().all(|p| p.contains("\"0x20\"") && !p.contains("latest")), "{m} at the pinned head: {ps:?}");
        }
        assert_eq!(at_of("eth_blockNumber").len(), 1, "the head is read once: {asked:?}");
        assert_eq!(at_of("eth_sendRawTransaction").len(), 1, "then handed once");
    }

    #[test]
    fn a_key_funded_for_a_call_is_sent_on_the_terms_it_was_funded_by() {
        let (at, asked) = node_by(|m, nth| match m {
            "eth_feeHistory" => Some(format!("{{\"reward\":[[\"0x{:x}\"]]}}", nth + 1)),
            "eth_getBalance" => Some("\"0x17124\"".to_string()),
            _ => None,
        });
        let (k, who) = key();
        let w = wire(&at);
        let o = Opts { wait: Some(0), ..Opts::default() };
        let (terms, most) = pinned(&o, &w, &who, &call()).expect("pinned");
        assert_eq!(most, "94500");
        assert_eq!((terms.gas_limit, terms.fees.clone(), terms.wait), (Some(31_500), Some(("3".to_string(), "1".to_string())), Some(0)));
        let afresh = deliver_key_landed(&|| Ok(k), &o, &w, from(&who), &call(), "0", &mut |_, _, _| Ok(()));
        assert!(matches!(&afresh, Err(Fault::Precheck { gate, .. }) if gate == "fee"), "read afresh, the cap rose past what was funded: {:?}", afresh.err());
        let before = asked.lock().unwrap().len();
        let on_terms = deliver_key_landed(&|| Ok(k), &terms, &w, from(&who), &call(), "0", &mut |_, _, b| {
            assert_eq!((b.max_fee.as_str(), b.priority_fee.as_str(), b.gas_limit), ("3", "1", 31_500));
            Ok(())
        });
        assert!(!matches!(&on_terms, Err(Fault::Precheck { .. })), "the balance gate asks what was funded: {:?}", on_terms.err());
        let asked = asked.lock().unwrap();
        let after: Vec<&str> = asked[before..].iter().map(|(m, _)| m.as_str()).collect();
        assert!(!after.iter().any(|m| ["eth_feeHistory", "eth_estimateGas", "eth_getBlockByNumber"].contains(m)), "the terms are not read again: {after:?}");
        assert_eq!(after.iter().filter(|m| **m == "eth_sendRawTransaction").count(), 1, "handed once: {after:?}");
    }

    #[test]
    fn a_later_step_is_signed_with_the_chains_estimate_once_the_step_before_landed_and_a_number_written_down_says_so() {
        let (_, who) = key();
        let (approve, swap) = (plain("a1"), plain("a2"));
        let (at, _) = node_by(|m, nth| (m == "eth_estimateGas" && nth > 0).then(|| "\"0x61a80\"".into()));
        let w = wire(&at);
        let p = plan(&w, &who, &[Leg::Call(&approve), Leg::Capped(&swap, 150_000)], &Opts::default()).expect("planned");
        assert_eq!((p.leg(0).gas_from(), p.leg(1).gas_from(), p.cost.gas_source), (GAS_ESTIMATE, GAS_FALLBACK, GAS_FALLBACK), "the fee shown before the first step says it holds a number written down");
        let later = estimated(&w, &who, &swap, "0", p.leg(1)).expect("the chain can estimate it now");
        assert_eq!((later.gas_limit, later.gas_from(), later.fees.clone()), (Some(600_000), GAS_ESTIMATE, p.leg(1).fees), "victim: one who swaps where the chain prices new state higher, whose swap runs out of the 150000 written here and pays the fee all the same");
        let (refuses, _) = node_with(vec![("eth_estimateGas", "!execution reverted")]);
        assert!(estimated(&wire(&refuses), &who, &swap, "0", p.leg(1)).is_err(), "a step the chain says would fail is stopped, not sent on a written number");
        let given = plan(&w, &who, &[Leg::Call(&approve), Leg::Capped(&swap, 150_000)], &Opts { gas_limit: Some(77), ..Opts::default() }).expect("planned");
        assert_eq!((given.leg(1).gas_limit, given.leg(1).gas_from(), given.cost.gas_source), (Some(77), GAS_GIVEN, GAS_GIVEN));
    }

    fn plain(to: &str) -> a1::call::Call {
        a1::call::Call { to: format!("0x{to:0>40}"), data: vec![0xcd] }
    }

    fn moving_node(balance: u128) -> (String, std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>, std::sync::Arc<std::sync::Mutex<(u128, bool, String)>>) {
        let st = std::sync::Arc::new(std::sync::Mutex::new((balance, false, String::new())));
        let held = st.clone();
        let (at, asked) = node_by(move |m, _| {
            let s = held.lock().unwrap();
            match m {
                "eth_getBalance" => Some(format!("\"0x{:x}\"", s.0)),
                "eth_estimateGas" if s.1 => Some("\"0x100000\"".into()),
                "eth_getBlockByNumber" if s.1 => Some("{\"number\":\"0x20\",\"baseFeePerGas\":\"0x64\"}".into()),
                "eth_feeHistory" if s.1 => Some("{\"reward\":[[\"0x64\"]]}".into()),
                "eth_sendRawTransaction" => Some(format!("\"{}\"", s.2)),
                _ => None,
            }
        });
        (at, asked, st)
    }

    fn send_all(w: &Wire, who: &str, k: [u8; 32], plan: &Plan, calls: &[a1::call::Call], st: &std::sync::Arc<std::sync::Mutex<(u128, bool, String)>>) -> Vec<R<eravon_watch::order::Broadcast>> {
        calls
            .iter()
            .enumerate()
            .map(|(i, call)| {
                let o = Opts { wait: Some(0), ..plan.leg(i) };
                let mut carried = None;
                deliver_key_landed(&|| Ok(k), &o, w, from(who), call, "0", &mut |_, tx, b| {
                    let mut s = st.lock().unwrap();
                    s.0 -= u128::from(b.gas_limit) * b.max_fee.parse::<u128>().unwrap();
                    s.1 = true;
                    s.2 = tx.to_string();
                    carried = Some(b.clone());
                    Ok(())
                })
                .map(|_| carried.clone().expect("landed"))
            })
            .collect()
    }

    #[test]
    fn a_capped_leg_takes_its_cap_and_the_room_for_its_pushes_at_one_fee() {
        let (at, asked) = node();
        let (_, who) = key();
        let w = wire(&at);
        let deploy = plain("d2");
        let cancel = a1::call::Call { to: format!("0x{:0>40}", "d1"), data: a1::sol::CANCEL.selector().to_vec() };
        let init = a1::call::Call { to: format!("0x{:0>40}", "d1"), data: a1::sol::INIT.selector().to_vec() };
        let p = plan(&w, &who, &[Leg::Call(&deploy), Leg::Capped(&cancel, eravon_literals::constants::CANCEL_GAS)], &Opts::default()).expect("planned");
        let cancel_gas = eravon_literals::constants::CANCEL_GAS + push_room(&cancel);
        assert_eq!(p.legs.iter().map(|o| o.gas_limit).collect::<Vec<_>>(), vec![Some(31_500), Some(cancel_gas)], "victim: a buyer whose cancel is sent with less room than its refund push needs");
        assert!(p.legs.iter().all(|o| o.fees == Some(("3".to_string(), "1".to_string()))), "one fee for every leg: {:?}", p.legs);
        assert_eq!((p.cost.gas_limit, p.cost.need.clone()), (31_500 + cancel_gas, ((31_500 + cancel_gas) * 3).to_string()));
        let t = plain("ee");
        let p = plan(&w, &who, &[Leg::Call(&t), Leg::Call(&deploy), Leg::Later(&init, eravon_literals::constants::OPEN_GAS)], &Opts::default()).expect("planned");
        assert_eq!(p.legs.iter().map(|o| o.gas_limit).collect::<Vec<_>>(), vec![Some(31_500), Some(31_500), None], "pay: transfer, deploy, and an opening whose limit is read once its contract stands");
        assert_eq!(p.cost.gas_limit, 63_000 + margin(eravon_literals::constants::OPEN_GAS) + push_room(&init), "the fee said beforehand leaves the opening its room");
        let p = plan(&w, &who, &[Leg::Call(&deploy), Leg::Later(&init, eravon_literals::constants::OPEN_GAS)], &Opts { gas_limit: Some(77), ..Opts::default() }).expect("planned");
        assert_eq!(p.legs[1].gas_limit, Some(77), "a limit the person gives is kept");
        let asked = asked.lock().unwrap();
        assert_eq!(asked.iter().filter(|(m, _)| m == "eth_blockNumber").count(), 3, "one head per plan: {asked:?}");
        assert_eq!(asked.iter().filter(|(m, _)| m == "eth_feeHistory").count(), 3, "one fee read per plan: {asked:?}");
        assert!(!asked.iter().any(|(m, _)| m == "eth_sendRawTransaction"), "planning sends nothing");
    }

    #[test]
    fn a_cancel_that_must_deploy_first_is_sent_with_the_gas_read_once_the_contract_stands() {
        let (k, who) = key();
        let (deploy, cancel) = (plain("d2"), plain("d1"));
        let c = crate::buyer::Cancel { case_id: String::new(), instance: cancel.to.clone(), deploy: Some(deploy.clone()), cancel: cancel.clone() };
        let calls = [deploy, cancel];
        let ask = |w: &Wire| crate::buyer::cancel_plan(w, &who, &c, &Opts::default()).expect("planned").expect("two to send");
        let (at, asked, _) = moving_node(1);
        let w = wire(&at);
        let need: u128 = ask(&w).cost.need.parse().expect("a sum");
        assert!(matches!(crate::buyer::cancel_afford(&w, &ask(&w)), Err(Fault::Precheck { gate, .. }) if gate == "fee"), "victim: a buyer whose deploy lands and whose cancel is then refused");
        assert!(!asked.lock().unwrap().iter().any(|(m, _)| m == "eth_sendRawTransaction"), "short: nothing sent");
        let (at, _, st) = moving_node(need * 4);
        let w = wire(&at);
        let p = ask(&w);
        assert!(crate::buyer::cancel_afford(&w, &p).is_ok());
        let got = send_all(&w, &who, k, &p, &calls, &st);
        let cancel = got[1].as_ref().expect("sent");
        assert_eq!((cancel.gas_limit, cancel.max_fee.as_str()), (margin(0x100000), "3"), "victim: a buyer whose cancel is sent with a limit fixed before the contract stood and rolls back");
        let (at, asked, st) = moving_node(need + 1);
        let w = wire(&at);
        let p = ask(&w);
        let got = send_all(&w, &who, k, &p, &calls, &st);
        assert!(matches!(&got[1], Err(Fault::Precheck { gate, .. }) if gate == "fee"), "the chain now asks more than is left: said, not sent: {:?}", got[1].as_ref().err());
        assert_eq!(asked.lock().unwrap().iter().filter(|(m, _)| m == "eth_sendRawTransaction").count(), 1, "only the deploy left");
    }

    #[test]
    fn a_direct_send_run_again_asks_its_record_first() {
        let (k, who) = key();
        let o = Opts { wait: Some(0), ..Opts::default() };
        let tx = [0xab; 32];
        let tx_hex = eravon::hexfmt::encode(&tx);
        let fresh = |tag: &str| {
            let d = std::env::temp_dir().join(format!("eravon-direct-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            let c = eravon_send::sent::Carried { max_fee: "3".into(), priority_fee: "1".into(), gas_limit: 21000, from: String::new(), to: String::new() };
            eravon_send::sent::land_carried(&d, &eravon_send::sent::Seal::of(&k, &d), 0, &tx, &c).unwrap();
            d
        };
        let sends = |a: &std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>| a.lock().unwrap().iter().filter(|(m, _)| m == "eth_sendRawTransaction").count();
        let d = fresh("reverted");
        let (at, asked) = node_with(vec![("eth_getTransactionReceipt", r#"{"blockNumber":"0x5","status":"0x0","gasUsed":"0x5208"}"#)]);
        let got = direct_at(&d, None, &|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).expect("answered");
        assert!(matches!(&got.receipt, Ok(Some(r)) if r.status == 0) && got.tx_hash == tx_hex && sends(&asked) == 0, "said, nothing sent");
        assert!(eravon_send::sent::read(&d, &eravon_send::sent::Seal::of(&k, &d)).unwrap().is_empty(), "the reverted one done");
        let d = fresh("mined");
        let (at, asked) = node_with(vec![("eth_getTransactionReceipt", r#"{"blockNumber":"0x5","status":"0x1","gasUsed":"0x5208"}"#)]);
        let got = direct_at(&d, None, &|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).expect("answered");
        assert!(matches!(&got.receipt, Ok(Some(r)) if r.status == 1 && r.block == 5) && got.tx_hash == tx_hex && sends(&asked) == 0);
        assert!(eravon_send::sent::read(&d, &eravon_send::sent::Seal::of(&k, &d)).unwrap().is_empty(), "answered: marked done, so the same command later is a send of its own");
        let d = fresh("held");
        let (at, asked) = node_with(vec![("eth_getTransactionReceipt", "null"), ("eth_getTransactionByHash", r#"{"hash":"0xab"}"#)]);
        let got = direct_at(&d, None, &|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).expect("answered");
        assert!(matches!(got.receipt, Ok(None)) && got.tx_hash == tx_hex && sends(&asked) == 0);
        let d = fresh("again");
        let (at, asked) = node_with(vec![("eth_getTransactionReceipt", "null"), ("eth_getTransactionByHash", "null"), ("eth_getTransactionCount", "\"0x0\"")]);
        let _ = direct_at(&d, None, &|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &|_| Ok(()));
        assert_eq!(sends(&asked), 1, "handed again");
        let recs = eravon_send::sent::read(&d, &eravon_send::sent::Seal::of(&k, &d)).unwrap();
        assert_eq!(recs, vec![(0, tx)], "replayed under the record's own fees: no second send is written at the same nonce: {recs:?}");
        let d = fresh("void");
        let (at, asked) = node_with(vec![("eth_getTransactionReceipt", "null"), ("eth_getTransactionByHash", "null"), ("eth_getTransactionCount", "\"0x1\"")]);
        let e = direct_at(&d, None, &|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).err().expect("refused");
        assert_eq!((e.name(), sends(&asked)), ("E_V_SENT_VOID", 0), "{e:?}");
        assert!(!eravon_literals::schema::UNANSWERED.contains(&e.name()), "a refusal, exit 1");
        assert!(eravon_send::sent::read(&d, &eravon_send::sent::Seal::of(&k, &d)).unwrap().is_empty(), "marked void: the next run sends afresh");
        for tag in ["reverted", "mined", "held", "again", "void"] {
            let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("eravon-direct-{tag}-{}", std::process::id())));
        }
    }

    fn signed(k: &[u8; 32], nonce: u64, (cap, tip): (&str, &str)) -> (String, String) {
        let t = a1::tx::assemble(31337, nonce, &word(tip).unwrap(), &word(cap).unwrap(), 21000, &call().to, &word("0").unwrap(), &call().data).unwrap();
        let sig = a1::order::bytes_of("签名", &shared::sign(k, &t.digest()).unwrap()).unwrap();
        (eravon_chain::seam::hex_of(&t.hash(&sig).unwrap()), eravon::hexfmt::encode(&t.raw(&sig).unwrap()))
    }

    #[test]
    fn a_send_in_flight_that_no_node_holds_is_handed_again_as_the_same_transaction_or_raised_past_the_replacement_floor() {
        let (k, who) = key();
        let o = Opts { wait: Some(0), ..Opts::default() };
        let (orig, orig_raw) = signed(&k, 0, ("3", "1"));
        let fresh = |tag: &str| {
            let d = std::env::temp_dir().join(format!("eravon-again-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            let c = eravon_send::sent::Carried { max_fee: "3".into(), priority_fee: "1".into(), gas_limit: 21000, from: String::new(), to: String::new() };
            eravon_send::sent::land_carried(&d, &eravon_send::sent::Seal::of(&k, &d), 0, &hash_of(&orig).unwrap(), &c).unwrap();
            d
        };
        let raws = |a: &std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>| a.lock().unwrap().iter().filter(|(m, _)| m == "eth_sendRawTransaction").map(|(_, p)| p.clone()).collect::<Vec<_>>();
        let open = |d: &std::path::Path| eravon_send::sent::records(d, &eravon_send::sent::Seal::of(&k, d)).unwrap().into_iter().map(|r| r.tx_hex()).collect::<Vec<_>>();
        let lost = |send: &'static str| node_with(vec![("eth_getTransactionReceipt", "null"), ("eth_getTransactionByHash", "null"), ("eth_getTransactionCount", "\"0x0\""), ("eth_sendRawTransaction", send)]);
        let d = fresh("replay");
        let (at, asked) = lost(Box::leak(format!("\"{orig}\"").into_boxed_str()));
        let got = direct_at(&d, None, &|| Ok(k), &o, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).expect("handed again");
        assert_eq!(got.tx_hash, orig, "victim: a sender whose stuck transaction is re-signed under another fee and refused by the node still holding the first");
        assert!(raws(&asked).iter().all(|p| p.contains(&orig_raw[2..])) && raws(&asked).len() == 1, "the very bytes signed the first time");
        assert_eq!(open(&d), vec![orig.clone()], "the record keeps the one transaction");
        let d = fresh("pooled");
        let (at, _) = lost("!replacement transaction underpriced");
        let raised = Opts { fees: Some(("100".into(), "50".into())), ..o.clone() };
        let e = direct_at(&d, None, &|| Ok(k), &raised, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).err().expect("not yet");
        assert!(matches!(&e, Fault::TxNotYet { tx_hash, .. } if *tx_hash == orig), "victim: a sender told a send was refused while the first one waits in a pool: {e:?}");
        assert_eq!(open(&d), vec![orig.clone()], "the record still waits on the first, the refused one taken out");
        let d = fresh("raised");
        let (new, _) = signed(&k, 0, ("100", "50"));
        let (at, _) = lost(Box::leak(format!("\"{new}\"").into_boxed_str()));
        let got = direct_at(&d, None, &|| Ok(k), &raised, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).expect("raised");
        assert_eq!((got.tx_hash.as_str(), got.max_fee.as_str(), got.priority_fee.as_str()), (new.as_str(), "100", "50"));
        assert_eq!(open(&d), vec![orig.clone(), new.clone()], "the raised one is recorded at the same nonce beside the first");
        let d = fresh("regas");
        let (at, asked) = lost("\"0x00\"");
        let regas = Opts { gas_limit: Some(90_000), ..o.clone() };
        let _ = direct_at(&d, None, &|| Ok(k), &regas, &wire(&at), from(&who), &call(), "0", &|_| Ok(()));
        let sent = raws(&asked);
        assert!(sent.len() == 1 && !sent[0].contains(&orig_raw[2..]) && sent[0].contains("83015f90"), "victim: one refused for gas too low who raised it and was handed out again as it was: {sent:?}");
        let recs = eravon_send::sent::records(&d, &eravon_send::sent::Seal::of(&k, &d)).unwrap();
        assert_eq!(recs.iter().map(|r| (r.nonce, r.carried.gas_limit)).collect::<Vec<_>>(), vec![(0, 21_000), (0, 90_000)], "signed anew at the same nonce and recorded beside the first");
        let d = fresh("regas-pooled");
        let (at, _) = lost("!replacement transaction underpriced");
        let e = direct_at(&d, None, &|| Ok(k), &regas, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).err().expect("not yet");
        assert!(matches!(&e, Fault::TxNotYet { tx_hash, .. } if *tx_hash == orig) && open(&d) == vec![orig.clone()], "a node still holding the first refuses it: the first is what is waited for: {e:?}");
        let d = fresh("same-gas");
        let (at, asked) = lost(Box::leak(format!("\"{orig}\"").into_boxed_str()));
        let got = direct_at(&d, None, &|| Ok(k), &Opts { gas_limit: Some(21_000), fees: Some(("2".into(), "1".into())), ..o.clone() }, &wire(&at), from(&who), &call(), "0", &|_| Ok(())).expect("handed again");
        assert!(got.tx_hash == orig && raws(&asked).iter().all(|p| p.contains(&orig_raw[2..])) && open(&d) == vec![orig.clone()], "the same gas limit and a fee no higher: the first, as it was");
        for tag in ["replay", "pooled", "raised", "regas", "regas-pooled", "same-gas"] {
            let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("eravon-again-{tag}-{}", std::process::id())));
        }
    }

    #[test]
    fn the_same_nonce_goes_out_again_only_as_the_first_or_past_its_replacement_floor() {
        let o = |w: (&str, &str), n: (&str, &str)| super::again_of(w, n).unwrap();
        assert_eq!(o(("3", "1"), ("3", "1")), (("3".into(), "1".into()), true), "the first still prices what lands now, or what was given: the first, as it was");
        assert_eq!(o(("3", "1"), ("2", "1")), (("3".into(), "1".into()), true));
        assert_eq!(o(("100", "10"), ("200", "10")), (("200".into(), "11".into()), false), "the first under what lands now or what was given: both raised, the tip past its floor");
        assert_eq!(o(("100", "10"), ("101", "10")), (("110".into(), "11".into()), false), "a raise that would not clear the replacement floor goes to the floor");
        assert_eq!(o(("100", "10"), ("500", "40")), (("500".into(), "40".into()), false));
        assert!(super::still_pooled("https://a: replacement transaction underpriced; https://b: replacement transaction underpriced"));
        assert!(!super::still_pooled("https://a: max fee per gas less than block base fee"), "a fee under the base fee is not a sign the first is pooled");
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;

    const PIN: &str = "48261537";
    const PHRASE: &str = "test test test test test test test test test test test junk";

    #[test]
    fn a_send_asks_whether_the_session_is_open_not_for_a_passcode_flag() {
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create(PIN, eravon_store::vault::Seat::Buyer, "主钥", Some(PHRASE), 1_790_000_000).expect("建得出库");
        v.write(&data).expect("落得下盘");
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let table = eravon_chain::endpoints::Table::new(1, vec!["http://127.0.0.1:1".to_string()]).expect("table");
        let _ = table.chain.set(31337);
        let w = Wire { t: eravon_chain::transport::Auto::web_roots().expect("roots"), table, source: crate::home::Source::Inline, chain_id: 31337, logic: String::new(), registries: Vec::new() };
        let f = crate::shared::Flags::read(&[]).expect("no flags");
        let call = a1::call::Call { to: "0x00000000000000000000000000000000000000bb".into(), data: Vec::new() };
        let who = "0x00000000000000000000000000000000000000aa";
        let open = crate::home::open_ctx(data.clone(), 1_790_000_000, "t".into(), eravon_store::vault::Seat::Buyer, Some(PIN));
        match deliver_with(&open, &f, &w, who, &call, "0", None) {
            Err(Fault::Arg(m)) => panic!("an open session asks for no passcode flag: {m}"),
            Err(e) => assert!(!matches!(&e, Fault::Down { token, .. } if token == "E_VAULT_LOCKED"), "open: it went on to the chain: {e:?}"),
            Ok(_) => panic!("the nodes are dead"),
        }
        let locked = crate::home::open_ctx(data, 1_790_000_000, "t".into(), eravon_store::vault::Seat::Buyer, None);
        match deliver_with(&locked, &f, &w, who, &call, "0", None) {
            Err(e) => assert!(matches!(&e, Fault::Down { token, .. } if token == "E_VAULT_LOCKED"), "locked: refused before the chain is asked: {e:?}"),
            Ok(_) => panic!("a locked session sends nothing"),
        }
    }

    #[test]
    fn nodes_that_only_limit_are_told_apart_from_nodes_that_refuse() {
        use crate::fault::{SEND_BUSY, SEND_REFUSED};
        let said = |all: &[&str]| refused_by("0xab", &all.iter().map(|s| (eravon_chain::seam::NodeAt::new("http://127.0.0.1:1"), eravon_chain::fault::node_refusal(s))).collect::<Vec<_>>());
        const RATE: &str = r#"{"code":-32016,"message":"over rate limit"}"#;
        const MANY: &str = r#"{"code":15,"message":"Too many request, try again later"}"#;
        const ODD: &str = r#"{"code":77,"message":"not today"}"#;
        const POOR: &str = r#"{"code":-32000,"message":"insufficient funds for gas"}"#;
        for (all, name) in [(vec![RATE, MANY], SEND_BUSY), (vec![RATE, ODD], SEND_BUSY), (vec![RATE, POOR], SEND_REFUSED), (vec![POOR], SEND_REFUSED), (vec![ODD], SEND_REFUSED)] {
            let f = said(&all);
            assert_eq!(f.name(), name, "{all:?}");
            assert_eq!(f.detail().contains("--max-fee"), name == SEND_REFUSED, "victim: a seller told to raise the fee when the nodes were only busy: {}", f.detail());
        }
    }
}
