use super::underway::{self, Held, Sealed};
use super::No;
use crate::fault::R;
use crate::shared::Wire;
use eravon::json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Direct {
    pub dir: String,
    pub chain: Option<u64>,
    pub from: String,
    pub to: String,
    pub txs: Vec<String>,
    pub at: eravon_watch::order::Broadcast,
}

impl Direct {
    pub fn last(&self) -> &str {
        self.txs.last().map(String::as_str).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    Done { tx: String, block: u64, status: u64 },
    Void(String),
    Pending(String),
    Lost(String),
}

impl Checked {
    pub fn word(&self) -> &'static str {
        match self {
            Checked::Done { status: 1, .. } => "included",
            Checked::Done { .. } => "reverted",
            Checked::Void(_) => "void",
            Checked::Pending(_) => "submitted",
            Checked::Lost(_) => "lost",
        }
    }
}

pub fn open(me: &str, secret: &[u8; 32]) -> Result<Vec<Direct>, No> {
    let machine = eravon_store::writer::machine_dir().map_err(No::store)?;
    let key = [me.to_ascii_lowercase().as_bytes(), b"\0", &eravon::cryptox::sha256(secret)[..]].concat();
    eravon_vault::round::once("direct", &machine.join(eravon::hexfmt::encode(&key)), || {
        let Some(stands) = stands_of(&machine) else { return read(&machine, me, secret) };
        let kept = eravon_vault::kept::worked("direct", &[&key[..], machine.display().to_string().as_bytes(), &stands[..]].concat(), || read(&machine, me, secret).ok());
        match kept.as_ref() {
            Some(rows) => Ok(rows.clone()),
            None => read(&machine, me, secret),
        }
    })
}

pub fn flying(chain: u64, me: &str, secret: &[u8; 32]) -> Vec<(u64, String)> {
    let Ok(machine) = eravon_store::writer::machine_dir() else { return Vec::new() };
    let mine = |r: &eravon_send::sent::Rec| r.carried.from.is_empty() || r.carried.from.eq_ignore_ascii_case(me);
    let open = eravon_send::sent::open(&machine, secret).unwrap_or_default();
    open.into_iter().filter(|(dir, _)| chain_of(&machine, dir) == Some(chain)).flat_map(|(_, recs)| recs).filter(mine).map(|r| (r.nonce, r.tx_hex())).collect()
}

fn stands_of(machine: &std::path::Path) -> Option<Vec<u8>> {
    let root = machine.join(eravon_send::sent::DIR);
    let mut each: Vec<(String, Vec<u8>)> = Vec::new();
    for e in std::fs::read_dir(&root).ok()? {
        let at = e.ok()?.path();
        let name = at.file_name()?.to_string_lossy().into_owned();
        if at.is_dir() && !name.starts_with('.') {
            each.push((name, eravon_vault::kept::of(&at)?.bytes()));
        }
    }
    each.sort();
    let chains = eravon_vault::kept::of(&machine.join(CHAIN_DIR)).map(|s| s.bytes()).unwrap_or_default();
    Some(each.into_iter().flat_map(|(n, s)| [n.into_bytes(), vec![0], s].concat()).chain(chains).collect())
}

fn read(machine: &std::path::Path, me: &str, secret: &[u8; 32]) -> Result<Vec<Direct>, No> {
    let open = eravon_send::sent::open(machine, secret).map_err(|e| io(crate::send::record_fault(e)))?;
    Ok(open
        .into_iter()
        .filter_map(|(dir, recs)| {
            let last = recs.last()?.clone();
            let c = &last.carried;
            (c.from.is_empty() || c.from.eq_ignore_ascii_case(me)).then(|| Direct {
                chain: chain_of(machine, &dir),
                dir: dir.display().to_string(),
                from: c.from.clone(),
                to: c.to.clone(),
                txs: recs.iter().map(|r| r.tx_hex()).collect(),
                at: eravon_watch::order::Broadcast { nonce: last.nonce, max_fee: c.max_fee.clone(), priority_fee: c.priority_fee.clone(), gas_limit: c.gas_limit },
            })
        })
        .collect())
}

pub const CHAIN_DIR: &str = "sent-direct-chain";

enum Bare<'a> {
    Chain(&'a Path, u64),
    Tx(&'a str, u64, &'a str),
}

