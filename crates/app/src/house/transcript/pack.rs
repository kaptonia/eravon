fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (i, slot) in t.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    t
}

pub fn crc32(bytes: &[u8]) -> u32 {
    let t = crc_table();
    let mut c = 0xFFFF_FFFFu32;
    for b in bytes {
        c = t[((c ^ u32::from(*b)) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn dos(now: u64) -> (u16, u16) {
    let (y, mo, d, h, mi, s) = eravon_orders::when::civil(now);
    let y = (y.clamp(1980, 2107) - 1980) as u16;
    let date = (y << 9) | ((mo as u16) << 5) | d as u16;
    let time = ((h as u16) << 11) | ((mi as u16) << 5) | (s as u16 / 2);
    (time, date)
}

pub const E_TOO_BIG: &str = "原件包超过 zip 不带扩展所能记的 4 GiB";

pub fn stored(entries: &[(String, Vec<u8>)], now: u64) -> Result<Vec<u8>, String> {
    let (time, date) = dos(now);
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let n = u16::try_from(entries.len()).map_err(|_| E_TOO_BIG.to_string())?;
    for (name, data) in entries {
        if !name.is_ascii() {
            return Err(format!("{name} 不是全 ASCII 的名"));
        }
        let at = u32::try_from(out.len()).map_err(|_| E_TOO_BIG.to_string())?;
        let size = u32::try_from(data.len()).map_err(|_| E_TOO_BIG.to_string())?;
        let nlen = u16::try_from(name.len()).map_err(|_| E_TOO_BIG.to_string())?;
        let crc = crc32(data);
        let common = |v: &mut Vec<u8>| {
            v.extend_from_slice(&20u16.to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes());
            v.extend_from_slice(&time.to_le_bytes());
            v.extend_from_slice(&date.to_le_bytes());
            v.extend_from_slice(&crc.to_le_bytes());
            v.extend_from_slice(&size.to_le_bytes());
            v.extend_from_slice(&size.to_le_bytes());
            v.extend_from_slice(&nlen.to_le_bytes());
            v.extend_from_slice(&0u16.to_le_bytes());
        };
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        common(&mut out);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        common(&mut central);
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&at.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_at = u32::try_from(out.len()).map_err(|_| E_TOO_BIG.to_string())?;
    let cd_len = u32::try_from(central.len()).map_err(|_| E_TOO_BIG.to_string())?;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    Ok(out)
}

pub fn entries(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let u16_at = |i: usize| bytes.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or_else(|| "zip 截断".to_string());
    let u32_at = |i: usize| bytes.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or_else(|| "zip 截断".to_string());
    let mut out = Vec::new();
    let mut i = 0usize;
    while u32_at(i)? == 0x0403_4b50 {
        let method = u16_at(i + 8)?;
        let crc = u32_at(i + 14)?;
        let size = u32_at(i + 18)? as usize;
        let nlen = u16_at(i + 26)? as usize;
        let xlen = u16_at(i + 28)? as usize;
        let name = String::from_utf8(bytes.get(i + 30..i + 30 + nlen).ok_or("zip 截断")?.to_vec()).map_err(|e| e.to_string())?;
        let from = i + 30 + nlen + xlen;
        let data = bytes.get(from..from + size).ok_or("zip 截断")?.to_vec();
        if method != 0 || crc32(&data) != crc {
            return Err(format!("{name} 不是只存的项或校验不符"));
        }
        out.push((name, data));
        i = from + size;
    }
    Ok(out)
}

pub fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn csv(rows: &[Vec<String>]) -> Vec<u8> {
    let mut out = vec![0xEF, 0xBB, 0xBF];
    for r in rows {
        let line = r.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(",");
        out.extend_from_slice(line.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zip_check_is_the_ieee_crc() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn a_stored_pack_reads_back_byte_for_byte() {
        let e = vec![("d/a.json".to_string(), b"{\"a\":1}".to_vec()), ("d/b.md".to_string(), "说明".as_bytes().to_vec())];
        let z = stored(&e, 1_790_000_000).expect("packs");
        assert_eq!(entries(&z).expect("reads"), e, "victim: a party handing over a pack whose files differ from the originals");
        assert!(stored(&[("目录/a".to_string(), Vec::new())], 1).is_err(), "a name outside ASCII is refused, not written");
    }

    #[test]
    fn a_csv_cell_holding_a_comma_or_quote_is_quoted() {
        let b = csv(&[vec!["a,b".into(), "c\"d".into(), "e".into()]]);
        assert_eq!(&b[..3], &[0xEF, 0xBB, 0xBF]);
        assert_eq!(&b[3..], b"\"a,b\",\"c\"\"d\",e\r\n");
    }
}
