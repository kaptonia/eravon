use eravon_galeed as k1;

use crate::fault::Refused;

type R<T> = Result<T, Refused>;

pub fn shape_ok(s: &str) -> bool {
    let body = s.strip_prefix("0x").unwrap_or(s);
    body.len() == 40 && body.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn eip55(address: &str) -> R<String> {
    let body = address.strip_prefix("0x").unwrap_or(address).to_ascii_lowercase();
    if body.len() != 40 || !body.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Refused::Address(format!("{address} 不是四十位十六进制")));
    }
    let h = k1::hash::keccak256(body.as_bytes());
    let mut out = String::with_capacity(42);
    out.push_str("0x");
    for (i, c) in body.chars().enumerate() {
        let nibble = if i % 2 == 0 { h[i / 2] >> 4 } else { h[i / 2] & 0x0f };
        if c.is_ascii_digit() || nibble < 8 {
            out.push(c);
        } else {
            out.push(c.to_ascii_uppercase());
        }
    }
    Ok(out)
}

pub fn accept(address: &str) -> R<String> {
    if !shape_ok(address) {
        return Err(Refused::Address(format!("{address} 不是四十位十六进制")));
    }
    let body = address.strip_prefix("0x").unwrap_or(address);
    let mixed = body.chars().any(|c| c.is_ascii_uppercase()) && body.chars().any(|c| c.is_ascii_lowercase());
    if mixed {
        let want = eip55(address)?;
        if want.trim_start_matches("0x") != body {
            return Err(Refused::Address(format!(
                "{address} 的 EIP-55 校验和不对;这一枚地址的正确写法是 {want}"
            )));
        }
    }
    Ok(format!("0x{}", body.to_ascii_lowercase()))
}

