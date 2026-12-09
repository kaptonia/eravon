use crate::cryptox;
use crate::hexform;
use crate::json::{self, Value};
use crate::tokens::{EntryType, Token};

#[derive(Clone, Debug)]
pub struct Entry {
    pub bytes: Vec<u8>,
    pub id: [u8; 32],
    pub value: Value,
    pub entry_type: String,
    pub kind: EntryType,
    pub author: String,
    pub seq: u64,
    pub prev: Option<String>,
    pub body: Value,
}

impl Entry {
    pub fn id_hex(&self) -> String {
        hexform::encode(&self.id)
    }
}

pub const CARRIED_MAX: usize = 130_752;

pub fn entry_id(b: &[u8]) -> [u8; 32] {
    cryptox::sha256(b)
}

pub fn check(b: &[u8]) -> Result<Entry, Token> {
    let e = crate::envelope::accept(b)?;
    let v = e.value;
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let entry_type = text("entryType");
    Ok(Entry {
        bytes: b.to_vec(),
        id: e.entry_id,
        kind: EntryType::of(&entry_type),
        entry_type,
        author: text("judge"),
        seq: v.get("seq").and_then(Value::as_int).unwrap_or_default(),
        prev: v.get("prev").and_then(Value::as_str).map(str::to_string),
        body: v.get("body").cloned().unwrap_or(Value::Null),
        value: v,
    })
}

pub fn b6_bytes(v: &Value) -> Vec<u8> {
    match v {
        Value::Obj(ms) => crate::sign::b6_of(ms).unwrap_or_default(),
        other => json::canon_bytes(other),
    }
}

pub fn message(domain: &str, presig: &[u8; 32]) -> Vec<u8> {
    crate::sign::message(domain.as_bytes(), presig)
}

pub fn eip191_digest(m: &[u8]) -> [u8; 32] {
    crate::sign::digest(m)
}

pub fn presig_and_digest(preimage: &[u8], domain: &str) -> ([u8; 32], [u8; 32]) {
    let presig = cryptox::sha256(preimage);
    (presig, eip191_digest(&message(domain, &presig)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cap_is_the_last_word_one_transaction_carries() {
        assert_eq!(CARRIED_MAX % 32, 0);
        assert!(CARRIED_MAX + 100 + 192 <= 131_072);
        assert!(CARRIED_MAX + 32 + 100 + 192 > 131_072, "下一个整字即越界");
    }
}