impl Bare<'_> {
    fn at(&self, machine: &Path) -> Option<PathBuf> {
        Some(match self {
            Bare::Chain(dir, _) => chain_at(machine, dir)?,
            Bare::Tx(tx, ..) => tx_at(machine, tx),
        })
    }

    fn put(&self, machine: &Path) -> Result<(), String> {
        let at = self.at(machine).ok_or_else(|| machine.display().to_string())?;
        if let Some(up) = at.parent() {
            std::fs::create_dir_all(up).map_err(|e| e.to_string())?;
        }
        let text = match self {
            Bare::Chain(_, chain) => chain.to_string(),
            Bare::Tx(_, nonce, from) => format!("{nonce}\n{}", from.to_ascii_lowercase()),
        };
        std::fs::write(&at, text).map_err(|e| e.to_string())
    }
}

fn chain_at(machine: &Path, dir: &Path) -> Option<PathBuf> {
    Some(machine.join(CHAIN_DIR).join(dir.file_name()?))
}

fn tx_at(machine: &Path, tx: &str) -> PathBuf {
    machine.join(TX_DIR).join(tx.trim().to_ascii_lowercase())
}

pub fn note_chain(machine: &std::path::Path, dir: &std::path::Path, chain: u64) -> Result<(), String> {
    if chain_of(machine, dir) == Some(chain) {
        return Ok(());
    }
    Bare::Chain(dir, chain).put(machine)
}

pub fn chain_of(machine: &std::path::Path, dir: &std::path::Path) -> Option<u64> {
    std::fs::read_to_string(chain_at(machine, dir)?).ok()?.trim().parse().ok()
}

pub const CALL_DIR: &str = "sent-direct-call";
pub const TX_DIR: &str = "sent-direct-tx";
pub const E_NO_CALL: &str = "E_TX_NO_CALL";
pub const E_LOST: &str = "E_TX_NOT_LANDED";
pub const E_ALL_SHORT: &str = "E_TX_ALL_SHORT";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub to: String,
    pub data: Vec<u8>,
    pub value: String,
}

type Handed = (u64, String);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    call: Call,
    sent: Vec<Handed>,
}

impl Kept {
    fn bytes(&self) -> Vec<u8> {
        let s = |v: &str| Value::Str(v.to_string());
        eravon::json::canon_bytes(&Value::Obj(vec![
            ("data".to_string(), s(&eravon::hexfmt::encode(&self.call.data))),
            ("sent".to_string(), Value::Arr(self.sent.iter().map(|(n, tx)| Value::Arr(vec![s(&n.to_string()), s(tx)])).collect())),
            ("to".to_string(), s(&self.call.to)),
            ("value".to_string(), s(&self.call.value)),
        ]))
    }

    fn of_bytes(b: &[u8]) -> Option<Kept> {
        let Ok(v) = eravon::json::parse(b) else { return Kept::of_lines(std::str::from_utf8(b).ok()?) };
        let g = |k: &str| v.member(k).and_then(|x| x.as_str());
        let row = |x: &Value| -> Option<Handed> {
            match x.as_arr()?.as_slice() {
                [n, tx] => Some((n.as_str()?.parse().ok()?, tx.as_str()?.to_string())),
                _ => None,
            }
        };
        let sent = v.member("sent")?.as_arr()?.iter().map(row).collect::<Option<Vec<_>>>()?;
        Some(Kept { call: Call { to: g("to")?.to_string(), data: eravon::hexfmt::decode(g("data")?)?, value: g("value")?.to_string() }, sent })
    }

    fn of_lines(text: &str) -> Option<Kept> {
        let mut l = text.lines();
        let (to, data, value) = (l.next()?.to_string(), eravon::hexfmt::decode(l.next()?)?, l.next()?.to_string());
        Some(Kept { call: Call { to, data, value }, sent: Vec::new() })
    }

    fn held(at: &Path) -> R<Held> {
        underway::held(at, |b| Kept::of_bytes(b).is_some())
    }
}

fn call_at(machine: &Path, dir: &Path) -> Option<PathBuf> {
    Some(machine.join(CALL_DIR).join(dir.file_name()?))
}

pub struct Keeps {
    at: PathBuf,
    call: Call,
}

impl Keeps {
    pub fn of(machine: &Path, dir: &Path, call: Call) -> Result<Keeps, String> {
        Ok(Keeps { at: call_at(machine, dir).ok_or_else(|| dir.display().to_string())?, call })
    }

    pub fn sealed(&self, sent: Vec<Handed>) -> R<Sealed> {
        underway::sealed(&self.at, &Kept { call: self.call.clone(), sent }.bytes())
    }
}

