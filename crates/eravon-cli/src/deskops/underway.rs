use crate::fault::{Fault, R};
use eravon_standard as a1;
use eravon::json::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const ROW_DIR: &str = "sent-direct-row";
pub const UNTOLD_DIR: &str = "sent-direct-untold";

pub const UNTOLD_SECS: u64 = 86_400;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    pub owner: String,
    pub kind: String,
    pub order: String,
    pub token: String,
    pub amount: String,
    pub payee: String,
    pub once: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub chain: u64,
    pub from: String,
    pub nonce: u64,
    pub hash: String,
    pub to: String,
    pub data: Vec<u8>,
    pub value: String,
    pub at: u64,
    pub never: bool,
    pub about: About,
}

impl Row {
    fn same_send(&self, o: &Row) -> bool {
        (self.chain, self.nonce, &self.data, &self.value) == (o.chain, o.nonce, &o.data, &o.value) && self.from == o.from && self.to == o.to
    }

    pub fn went_to(&self, instance: &str) -> bool {
        let named = [&self.about.order, &self.about.payee].iter().any(|x| x.eq_ignore_ascii_case(instance));
        let paid = || self.to.eq_ignore_ascii_case(instance) || a1::call::erc20_transfer(&self.to, instance, &[0; 32]).is_ok_and(|c| self.data.get(..36) == c.data.get(..36));
        !self.never && (named || self.about.kind.is_empty() && paid())
    }

    fn bytes(&self) -> Vec<u8> {
        let s = |k: &str, v: &str| (k.to_string(), Value::Str(v.to_string()));
        let a = &self.about;
        eravon::json::canon_bytes(&Value::Obj(vec![
            s("amount", &a.amount),
            s("at", &self.at.to_string()),
            s("chain", &self.chain.to_string()),
            s("data", &eravon::hexfmt::encode(&self.data)),
            s("from", &self.from),
            s("hash", &self.hash),
            s("kind", &a.kind),
            ("never".to_string(), Value::Bool(self.never)),
            s("nonce", &self.nonce.to_string()),
            s("order", &a.order),
            s("owner", &a.owner),
            s("payee", &a.payee),
            s("to", &self.to),
            s("token", &a.token),
            s("value", &self.value),
        ]))
    }

    fn of_bytes(b: &[u8]) -> Option<Row> {
        let v = eravon::json::parse(b).ok()?;
        let g = |k: &str| v.member(k).and_then(|x| x.as_str()).map(str::to_string);
        let n = |k: &str| g(k)?.parse::<u64>().ok();
        Some(Row {
            chain: n("chain")?,
            from: g("from")?,
            nonce: n("nonce")?,
            hash: g("hash")?,
            to: g("to")?,
            data: eravon::hexfmt::decode(&g("data")?)?,
            value: g("value")?,
            at: n("at")?,
            never: matches!(v.member("never"), Some(Value::Bool(true))),
            about: About { owner: g("owner")?, kind: g("kind")?, order: g("order")?, token: g("token")?, amount: g("amount")?, payee: g("payee")?, once: false },
        })
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn machine() -> R<PathBuf> {
    eravon_store::writer::machine_dir().map_err(|e| crate::send::record_fault(e.detail()))
}

const SEAL_INFO: &str = "eravon cli-underway/1";
const NONCE: usize = 24;

fn seal_key() -> Option<[u8; 32]> {
    let mut k = [0u8; 32];
    eravon_seal::keybox::with_master(|mk| eravon_seal::crypto::hkdf_sha256(mk, SEAL_INFO.as_bytes(), &mut k)).is_ok_and(|ok| ok).then_some(k)
}

fn name_of(at: &Path) -> Vec<u8> {
    at.file_name().map(|n| n.to_string_lossy().into_owned().into_bytes()).unwrap_or_default()
}

pub(super) const LOCKED: &str = "E_VAULT_LOCKED";

pub(super) const SEALS: bool = true;

pub struct Sealed {
    at: PathBuf,
    bytes: Vec<u8>,
}

impl Sealed {
    pub fn land(&self) -> R<()> {
        use eravon_glue::landing::{land_over, mkdir, Readers};
        let said = |t: eravon_glue::landing::Trouble| crate::send::record_fault(format!("{} {}", t.subject(), t.said().unwrap_or_default()));
        mkdir(eravon_os::parent_dir(&self.at)).map_err(said)?;
        land_over(Readers::Owner, &self.at, &self.bytes).map_err(said)
    }

    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

pub(super) fn sealed(at: &Path, plain: &[u8]) -> R<Sealed> {
    if !SEALS {
        return Ok(Sealed { at: at.to_path_buf(), bytes: plain.to_vec() });
    }
    let locked = || Fault::Down { layer: "H2", token: LOCKED.to_string(), why: "上锁了,这一笔没有交给节点".to_string() };
    let mut k = seal_key().ok_or_else(locked)?;
    let got = sealed_by(&k, at, plain);
    eravon_os::wipe(&mut k);
    got
}

pub(super) fn sealed_by(k: &[u8; 32], at: &Path, plain: &[u8]) -> R<Sealed> {
    let mut nonce = [0u8; NONCE];
    eravon_os::fill_random(&mut nonce).map_err(|e| crate::send::record_fault(format!("{}: {e}", eravon_os::ENTROPY_SOURCE)))?;
    let body = eravon_seal::crypto::xchacha_seal(k, &nonce, &name_of(at), plain).ok_or_else(|| crate::send::record_fault("seal".to_string()))?;
    Ok(Sealed { at: at.to_path_buf(), bytes: [nonce.to_vec(), body].concat() })
}

pub(super) enum Held {
    Absent,
    Locked,
    Unread,
    Plain(Vec<u8>),
    Open(Vec<u8>),
}

pub(super) fn held(at: &Path, plain: fn(&[u8]) -> bool) -> R<Held> {
    let b = match std::fs::read(at) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Held::Absent),
        Err(e) => return Err(crate::send::record_fault(format!("{}: {e}", at.display()))),
    };
    if plain(&b) {
        return Ok(Held::Plain(b));
    }
    let Some(mut k) = seal_key() else { return Ok(Held::Locked) };
    let got = b.split_at_checked(NONCE).and_then(|(nonce, body)| eravon_seal::crypto::xchacha_open(&k, nonce.try_into().ok()?, &name_of(at), body));
    eravon_os::wipe(&mut k);
    Ok(got.map_or(Held::Unread, Held::Open))
}

fn read(at: &Path) -> Option<Vec<u8>> {
    match held(at, |b| eravon::json::parse(b).is_ok()).ok()? {
        Held::Plain(b) => {
            let _ = land(at, &b);
            Some(b)
        }
        Held::Open(b) => Some(b),
        Held::Absent | Held::Locked | Held::Unread => None,
    }
}

fn land(at: &Path, plain: &[u8]) -> R<()> {
    sealed(at, plain)?.land()
}

fn row_at(machine: &Path, hash: &str) -> PathBuf {
    machine.join(ROW_DIR).join(hash.trim().to_ascii_lowercase())
}

fn all(machine: &Path) -> Vec<Row> {
    let Ok(l) = std::fs::read_dir(machine.join(ROW_DIR)) else { return Vec::new() };
    l.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).filter_map(|e| Row::of_bytes(&read(&e.path())?)).collect()
}

