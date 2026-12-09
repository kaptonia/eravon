#[cfg(not(feature = "ablate-k1-accept-thirteen"))]
use crate::body;
use crate::cryptox;
#[cfg(not(feature = "ablate-k1-accept-thirteen"))]
use crate::hexform;
use crate::json::{self, Value};
#[cfg(not(feature = "ablate-k1-accept-thirteen"))]
use crate::sign;
use crate::token::Token;

pub const KEYS: [&str; 7] = ["spec", "entryType", "judge", "seq", "prev", "body", "sig"];
pub const KEY_ENTRY_TYPE: &str = KEYS[1];
pub const KEY_JUDGE: &str = KEYS[2];
pub const KEY_SEQ: &str = KEYS[3];
pub const KEY_BODY: &str = KEYS[5];

pub fn assemble<E>(author: &str, entry_type: &str, seq: u64, prev: Option<&str>, body: Value, sign: impl FnOnce(&[u8]) -> Result<String, E>) -> Result<Result<Vec<u8>, Token>, E> {
    let [k_spec, k_type, k_judge, k_seq, k_prev, k_body, k_sig] = KEYS;
    let mut members = vec![
        (k_spec.to_string(), Value::Str(crate::LAW.to_string())),
        (k_type.to_string(), Value::Str(entry_type.to_string())),
        (k_judge.to_string(), Value::Str(author.to_string())),
        (k_seq.to_string(), Value::Int(seq)),
        (k_prev.to_string(), prev.map_or(Value::Null, |p| Value::Str(p.to_string()))),
        (k_body.to_string(), body),
    ];
    let unsigned = match json::canonical(&Value::Obj(members.clone())) {
        Ok(b) => b,
        Err(t) => return Ok(Err(t)),
    };
    members.push((k_sig.to_string(), Value::Str(sign(&unsigned)?)));
    Ok(json::canonical(&Value::Obj(members)))
}

pub struct Entry {
    pub value: Value,
    pub entry_id: [u8; 32],
}

impl Entry {
    pub fn body_of_type(&self, entry_type: &str) -> Option<&Value> {
        (self.value.get(KEYS[1]).and_then(Value::as_str) == Some(entry_type)).then(|| self.value.get(KEYS[5])).flatten()
    }
}

#[cfg(not(feature = "ablate-k1-accept-thirteen"))]
pub fn accept(b: &[u8]) -> Result<Entry, Token> {
    let value = json::accept(b)?;
    let obj = value.as_obj().ok_or(Token::Envelope)?;
    if KEYS.iter().any(|k| value.get(k).is_none()) {
        return Err(Token::EnvelopeMissing);
    }
    if obj.iter().any(|(k, _)| !KEYS.contains(&k.as_str())) {
        return Err(Token::EnvelopeClosed);
    }
    if value.get("spec").and_then(Value::as_str) != Some(crate::LAW) {
        return Err(Token::Spec);
    }
    let entry_type = value.get("entryType").filter(|v| body::is_token(v)).and_then(Value::as_str).ok_or(Token::EntryType)?;
    let judge = value.get("judge").and_then(Value::as_str).filter(|s| hexform::is_hex20(s)).ok_or(Token::Judge)?;
    let seq = match value.get("seq") {
        Some(Value::Int(n)) => *n,
        _ => return Err(Token::Seq),
    };
    let prev_null = match value.get("prev") {
        Some(Value::Null) => true,
        Some(Value::Str(s)) if hexform::is_hex32(s) => false,
        _ => return Err(Token::Prev),
    };
    if prev_null != (seq == 0) {
        return Err(Token::PrevSeq);
    }
    let body_v = value.get("body").filter(|v| v.as_obj().is_some()).ok_or(Token::Body)?;
    let sig = value.get("sig").and_then(Value::as_str).filter(|s| hexform::is_hex65(s)).ok_or(Token::SigForm)?;
    if (entry_type == body::GENESIS) != (seq == 0) {
        return Err(Token::GenesisPlace);
    }
    if !body::check(entry_type, body_v) {
        return Err(Token::BodyField);
    }
    sign::verify(obj, judge, sig)?;
    Ok(Entry { entry_id: cryptox::sha256(b), value })
}

#[cfg(feature = "ablate-k1-accept-thirteen")]
pub fn accept(b: &[u8]) -> Result<Entry, Token> {
    let value = json::accept(b)?;
    value.as_obj().ok_or(Token::Envelope)?;
    Ok(Entry { entry_id: cryptox::sha256(b), value })
}

#[cfg(test)]
mod tests {
    use super::*;

    const H20: &str = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf";

    fn entry_bytes(extra: &str, seq: u64, prev: &str, entry_type: &str, body: &str, sig_len: usize) -> String {
        let sig = format!("0x{}", "0".repeat(sig_len));
        let mut members = vec![
            ("body".to_string(), body.to_string()),
            ("entryType".to_string(), format!("\"{entry_type}\"")),
            ("judge".to_string(), format!("\"{H20}\"")),
            ("prev".to_string(), prev.to_string()),
            ("seq".to_string(), seq.to_string()),
            ("sig".to_string(), format!("\"{sig}\"")),
            ("spec".to_string(), "\"galeed/1\"".to_string()),
        ];
        if !extra.is_empty() {
            members.push(("extra".to_string(), extra.to_string()));
            members.sort();
        }
        let s: Vec<String> = members.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
        format!("{{{}}}", s.join(","))
    }

    fn tok(b: impl AsRef<[u8]>) -> Token {
        accept(b.as_ref()).err().unwrap()
    }

    #[test]
    fn steps_two_to_twelve() {
        assert_eq!(tok(b"[]"), Token::Envelope);
        assert_eq!(tok(b"{}"), Token::EnvelopeMissing);
        assert_eq!(tok(&entry_bytes("1", 0, "null", "genesis", "{\"statement_md\":\"\"}", 130)), Token::EnvelopeClosed);
        assert_eq!(tok(entry_bytes("", 0, "null", "genesis", "{\"statement_md\":\"\"}", 130).replace("galeed/1", "galeed/2").as_bytes()), Token::Spec);
        assert_eq!(tok(&entry_bytes("", 0, "null", "a b", "{}", 130)), Token::EntryType);
        assert_eq!(tok(entry_bytes("", 0, "null", "genesis", "{}", 130).replace(H20, "0xABC").as_bytes()), Token::Judge);
        assert_eq!(tok(entry_bytes("", 0, "null", "genesis", "{}", 130).replace("\"seq\":0", "\"seq\":\"0\"").as_bytes()), Token::Seq);
        assert_eq!(tok(&entry_bytes("", 0, "\"0x1\"", "genesis", "{}", 130)), Token::Prev);
        assert_eq!(tok(&entry_bytes("", 1, "null", "amanah", "{}", 130)), Token::PrevSeq);
        assert_eq!(tok(&entry_bytes("", 0, "null", "genesis", "[]", 130)), Token::Body);
        assert_eq!(tok(&entry_bytes("", 0, "null", "genesis", "{}", 128)), Token::SigForm);
        assert_eq!(tok(&entry_bytes("", 0, "null", "amanah", "{}", 130)), Token::GenesisPlace);
        assert_eq!(tok(&entry_bytes("", 0, "null", "genesis", "{}", 130)), Token::BodyField);
        assert_eq!(tok(&entry_bytes("", 0, "null", "genesis", "{\"statement_md\":\"\"}", 130)), Token::SigV);
    }
}
