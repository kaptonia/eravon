use crate::host::Host;
use crate::say::{num_of, str_of};
use crate::shelf::{Change, Shelf};
use eravon_galeed::vault::{self, Key, Zeroizing, KDF_P, KDF_R, KEY_LEN, NONCE_LEN, SALT_LEN};
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_terms::form::{b64url_decode, b64url_encode};

pub const VAULT: &str = "vault";
pub const TRIES: &str = "tries";
pub const BACKUP: &str = "backup";
pub const MARKS: &str = "marks";
pub const PREFS: &str = "prefs";
pub const ORDERS: &str = "order/";
pub const TRIES_MAX: u32 = eravon_literals::constants::PASSCODE_MAX_ATTEMPTS;
pub const ENTROPY_LEN: usize = 16;

pub type Entropy = Zeroizing<Vec<u8>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    Random,
    Memory,
}

impl Lack {
    pub fn code(self) -> &'static str {
        match self {
            Lack::Random => "E_WEB_RANDOM",
            Lack::Memory => "E_WEB_MEMORY",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Lack::Random => "the browser gave no random bytes",
            Lack::Memory => "the browser gave no memory for opening the passcode (256 MB)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kdf {
    pub log_n: u8,
    pub salt: [u8; SALT_LEN],
}

impl Kdf {
    pub fn fresh(host: &Host) -> Result<Kdf, Lack> {
        Ok(Kdf { log_n: vault::LOG_N, salt: host.bytes().ok_or(Lack::Random)? })
    }

    pub fn out(&self) -> Out {
        Out::O(vec![("logN", Out::N(self.log_n.into())), ("p", Out::N(KDF_P.into())), ("r", Out::N(KDF_R.into())), ("salt", Out::S(b64url_encode(&self.salt)))])
    }

    pub fn read(v: &Raw) -> Option<Kdf> {
        let Raw::Obj(m) = v else { return None };
        let k = Kdf { log_n: u8::try_from(num_of(v, "logN")?).ok()?, salt: b64url_decode(&str_of(v, "salt")?)?.try_into().ok()? };
        (m.len() == 4 && num_of(v, "r") == Some(KDF_R.into()) && num_of(v, "p") == Some(KDF_P.into())).then_some(k)
    }

    fn bytes(&self) -> Option<usize> {
        (128 * KDF_R as usize).checked_mul(1usize.checked_shl(self.log_n.into())?)?.checked_add(1 << 20)
    }