pub fn call_of(machine: &Path, dir: &Path) -> Result<Option<Call>, No> {
    let Some(at) = call_at(machine, dir) else { return Ok(None) };
    match Kept::held(&at).map_err(io)? {
        Held::Plain(b) | Held::Open(b) => Ok(Kept::of_bytes(&b).map(|k| k.call)),
        Held::Absent | Held::Unread => Ok(None),
        Held::Locked => Err(No::new(underway::LOCKED, vec![at.display().to_string()])),
    }
}

pub fn tidy(machine: &Path, dir: &Path, seal: &eravon_send::sent::Seal) {
    if let (Some(at), Ok([])) = (call_at(machine, dir), eravon_send::sent::records(dir, seal).as_deref()) {
        let _ = std::fs::remove_file(at);
    }
}

pub fn call_landed(tx: &str) {
    let Ok(machine) = eravon_store::writer::machine_dir() else { return };
    for at in within(&machine.join(CALL_DIR)) {
        let Ok(Held::Plain(b) | Held::Open(b)) = Kept::held(&at) else { continue };
        let Some(mut kept) = Kept::of_bytes(&b) else { continue };
        let Some(nonce) = kept.sent.iter().find(|(_, t)| t.eq_ignore_ascii_case(tx)).map(|(n, _)| *n) else { continue };
        kept.sent.retain(|(n, _)| *n != nonce);
        if kept.sent.is_empty() {
            let _ = std::fs::remove_file(&at);
        } else {
            let _ = underway::sealed(&at, &kept.bytes()).and_then(|s| s.land());
        }
    }
}

fn within(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).map(|e| e.path()).collect();
    all.sort();
    all
}

type Keys = Vec<(String, Option<[u8; 32]>)>;

fn keys_here(data: &str) -> Option<Keys> {
    let mut out = Keys::new();
    for i in eravon_vault::vault::read(data).ok()?.identities {
        for k in eravon_vault::store::keys_of(data, &i.address).ok()? {
            if out.iter().any(|(a, _)| a.eq_ignore_ascii_case(&k)) {
                continue;
            }
            match eravon_vault::vault::open_key(data, &k) {
                Err(eravon_vault::vfault::Fault::Locked) => return None,
                got => out.push((k, got.ok())),
            }
        }
    }
    Some(out)
}

fn in_words(b: &[u8]) -> Option<Value> {
    eravon::json::parse(b).ok()
}

pub fn put_in_order(data: &str) {
    if !underway::SEALS {
        return;
    }
    let Ok(machine) = eravon_store::writer::machine_dir() else { return };
    let root = machine.join(eravon_send::sent::DIR);
    let sends: Vec<PathBuf> = within(&root).into_iter().filter(|d| std::fs::read(d.join("0")).is_ok_and(|b| in_words(&b).is_some())).collect();
    let calls: Vec<(PathBuf, Held)> = within(&machine.join(CALL_DIR)).into_iter().filter_map(|at| Kept::held(&at).ok().map(|h| (at, h))).filter(|(_, h)| matches!(h, Held::Plain(_) | Held::Unread)).collect();
    if sends.is_empty() && calls.is_empty() {
        return;
    }
    let Some(mut keys) = keys_here(data) else { return };
    sends.iter().for_each(|dir| rows_in_order(dir, &keys));
    calls.into_iter().for_each(|(at, held)| call_in_order(&root, &at, held, &keys));
    keys.iter_mut().filter_map(|(_, k)| k.as_mut()).for_each(|k| eravon_os::wipe(k));
}

fn rows_in_order(dir: &Path, keys: &Keys) {
    use eravon_send::sent;
    let rows = within(dir);
    if standing(dir, keys).is_some_and(|r| r.is_empty()) {
        return cleared(dir, rows);
    }
    let plain: Vec<(&PathBuf, Vec<u8>, Value)> = rows.iter().filter_map(|at| std::fs::read(at).ok().and_then(|b| in_words(&b).map(|v| (at, b, v)))).collect();
    let from = |v: &Value| v.member("from").and_then(|x| x.as_str()).map(str::to_string);
    let Some(secret) = plain.iter().filter_map(|(_, _, v)| from(v)).find_map(|f| secret_of(keys, &f)) else { return };
    let seal = sent::Seal::of(secret, dir);
    let mut key = [0u8; 32];
    let name = |at: &Path| at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if eravon_seal::crypto::hkdf_sha256(secret, &[sent::SEAL_INFO.as_bytes(), name(dir).as_bytes()].concat(), &mut key) {
        for (at, b, _) in &plain {
            if let Some(s) = underway::sealed_by(&key, at, b).ok().filter(|s| seal.open(&name(at), s.bytes()).as_ref() == Some(b)) {
                let _ = s.land();
            }
        }
    }
    eravon_os::wipe(&mut key);
}