pub fn of(owners: &[String]) -> Vec<Row> {
    machine().map(|m| all(&m)).unwrap_or_default().into_iter().filter(|r| owners.iter().any(|o| r.about.owner.eq_ignore_ascii_case(o))).collect()
}

pub fn flying(chain: u64, from: &str) -> Vec<(u64, String)> {
    machine().map(|m| all(&m)).unwrap_or_default().into_iter().filter(|r| r.chain == chain && !r.never && r.from.eq_ignore_ascii_case(from)).map(|r| (r.nonce, r.hash)).collect()
}

pub fn holds(hash: &str) -> bool {
    machine().is_ok_and(|m| row_at(&m, hash).is_file())
}

pub fn kept(hash: &str) {
    if let Ok(m) = machine() {
        let _ = std::fs::remove_file(row_at(&m, hash));
    }
}

pub fn never(hash: &str) {
    let Ok(m) = machine() else { return };
    let at = row_at(&m, hash);
    if let Some(r) = read(&at).and_then(|b| Row::of_bytes(&b)).filter(|r| !r.never) {
        let _ = land(&at, &Row { never: true, ..r }.bytes());
    }
}

#[derive(Debug, Default)]
struct Heard {
    txs: Vec<String>,
    untold: Vec<PathBuf>,
}

#[derive(Debug, Default)]
pub struct Asker(Mutex<Heard>);

impl Asker {
    fn with<T>(&self, f: impl FnOnce(&mut Heard) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn last(&self) -> Option<String> {
        self.with(|h| h.txs.last().cloned())
    }

    pub fn answered(&self) {
        for at in self.with(|h| std::mem::take(&mut h.untold)) {
            let _ = std::fs::remove_file(at);
        }
    }

    fn sent(&self, tx: &str) {
        self.with(|h| h.txs.push(tx.to_ascii_lowercase()));
    }

    fn owes(&self, at: PathBuf) {
        self.with(|h| if !h.untold.contains(&at) { h.untold.push(at) });
    }
}

thread_local! {
    static HERE: RefCell<Option<Arc<Asker>>> = const { RefCell::new(None) };
}

pub fn under<T>(asker: Option<Arc<Asker>>, f: impl FnOnce() -> T) -> T {
    struct Back(Option<Arc<Asker>>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.with(|h| *h.borrow_mut() = self.0.take());
        }
    }
    let _back = Back(HERE.with(|h| std::mem::replace(&mut *h.borrow_mut(), asker)));
    f()
}