    pub fn key(&self, host: &Host, passcode: &str) -> Result<Option<Key>, Lack> {
        if !vault::admits(self.log_n) {
            return Ok(None);
        }
        if !self.bytes().is_some_and(host.room) {
            return Err(Lack::Memory);
        }
        Ok(vault::passcode_key(passcode.as_bytes(), &self.salt, self.log_n))
    }
}

pub fn sealed(host: &Host, key: &[u8; KEY_LEN], plain: &[u8], about: &str) -> Result<Vec<u8>, Lack> {
    let nonce: [u8; NONCE_LEN] = host.bytes().ok_or(Lack::Random)?;
    let s = vault::seal_bound_at(key, &nonce, plain, about.as_bytes()).ok_or(Lack::Memory)?;
    Ok([&nonce[..], &s].concat())
}

pub fn opened(key: &[u8; KEY_LEN], sealed: &[u8], about: &str) -> Option<Zeroizing<Vec<u8>>> {
    let (nonce, ct) = sealed.split_at_checked(NONCE_LEN)?;
    vault::open_bound(key, nonce, ct, about.as_bytes())
}

fn key_of(b: &[u8]) -> Option<Key> {
    let mut k = Zeroizing::new([0u8; KEY_LEN]);
    if b.len() != KEY_LEN {
        return None;
    }
    k.copy_from_slice(b);
    Some(k)
}

fn words_key(entropy: &[u8]) -> Key {
    let mut said = Zeroizing::new(b"eravon web: the words open the master key\n".to_vec());
    said.extend_from_slice(entropy);
    Zeroizing::new(eravon_galeed::hash::sha256(&said))
}

pub fn words_of(entropy: &[u8]) -> Option<Vec<String>> {
    Some(Zeroizing::new(eravon_galeed::words::from_entropy(entropy)?).split(' ').map(str::to_string).collect())
}

pub struct Buyer {
    pub address: String,
    pub key: Key,
}

pub fn buyer_of(entropy: &[u8]) -> Option<Buyer> {
    let phrase = Zeroizing::new(eravon_galeed::words::from_entropy(entropy)?);
    let seed = Zeroizing::new(eravon_galeed::words::seed(&phrase, "")?);
    let key = Zeroizing::new(eravon_order_form::derive::at(&*seed, &path()?).ok()?);
    Some(Buyer { address: eravon_order_form::derive::address(&key).ok()?, key })
}

pub fn path() -> Option<String> {
    eravon_order_form::derive::path_of(eravon_order_form::derive::ROLE_BUYER, 0).ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Safe {
    pub address: String,
    pub at: u64,
    pub kdf: Kdf,
    pass: Vec<u8>,
    key: Vec<u8>,
    words: Vec<u8>,
    spare: Vec<u8>,
}

pub struct Open {
    pub address: String,
    pub master: Key,
    pub passcode: Key,
}

const MEMBERS: [&str; 8] = ["address", "at", "kdf", "key", "pass", "spare", "v", "words"];

impl Safe {
    fn about(address: &str, what: &str) -> String {
        format!("vault/{what}\n{address}")
    }

    pub fn new(host: &Host, entropy: &[u8], address: &str, at: u64, kdf: Kdf, passcode: Key) -> Result<(Safe, Open), Lack> {
        let master = Zeroizing::new(host.bytes::<KEY_LEN>().ok_or(Lack::Random)?);
        let about = |w| Safe::about(address, w);
        let safe = Safe {
            address: address.to_string(),
            at,
            kdf,
            pass: sealed(host, &passcode, &*master, &about("pass"))?,
            key: sealed(host, &master, &*passcode, &about("key"))?,
            words: sealed(host, &master, entropy, &about("words"))?,
            spare: sealed(host, &words_key(entropy), &*master, &about("spare"))?,
        };
        Ok((safe, Open { address: address.to_string(), master, passcode }))
    }

    pub fn resealed(&self, host: &Host, master: &Key, kdf: Kdf, passcode: Key) -> Result<(Safe, Open), Lack> {
        let about = |w| Safe::about(&self.address, w);
        let safe = Safe { kdf, pass: sealed(host, &passcode, &**master, &about("pass"))?, key: sealed(host, master, &*passcode, &about("key"))?, ..self.clone() };
        Ok((safe, Open { address: self.address.clone(), master: master.clone(), passcode }))
    }

    pub fn master_by_passcode(&self, passcode: &Key) -> Option<Key> {
        key_of(&opened(passcode, &self.pass, &Safe::about(&self.address, "pass"))?)
    }

    pub fn master_by_words(&self, entropy: &[u8]) -> Option<Key> {
        key_of(&opened(&words_key(entropy), &self.spare, &Safe::about(&self.address, "spare"))?)
    }

    pub fn open(&self, master: Key) -> Option<Open> {
        let passcode = key_of(&opened(&master, &self.key, &Safe::about(&self.address, "key"))?)?;
        Some(Open { address: self.address.clone(), master, passcode })
    }

    pub fn entropy(&self, master: &Key) -> Option<Entropy> {
        opened(master, &self.words, &Safe::about(&self.address, "words"))
    }

    pub fn change(&self) -> Change {
        let part = |b: &[u8]| Out::S(b64url_encode(b));
        let doc = Out::O(vec![
            ("address", Out::S(self.address.clone())),
            ("at", Out::N(self.at)),
            ("kdf", self.kdf.out()),
            ("key", part(&self.key)),
            ("pass", part(&self.pass)),
            ("spare", part(&self.spare)),
            ("v", Out::N(1)),
            ("words", part(&self.words)),
        ]);
        (VAULT.to_string(), Some(write(&doc)))
    }

    pub fn read(shelf: &Shelf) -> Result<Option<Safe>, String> {
        let Some(b) = shelf.get(VAULT) else { return Ok(None) };
        let v = read_raw(b).map_err(str::to_string)?;
        let part = |k: &str| str_of(&v, k).and_then(|s| b64url_decode(&s));
        let read = || {
            let Raw::Obj(m) = &v else { return None };
            if m.len() != MEMBERS.len() || num_of(&v, "v") != Some(1) {
                return None;
            }
            let address = str_of(&v, "address").filter(|a| eravon_galeed::hexform::is_hex20(a))?;
            Some(Safe { address, at: num_of(&v, "at")?, kdf: Kdf::read(v.get("kdf")?)?, pass: part("pass")?, key: part("key")?, words: part("words")?, spare: part("spare")? })
        };
        read().map(Some).ok_or_else(|| format!("{VAULT}: members or version"))
    }
}

pub fn tries(shelf: &Shelf) -> u32 {
    match shelf.get(TRIES) {
        None => 0,
        Some(b) => read_raw(b).ok().and_then(|v| num_of(&v, "wrong")).map_or(TRIES_MAX, |n| u32::try_from(n).unwrap_or(TRIES_MAX).min(TRIES_MAX)),
    }
}

pub fn tries_change(wrong: u32) -> Change {
    (TRIES.to_string(), (wrong > 0).then(|| write(&Out::O(vec![("wrong", Out::N(wrong.into()))]))))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    pub at: u64,
    pub name: String,
    pub salt: [u8; SALT_LEN],
    pub orders: Vec<String>,
    pub marks: Vec<String>,
}

impl Handed {
    pub fn change(&self) -> Change {
        let doc = Out::O(vec![
            ("at", Out::N(self.at)),
            ("marks", Out::A(self.marks.iter().cloned().map(Out::S).collect())),
            ("name", Out::S(self.name.clone())),
            ("orders", Out::A(self.orders.iter().cloned().map(Out::S).collect())),
            ("salt", Out::S(b64url_encode(&self.salt))),
        ]);
        (BACKUP.to_string(), Some(write(&doc)))
    }

    pub fn read(shelf: &Shelf) -> Option<Handed> {
        let v = read_raw(shelf.get(BACKUP)?).ok()?;
        let orders = crate::say::arr_of(&v, "orders").iter().map(|o| o.as_str().map(str::to_string)).collect::<Option<_>>()?;
        Some(Handed { at: num_of(&v, "at")?, name: str_of(&v, "name")?, salt: b64url_decode(&str_of(&v, "salt")?)?.try_into().ok()?, orders, marks: crate::say::arr_of(&v, "marks").iter().filter_map(|m| m.as_str().map(str::to_string)).collect() })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub id: String,
    pub at: u64,
    pub pack: String,
}

impl Order {
    pub fn of(pack: &str, ours: impl Fn(&str) -> bool, at: u64) -> Result<Order, String> {
        let p = eravon_link::pack::pack(pack.as_bytes()).map_err(|f| f.token.name().to_string())?;
        if !ours(&p.receipt.buyer_key) {
            return Err("E_WEB_ANOTHER_BUYER".to_string());
        }
        Ok(Order { id: p.case_id, at, pack: pack.to_string() })
    }

    pub fn change(&self, host: &Host, master: &Key) -> Result<Change, Lack> {
        let key = format!("{ORDERS}{}", self.id);
        let doc = write(&Out::O(vec![("at", Out::N(self.at)), ("pack", Out::S(self.pack.clone()))]));
        let b = sealed(host, master, &doc, &key)?;
        Ok((key, Some(b)))
    }

    pub fn read(shelf: &Shelf, master: &Key, id: &str) -> Option<Order> {
        let key = format!("{ORDERS}{id}");
        let v = read_raw(&opened(master, shelf.get(&key)?, &key)?).ok()?;
        Some(Order { id: id.to_string(), at: num_of(&v, "at")?, pack: str_of(&v, "pack")? })
    }
}

pub fn order_ids(shelf: &Shelf) -> Vec<String> {
    shelf.under(ORDERS).map(str::to_string).collect()
}

pub fn marks_change(host: &Host, master: &Key, marks: &[Raw]) -> Result<Change, Lack> {
    if marks.is_empty() {
        return Ok((MARKS.to_string(), None));
    }
    Ok((MARKS.to_string(), Some(sealed(host, master, &Raw::Arr(marks.to_vec()).write(), MARKS)?)))
}

pub fn marks(shelf: &Shelf, master: &Key) -> Option<Vec<Raw>> {
    let Some(b) = shelf.get(MARKS) else { return Some(Vec::new()) };
    match read_raw(&opened(master, b, MARKS)?).ok()? {
        Raw::Arr(a) => Some(a),
        _ => None,
    }
}