fn cleared(dir: &Path, mut rows: Vec<PathBuf>) {
    rows.sort_by_key(|at| at.file_name().and_then(|n| n.to_string_lossy().parse::<u64>().ok()));
    for at in rows {
        let _ = std::fs::remove_file(at);
    }
    let _ = std::fs::remove_dir(dir);
}

fn secret_of<'a>(keys: &'a Keys, address: &str) -> Option<&'a [u8; 32]> {
    keys.iter().find(|(a, _)| a.eq_ignore_ascii_case(address)).and_then(|(_, s)| s.as_ref())
}

fn standing(dir: &Path, keys: &Keys) -> Option<Vec<eravon_send::sent::Rec>> {
    use eravon_send::sent;
    if matches!(dir.try_exists(), Ok(false)) {
        return Some(Vec::new());
    }
    let recs = keys.iter().filter_map(|(_, s)| s.as_ref()).find_map(|s| sent::records(dir, &sent::Seal::of(s, dir)).ok())?;
    let sealed = || within(dir).iter().any(|at| std::fs::read(at).is_ok_and(|b| in_words(&b).is_none()));
    (recs.is_empty() || recs.iter().any(|r| secret_of(keys, &r.carried.from).is_some()) || sealed()).then_some(recs)
}

fn call_in_order(root: &Path, at: &Path, held: Held, keys: &Keys) {
    let Some(recs) = at.file_name().and_then(|n| standing(&root.join(n), keys)) else { return };
    if recs.is_empty() {
        let _ = std::fs::remove_file(at);
    } else if let Held::Plain(b) = held
        && let Some(mut kept) = Kept::of_bytes(&b)
    {
        kept.sent = recs.iter().map(|r| (r.nonce, r.tx_hex())).collect();
        let _ = underway::sealed(at, &kept.bytes()).and_then(|s| s.land());
    }
}

pub fn note_tx(machine: &std::path::Path, tx: &str, nonce: u64, from: &str) -> Result<(), String> {
    Bare::Tx(tx, nonce, from).put(machine)
}

fn tx_of(machine: &std::path::Path, tx: &str) -> Option<(u64, String)> {
    let text = std::fs::read_to_string(tx_at(machine, tx)).ok()?;
    let mut l = text.lines();
    Some((l.next()?.trim().parse().ok()?, l.next()?.trim().to_string()))
}

fn nowhere(w: &Wire, txs: &[String]) -> Result<bool, No> {
    eravon_chain::sending::unheld(&w.t, &w.table, txs).map_err(|e| No::new(e.name(), vec![e.detail()]))
}

fn read_back(w: &Wire, tx: &str) -> Result<Option<eravon_watch::send::Voided>, No> {
    let machine = eravon_store::writer::machine_dir().map_err(No::store)?;
    let Some((nonce, from)) = tx_of(&machine, tx) else { return Ok(None) };
    if let Some(r) = eravon_chain::sending::receipt(&w.t, &w.table, tx).map_err(|e| No::new(e.name(), vec![e.detail()]))? {
        crate::send::landed(w, r.block);
        return Ok(None);
    }
    let at = eravon_watch::order::Broadcast { nonce, max_fee: String::new(), priority_fee: String::new(), gas_limit: 0 };
    eravon_watch::send::void_check(&from, &sw(w), tx, &at).map(Some).map_err(|(n, why)| No::new(&n, vec![why]))
}

pub fn lost(w: &Wire, tx: &str) -> Result<bool, No> {
    Ok(matches!(read_back(w, tx)?, Some(eravon_watch::send::Voided::Unused { .. })) && nowhere(w, &[tx.to_string()])?)
}

pub fn gone(w: &Wire, tx: &str) -> Result<bool, No> {
    match read_back(w, tx)? {
        Some(eravon_watch::send::Voided::Void) => {
            super::underway::never(tx);
            Ok(true)
        }
        Some(eravon_watch::send::Voided::Unused { .. }) => nowhere(w, &[tx.to_string()]),
        _ => Ok(false),
    }
}

