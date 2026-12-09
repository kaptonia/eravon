fn is_hex_of(s: &str, bytes: usize) -> bool {
    let b = s.as_bytes();
    b.len() == 2 + 2 * bytes
        && b[0] == b'0'
        && b[1] == b'x'
        && b[2..].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

pub fn is_hex20(s: &str) -> bool {
    is_hex_of(s, 20)
}
pub fn is_hex32(s: &str) -> bool {
    is_hex_of(s, 32)
}
pub fn is_hex65(s: &str) -> bool {
    is_hex_of(s, 65)
}

pub fn prefixed(bare: &str) -> String {
    let mut s = String::with_capacity(2 + bare.len());
    s.push_str("0x");
    s.push_str(bare);
    s
}

pub fn encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(2 + 2 * bytes.len());
    s.push_str("0x");
    for b in bytes {
        s.push(char::from(b"0123456789abcdef"[(b >> 4) as usize]));
        s.push(char::from(b"0123456789abcdef"[(b & 0xf) as usize]));
    }
    s
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

pub fn scalar32(s: &str) -> Option<[u8; 32]> {
    let b = s.as_bytes();
    let rest = if b.len() >= 2 && b[0] == b'0' && (b[1] == b'x' || b[1] == b'X') { &b[2..] } else { b };
    if rest.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in rest.chunks(2).enumerate() {
        out[i] = (nibble(pair[0])? << 4) | nibble(pair[1])?;
    }
    Some(out)
}

pub fn decode_digits(digits: &[u8]) -> Option<Vec<u8>> {
    if digits.len() % 2 != 0 {
        return None;
    }
    digits
        .chunks(2)
        .map(|p| Some((nibble(p[0])? << 4) | nibble(p[1])?))
        .collect()
}

pub fn decode(s: &str) -> Option<Vec<u8>> {
    decode_digits(s.strip_prefix("0x")?.as_bytes())
}

pub fn decode_form(s: &str) -> Vec<u8> {
    s.as_bytes().get(2..).and_then(decode_digits).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_short_form_is_no_bytes() {
        assert_eq!(super::decode_form(""), Vec::<u8>::new());
        assert_eq!(super::decode_form("0"), Vec::<u8>::new());
        assert_eq!(super::decode_form("0x"), Vec::<u8>::new());
        assert_eq!(super::decode_form("0xab01"), vec![0xab, 0x01]);
    }
}