fn here() -> Option<Arc<Asker>> {
    HERE.with(|h| h.borrow().clone())
}

pub fn told_of(tx: &str) {
    if let Some(a) = here() {
        a.sent(tx);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn note(chain: u64, from: &str, to: &str, data: &[u8], value: &str, about: Option<&About>, nonce: u64, hash: &str) -> R<()> {
    let asker = here();
    let m = match machine() {
        Ok(m) => m,
        Err(_) if about.is_none() && asker.is_none() => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut row = Row { chain, from: from.to_ascii_lowercase(), nonce, hash: hash.to_ascii_lowercase(), to: to.to_ascii_lowercase(), data: data.to_vec(), value: value.to_string(), at: now(), never: false, about: About::default() };
    let before: Vec<Row> = all(&m).into_iter().filter(|r| r.same_send(&row)).collect();
    row.about = match (about, before.first(), &asker) {
        (Some(a), ..) => a.clone(),
        (None, Some(r), _) => r.about.clone(),
        (None, None, Some(_)) => About { owner: row.from.clone(), ..About::default() },
        (None, None, None) => return Ok(()),
    };
    if before.iter().any(|r| r.hash == row.hash && !r.never) {
        told_of(&row.hash);
        return Ok(());
    }
    crate::deskops::direct::note_tx(&m, &row.hash, nonce, &row.from).map_err(crate::send::record_fault)?;
    land(&row_at(&m, &row.hash), &row.bytes())?;
    for r in before.iter().filter(|r| r.hash != row.hash) {
        let _ = std::fs::remove_file(row_at(&m, &r.hash));
    }
    told_of(&row.hash);
    Ok(())
}

fn untold_at(machine: &Path, dir: &Path) -> Option<PathBuf> {
    Some(machine.join(UNTOLD_DIR).join(dir.file_name()?))
}

pub fn owe(dir: &Path, about: Option<&About>, r: &eravon_send::sent::Rec) -> R<()> {
    let (Some(a), Some(_)) = (here(), about.filter(|a| a.once)) else { return Ok(()) };
    let at = untold_at(&machine()?, dir).ok_or_else(|| crate::send::record_fault(dir.display().to_string()))?;
    let s = |k: &str, v: &str| (k.to_string(), Value::Str(v.to_string()));
    let c = &r.carried;
    let text = eravon::json::canon_bytes(&Value::Obj(vec![s("at", &now().to_string()), s("gas", &c.gas_limit.to_string()), s("max", &c.max_fee), s("nonce", &r.nonce.to_string()), s("tip", &c.priority_fee), s("tx", &r.tx_hex())]));
    land(&at, &text)?;
    a.owes(at);
    Ok(())
}

fn asks_by_itself() -> bool {
    here().is_some() || !crate::home::windowed()
}

pub fn owed(dir: &Path, from: &str, to: &str) -> Option<eravon_send::sent::Rec> {
    if !asks_by_itself() {
        return None;
    }
    let at = untold_at(&machine().ok()?, dir)?;
    let v = eravon::json::parse(&read(&at)?).ok()?;
    let g = |k: &str| v.member(k).and_then(|x| x.as_str()).map(str::to_string);
    if now().saturating_sub(g("at")?.parse().ok()?) >= UNTOLD_SECS {
        let _ = std::fs::remove_file(&at);
        return None;
    }
    let carried = eravon_send::sent::Carried { max_fee: g("max")?, priority_fee: g("tip")?, gas_limit: g("gas")?.parse().ok()?, from: from.to_string(), to: to.to_string() };
    Some(eravon_send::sent::Rec { nonce: g("nonce")?.parse().ok()?, tx: crate::send::hash_of(&g("tx")?).ok()?, carried })
}

pub fn over(dir: &Path) {
    if !asks_by_itself() {
        return;
    }
    let Some(at) = machine().ok().and_then(|m| untold_at(&m, dir)) else { return };
    match here() {
        Some(a) => a.owes(at),
        None => {
            let _ = std::fs::remove_file(at);
        }
    }
}

pub fn drop_owed(dir: &Path) {
    if let Some(at) = machine().ok().and_then(|m| untold_at(&m, dir)) {
        let _ = std::fs::remove_file(at);
    }
}

pub fn said_with(f: Fault, asker: &Asker) -> Fault {
    match (f, asker.last()) {
        (Fault::Down { layer, token, why }, Some(tx)) if token == OUTCOME_LOST => Fault::Down { layer, token, why: with_tx(&why, &tx) },
        (f, _) => f,
    }
}

pub const OUTCOME_LOST: &str = "E_OUTCOME_LOST";

pub fn with_tx(said: &str, tx: &str) -> String {
    format!("{said} (tx {tx})")
}