pub fn judges_on(d: &Direct, chain: u64, sole: bool) -> bool {
    match d.chain {
        Some(c) => c == chain,
        None => sole,
    }
}

pub fn find(me: &str, secret: &[u8; 32], tx: &str) -> Result<Direct, No> {
    open(me, secret)?.into_iter().find(|d| d.txs.iter().any(|t| t.eq_ignore_ascii_case(tx))).ok_or_else(|| No::new("E_V_MISSING", vec![tx.to_string()]))
}

fn sw(w: &Wire) -> eravon_watch::Wire<'_> {
    eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries }
}

fn void(dir: &std::path::Path, d: &Direct, secret: &[u8; 32]) -> Result<(), No> {
    let txs = d.txs.iter().map(|t| crate::send::hash_of(t).map(|h| (d.at.nonce, h))).collect::<Result<Vec<_>, _>>().map_err(io)?;
    let seal = eravon_send::sent::Seal::of(secret, dir);
    eravon_send::sent::void(dir, &seal, &txs).map_err(|e| io(crate::send::record_fault(e)))?;
    closed(dir, &seal);
    Ok(())
}

fn closed(dir: &Path, seal: &eravon_send::sent::Seal) {
    if let Ok(machine) = eravon_store::writer::machine_dir() {
        tidy(&machine, dir, seal);
    }
}

fn io(e: crate::fault::Fault) -> No {
    match e {
        crate::fault::Fault::Down { token, why, .. } => No::new(&token, vec![why]),
        e => No::new(e.name(), vec![e.detail()]),
    }
}

pub fn check(w: &Wire, d: &Direct, secret: &[u8; 32], sole: bool) -> Result<Checked, No> {
    let dir = std::path::Path::new(&d.dir);
    eravon_chain::read::ahead_receipts(&w.t, &w.table, &d.txs);
    for tx in &d.txs {
        if let Some(r) = eravon_chain::sending::receipt(&w.t, &w.table, tx).map_err(|e| No::new(e.name(), vec![e.detail()]))? {
            crate::send::landed(w, r.block);
            let seal = eravon_send::sent::Seal::of(secret, dir);
            eravon_send::sent::done(dir, &seal, &crate::send::hash_of(tx).map_err(io)?).map_err(|e| io(crate::send::record_fault(e)))?;
            closed(dir, &seal);
            return Ok(Checked::Done { tx: tx.clone(), block: r.block, status: r.status });
        }
    }
    if d.from.is_empty() || !judges_on(d, w.chain_id, sole) {
        return Ok(Checked::Pending(d.last().to_string()));
    }
    match eravon_watch::send::void_check(&d.from, &sw(w), d.last(), &d.at).map_err(|(n, why)| No::new(&n, vec![why]))? {
        eravon_watch::send::Voided::Void => {
            void(dir, d, secret)?;
            Ok(Checked::Void(d.last().to_string()))
        }
        eravon_watch::send::Voided::Unused { .. } if nowhere(w, &d.txs)? => Ok(lost_state(d.last())),
        _ => Ok(Checked::Pending(d.last().to_string())),
    }
}

fn lost_state(tx: &str) -> Checked {
    Checked::Lost(tx.to_string())
}


fn resend_only(data: &str, w: &Wire, d: &Direct, key: &[u8; 32], sole: bool) -> Result<Checked, No> {
    let machine = eravon_store::writer::machine_dir().map_err(No::store)?;
    let call = call_of(&machine, std::path::Path::new(&d.dir))?;
    match check(w, d, key, sole)? {
        Checked::Lost(_) => {}
        other => return Err(No::new(eravon_watch::send::NOT_VOID, vec![d.last().to_string(), other.word().to_string()])),
    }
    let call = call.ok_or_else(|| No::new(E_NO_CALL, vec![d.last().to_string()]))?;
    let key = *key;
    let all = call.data.is_empty().then(|| call.value.parse::<u128>().ok()).flatten().filter(|v| *v > 0);
    let sent = crate::send::direct(&|| Ok(key), &crate::send::Opts::default(), w, crate::send::Sender { data, who: &d.from }, &eravon_standard::call::Call { to: call.to, data: call.data }, &call.value).map_err(|f| match crate::send::fee_gap(&f.detail()) {
        Some(g) if all.is_some_and(|v| v <= g.have) => No::new(E_ALL_SHORT, vec![f.detail()]),
        _ => io(f),
    })?;
    Ok(match sent.receipt {
        Ok(Some(r)) => Checked::Done { tx: sent.tx_hash, block: r.block, status: r.status },
        _ => Checked::Pending(sent.tx_hash),
    })
}

