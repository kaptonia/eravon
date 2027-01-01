use crate::host::Host;
use crate::safe::{buyer_of, opened, sealed, Entropy, Kdf, Lack, Order, ENTROPY_LEN};
use crate::say::{arr_of, num_of, str_of};
use eravon_galeed::vault::{Key, Zeroizing};
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_literals::literals as lit;
use eravon_terms::form::{b64url_decode, b64url_encode};

#[derive(Clone, Debug, PartialEq)]
pub struct Inside {
    pub address: String,
    pub at: u64,
    pub entropy: Entropy,
    pub orders: Vec<Order>,
    pub marks: Vec<Raw>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NotOurs,
    AppBackup,
    Newer,
    Shape,
    Password,
}

#[derive(Debug)]
pub struct Shut {
    pub kdf: Kdf,
    sealed: Vec<u8>,
}

const STARTS: &[u8] = b"{\"ct\":\"";

fn about(kdf: &Kdf) -> String {
    String::from_utf8(write(&Out::O(vec![("kdf", kdf.out()), ("v", Out::S(lit::WEB_RECOVERY.to_string()))]))).unwrap_or_default()
}

fn sum(kdf: &Kdf, sealed: &[u8]) -> String {
    let mut b = about(kdf).into_bytes();
    b.extend_from_slice(sealed);
    eravon_galeed::hash::hex_encode(&eravon_galeed::hash::sha256(&b))
}

fn file(kdf: &Kdf, sealed: &[u8]) -> Vec<u8> {
    let (nonce, ct) = sealed.split_at(eravon_galeed::vault::NONCE_LEN.min(sealed.len()));
    write(&Out::O(vec![
        ("ct", Out::S(b64url_encode(ct))),
        ("kdf", kdf.out()),
        ("nonce", Out::S(b64url_encode(nonce))),
        ("sum", Out::S(sum(kdf, sealed))),
        ("v", Out::S(lit::WEB_RECOVERY.to_string())),
    ]))
}

pub fn made(host: &Host, kdf: &Kdf, key: &Key, i: &Inside) -> Result<Vec<u8>, Lack> {
    let s = |t: &str| Raw::Str(t.to_string());
    let n = |n: u64| Raw::Num(n.to_string());
    let of = |m: Vec<(&str, Raw)>| Raw::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    let mine = |o: &&Order| eravon_link::pack::pack(o.pack.as_bytes()).is_ok_and(|p| p.receipt.buyer_key.eq_ignore_ascii_case(&i.address));
    let marks = i.marks.iter().cloned().chain(i.orders.iter().filter(|o| !mine(o)).filter_map(crate::agents::order_raw)).collect();
    let orders = i.orders.iter().filter(mine).map(|o| of(vec![("at", n(o.at)), ("pack", s(&o.pack))])).collect();
    let doc = of(vec![("address", s(&i.address)), ("at", n(i.at)), ("entropy", s(&b64url_encode(&i.entropy))), ("marks", Raw::Arr(marks)), ("orders", Raw::Arr(orders))]);
    let plain = Zeroizing::new(doc.write());
    Ok(file(kdf, &sealed(host, key, &plain, &about(kdf))?))
}

pub fn shut(bytes: &[u8]) -> Result<Shut, Refused> {
    if bytes.starts_with(lit::BACKUP_MAGIC.as_bytes()) {
        return Err(Refused::AppBackup);
    }
    let v = read_raw(bytes).map_err(|_| if bytes.starts_with(STARTS) { Refused::Shape } else { Refused::NotOurs })?;
    let form = str_of(&v, "v").ok_or(Refused::NotOurs)?;
    if form != lit::WEB_RECOVERY {
        let head = lit::WEB_RECOVERY.trim_end_matches(|c: char| c.is_ascii_digit());
        return Err(if form.starts_with(head) { Refused::Newer } else { Refused::NotOurs });
    }
    let read = || {
        let kdf = Kdf::read(v.get("kdf")?)?;
        let sealed = [b64url_decode(&str_of(&v, "nonce")?)?, b64url_decode(&str_of(&v, "ct")?)?].concat();
        (v.write() == file(&kdf, &sealed)).then_some(Shut { kdf, sealed })
    };
    read().ok_or(Refused::Shape)
}

impl Shut {
    pub fn open(&self, key: &Key) -> Result<Inside, Refused> {
        let plain = opened(key, &self.sealed, &about(&self.kdf)).ok_or(Refused::Password)?;
        let v = read_raw(&plain).map_err(|_| Refused::Shape)?;
        let read = || {
            let address = str_of(&v, "address")?;
            let entropy = Zeroizing::new(b64url_decode(&str_of(&v, "entropy")?)?);
            if entropy.len() != ENTROPY_LEN || buyer_of(&entropy)?.address != address {
                return None;
            }
            let orders = arr_of(&v, "orders").iter().map(|o| Order::of(&str_of(o, "pack")?, |b| b.eq_ignore_ascii_case(&address), num_of(o, "at")?).ok()).collect::<Option<Vec<_>>>()?;
            let (agents, marks): (Vec<Raw>, Vec<Raw>) = arr_of(&v, "marks").iter().cloned().partition(|m| crate::agents::order_read(m).is_some());
            let orders = orders.into_iter().chain(agents.iter().filter_map(crate::agents::order_read)).collect();
            Some(Inside { at: num_of(&v, "at")?, entropy, orders, marks, address })
        };
        read().ok_or(Refused::Shape)
    }
}

pub fn name(address: &str, at: u64) -> String {
    format!("{}{}-{}{}", lit::WEB_RECOVERY_STEM, &address[..6.min(address.len())], crate::when::day(at), lit::BACKUP_SUFFIX)
}
