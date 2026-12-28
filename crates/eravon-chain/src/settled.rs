pub use zikaron_anchor::settled::*;

pub const FORM: &str = "eravon.settled-logs/2";

fn renamed(part: &[u8], from: &str, to: &str) -> Vec<u8> {
    let (from, to) = (format!("\"form\":\"{from}\""), format!("\"form\":\"{to}\""));
    let Some(at) = part.windows(from.len()).position(|w| w == from.as_bytes()) else { return part.to_vec() };
    [&part[..at], to.as_bytes(), &part[at + from.len()..]].concat()
}

pub fn to_keep(part: &[u8]) -> Vec<u8> {
    renamed(part, zikaron_anchor::settled::FORM, FORM)
}

pub fn from_kept(part: &[u8]) -> Vec<u8> {
    renamed(part, FORM, zikaron_anchor::settled::FORM)
}