fn give_up_only(w: &Wire, d: &Direct, secret: &[u8; 32], sole: bool) -> Result<(), No> {
    if d.from.is_empty() || !judges_on(d, w.chain_id, sole) {
        return Err(No::new(eravon_watch::send::NOT_VOID, vec![d.last().to_string()]));
    }
    match eravon_watch::send::void_check(&d.from, &sw(w), d.last(), &d.at).map_err(|(n, why)| No::new(&n, vec![why]))? {
        eravon_watch::send::Voided::Void => void(std::path::Path::new(&d.dir), d, secret),
        eravon_watch::send::Voided::Unused { .. } if nowhere(w, &d.txs)? => void(std::path::Path::new(&d.dir), d, secret),
        eravon_watch::send::Voided::Unused { done } => Err(No::new(eravon_watch::send::NOT_VOID, vec![d.last().to_string(), format!("{done} \u{2264} {}", d.at.nonce)])),
        eravon_watch::send::Voided::Held(said) => Err(No::new(eravon_watch::send::NOT_VOID, vec![d.last().to_string(), said])),
    }
}

pub fn follow_steps(flows: &mut [eravon_store::settings::Flow], txs: &[String], now: Option<&str>) -> bool {
    use eravon_literals::ethbridge::{FAILED, SENT};
    let mut moved = false;
    for s in flows.iter_mut().flat_map(|f| f.steps.iter_mut()).filter(|s| s.state == SENT && txs.iter().any(|x| x.eq_ignore_ascii_case(&s.tx))) {
        match now {
            Some(tx) => s.tx = tx.to_ascii_lowercase(),
            None => s.state = FAILED.to_string(),
        }
        moved = true;
    }
    moved
}

pub fn follow(data: &str, me: &str, d: &Direct, now: Option<&str>) -> Result<(), No> {
    eravon_vault::store::identity_turn(data, me, eravon_vault::store::identity_to_change, |t| (follow_steps(&mut t.flows, &d.txs, now), Ok(())))
    .map(|_| ())
    .map_err(No::store)
}

pub fn resend(data: &str, me: &str, w: &Wire, d: &Direct, key: &[u8; 32], sole: bool) -> Result<Checked, No> {
    let got = resend_only(data, w, d, key, sole)?;
    let tx = match &got {
        Checked::Done { tx, .. } | Checked::Pending(tx) | Checked::Void(tx) | Checked::Lost(tx) => tx.clone(),
    };
    follow(data, me, d, Some(&tx))?;
    Ok(got)
}

pub fn give_up(data: &str, me: &str, w: &Wire, d: &Direct, secret: &[u8; 32], sole: bool) -> Result<(), No> {
    give_up_only(w, d, secret, sole)?;
    follow(data, me, d, None)
}


#[cfg(test)]
mod tests {
    use eravon_literals::ethbridge as eb;

    #[test]
    fn a_resent_or_given_up_send_carries_its_flow_step_along() {
        let mut f: eravon_store::settings::Flow = eb::deposit("d1", 1, 10, "0xa1", "5", 1);
        eb::sent(&mut f, "0xAA");
        let mut done: eravon_store::settings::Flow = eb::deposit("d2", 1, 10, "0xa1", "5", 1);
        eb::sent(&mut done, "0xaa");
        eb::step_mut(&mut done, eb::STEP_DEPOSIT).state = eb::LANDED.into();
        let mut flows = vec![f, done];
        let txs = vec!["0xaa".to_string()];
        assert!(super::follow_steps(&mut flows, &txs, Some("0xBB")), "victim: one whose resent deposit stays on the old hash for good");
        assert_eq!(eb::step(&flows[0], eb::STEP_DEPOSIT).map(|s| (s.tx.clone(), s.state.clone())), Some(("0xbb".to_string(), eb::SENT.to_string())));
        assert_eq!(eb::step(&flows[1], eb::STEP_DEPOSIT).map(|s| s.tx.clone()), Some("0xaa".to_string()), "a landed step is left as it is");
        assert!(super::follow_steps(&mut flows, &["0xbb".to_string()], None));
        assert_eq!(eb::step(&flows[0], eb::STEP_DEPOSIT).map(|s| s.state.clone()), Some(eb::FAILED.to_string()), "a given-up send fails its step");
        assert!(!super::follow_steps(&mut flows, &["0xcc".to_string()], None), "no step of another send moves");
    }
}
