pub const SHORT_PLACES: usize = 6;

pub const DECIMALS_MAX: u8 = 77;

pub const UINT256_MAX: &str = "115792089237316195423570985008687907853269984665640564039457584007913129639935";

pub const AMOUNT_EMPTY: &str = "amount-empty";
pub const AMOUNT_FORM: &str = "amount-form";
pub const AMOUNT_TOO_PRECISE: &str = "amount-too-precise";
pub const AMOUNT_TOO_LARGE: &str = "amount-too-large";
pub const AMOUNT_REFUSALS: [&str; 4] = [AMOUNT_EMPTY, AMOUNT_FORM, AMOUNT_TOO_PRECISE, AMOUNT_TOO_LARGE];

pub fn units_text(raw: &str, decimals: u8, grouped: bool) -> String {
    let d = decimals as usize;
    let raw = raw.trim_start_matches('0');
    let raw = if raw.is_empty() { "0" } else { raw };
    let (int, frac) = if raw.len() > d { (raw[..raw.len() - d].to_string(), raw[raw.len() - d..].to_string()) } else { ("0".to_string(), format!("{}{}", "0".repeat(d - raw.len()), raw)) };
    let frac = frac.trim_end_matches('0');
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if grouped && i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if frac.is_empty() { out } else { format!("{out}.{frac}") }
}


pub fn units_of(text: &str, decimals: u8) -> Result<String, &'static str> {
    let t: String = text
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            '．' | '。' => '.',
            '，' => ',',
            _ => c,
        })
        .collect();
    let t = t.trim();
    if t.is_empty() {
        return Err(AMOUNT_EMPTY);
    }
    let (int, frac) = match t.split_once('.') {
        Some((i, f)) => (i, f),
        None => (t, ""),
    };
    if frac.contains('.') {
        return Err(AMOUNT_FORM);
    }
    if int.contains(',') {
        let mut groups = int.split(',');
        let first_ok = groups.next().is_some_and(|g| (1..=3).contains(&g.len()));
        if !first_ok || !groups.all(|g| g.len() == 3) {
            return Err(AMOUNT_FORM);
        }
    }
    let int: String = int.chars().filter(|c| *c != ',').collect();
    if int.is_empty() && frac.is_empty() {
        return Err(AMOUNT_FORM);
    }
    if !int.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return Err(AMOUNT_FORM);
    }
    if frac.len() > decimals as usize {
        return Err(AMOUNT_TOO_PRECISE);
    }
    let digits = format!("{int}{frac}{}", "0".repeat(decimals as usize - frac.len()));
    let digits = digits.trim_start_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    if digits.len() > UINT256_MAX.len() || (digits.len() == UINT256_MAX.len() && digits > UINT256_MAX) {
        return Err(AMOUNT_TOO_LARGE);
    }
    Ok(digits.to_string())
}


pub fn units_short(full: &str) -> String {
    let Some((int, frac)) = full.split_once('.') else { return full.to_string() };
    if frac.len() <= SHORT_PLACES {
        return full.to_string();
    }
    let kept = frac[..SHORT_PLACES].trim_end_matches('0');
    let int_zero = int.chars().all(|c| c == '0' || c == ',');
    if int_zero && kept.is_empty() {
        return format!("< 0.{}1", "0".repeat(SHORT_PLACES - 1));
    }
    if kept.is_empty() { format!("{int}…") } else { format!("{int}.{kept}…") }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words<'a> {
    pub smallest: &'a str,
    pub unlisted: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Full,
    Plain,
}

fn is_raw(raw: &str) -> bool {
    !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit())
}

fn known(decimals: Option<u8>) -> Option<u8> {
    decimals.filter(|d| *d <= DECIMALS_MAX)
}

pub fn figure(raw: &str, decimals: Option<u8>, form: Form, w: &Words) -> String {
    let raw = raw.trim();
    if !is_raw(raw) {
        return raw.to_string();
    }
    match known(decimals) {
        Some(d) => units_text(raw, d, form == Form::Full),
        None => format!("{raw} {}", w.smallest),
    }
}

pub fn amount(raw: &str, decimals: Option<u8>, name: &str, form: Form, w: &Words) -> String {
    with_name(figure(raw, decimals, form, w), raw, decimals, name)
}

fn with_name(figure: String, raw: &str, decimals: Option<u8>, name: &str) -> String {
    if name.is_empty() {
        figure
    } else if known(decimals).is_none() && is_raw(raw.trim()) {
        format!("{figure} \u{b7} {name}")
    } else {
        format!("{figure} {name}")
    }
}

pub fn unlisted(address: &str, w: &Words) -> String {
    format!("{} {}", w.unlisted, short(address.trim()))
}

pub fn short(address: &str) -> String {
    let chars: Vec<char> = address.chars().collect();
    if chars.len() <= 12 {
        return address.to_string();
    }
    format!("{}…{}", chars[..6].iter().collect::<String>(), chars[chars.len() - 4..].iter().collect::<String>())
}

pub fn pair(raw: &str, decimals: Option<u8>, name: Option<&str>, w: &Words) -> (String, String) {
    let whole = figure(raw, decimals, Form::Full, w);
    let cut = if known(decimals).is_some() && is_raw(raw.trim()) { units_short(&whole) } else { whole.clone() };
    match name {
        Some(n) => (with_name(cut, raw, decimals, n), with_name(whole, raw, decimals, n)),
        None => (cut, whole),
    }
}

pub const TOKEN_DECIMALS_UNREAD: &str = "token-decimals-unread";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Shipped,
    Chain,
    Typed,
    Pending,
    Absent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Decimals(u8),
    NoFunction,
    NoContract,
    Unreached,
}

pub fn action_decimals(row: (Source, Option<u8>), ask: &mut dyn FnMut() -> Asked) -> Result<u8, &'static str> {
    if let (Source::Shipped | Source::Chain, Some(d)) = (row.0, known(row.1)) {
        return Ok(d);
    }
    match ask() {
        Asked::Decimals(d) if d <= DECIMALS_MAX => Ok(d),
        Asked::NoFunction => match (row.0, known(row.1)) {
            (Source::Typed, Some(d)) => Ok(d),
            _ => Err(TOKEN_DECIMALS_UNREAD),
        },
        _ => Err(TOKEN_DECIMALS_UNREAD),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comma_reads_only_as_a_thousands_separator() {
        assert_eq!(units_of("1,234.5", 6), Ok("1234500000".to_string()));
        assert_eq!(units_of("12,345,678", 0), Ok("12345678".to_string()));
        assert_eq!(units_of("１，０００", 0), Ok("1000".to_string()), "全角同读");
        for bad in ["0,5", "1,5", "1,23", "1234,567", ",123", "1,,234", "1,2345"] {
            assert_eq!(units_of(bad, 6), Err(AMOUNT_FORM), "{bad}");
        }
    }

    #[test]
    fn the_example_table_reads_and_writes_back_row_by_row() {
        let rows: [(u8, &str, Result<&str, &str>, &str); 9] = [
            (18, "0.5", Ok("500000000000000000"), "0.5"),
            (18, "1", Ok("1000000000000000000"), "1"),
            (6, "25", Ok("25000000"), "25"),
            (6, "1,234.56", Ok("1234560000"), "1,234.56"),
            (8, "0.00000001", Ok("1"), "0.00000001"),
            (6, "0.0000001", Err(AMOUNT_TOO_PRECISE), ""),
            (18, ".5", Ok("500000000000000000"), "0.5"),
            (18, "1.2.3", Err(AMOUNT_FORM), ""),
            (6, "０．５", Ok("500000"), "0.5"),
        ];
        for (d, typed, stored, shown) in rows {
            assert_eq!(units_of(typed, d), stored.map(str::to_string), "{typed} @ {d}");
            if let Ok(raw) = stored {
                assert_eq!(units_text(raw, d, true), shown, "{raw} @ {d}");
            }
        }
        assert_eq!(units_text("1234560000", 6, false), "1234.56", "机器答话与格内预填不分组");
        assert_eq!(units_of("", 6), Err(AMOUNT_EMPTY));
        assert_eq!(units_of("1e5", 6), Err(AMOUNT_FORM));
        assert_eq!(units_of(" 7 ", 0), Ok("7".to_string()));
    }

    #[test]
    fn the_short_table_cuts_toward_zero() {
        for (full, short) in [("0.5", "0.5"), ("1,234.56", "1,234.56"), ("0.123456789012345678", "0.123456…"), ("0.0000009", "< 0.000001"), ("12.0000004", "12…"), ("0.999999999", "0.999999…")] {
            assert_eq!(units_short(full), short, "{full}");
        }
    }

    #[test]
    fn the_whole_uint256_range_and_one_past_it() {
        assert_eq!(units_of(UINT256_MAX, 0), Ok(UINT256_MAX.to_string()), "上限照收");
        assert_eq!(units_of("115792089237316195423570985008687907853269984665640564039457584007913129639936", 0), Err(AMOUNT_TOO_LARGE), "上限加一即拒");
        assert_eq!(units_of("115792089237316195423570985008687907853269984665640564039457.584007913129639935", 18), Ok(UINT256_MAX.to_string()));
        assert_eq!(units_text(UINT256_MAX, 18, false), "115792089237316195423570985008687907853269984665640564039457.584007913129639935");
        assert_eq!(units_text(UINT256_MAX, 77, false), "1.15792089237316195423570985008687907853269984665640564039457584007913129639935");
        assert_eq!(units_of(&units_text(UINT256_MAX, 77, false), 77), Ok(UINT256_MAX.to_string()), "来回不走样");
        assert_eq!(units_text("0", 18, true), "0");
    }

    const W: Words<'static> = Words { smallest: "smallest unit", unlisted: "Not listed" };

    #[test]
    fn signs_a_lone_point_and_blanks_are_no_amount() {
        assert_eq!(units_of("-1", 6), Err(AMOUNT_FORM));
        assert_eq!(units_of(".", 6), Err(AMOUNT_FORM));
        assert_eq!(units_of("   ", 6), Err(AMOUNT_EMPTY));
        assert_eq!(units_of("1.", 6), Ok("1000000".to_string()));
        assert_eq!(units_short("1,234.1234567"), "1,234.123456…", "整数部分组的照短截小数");
    }

    #[test]
    fn an_amount_is_written_one_way_with_what_the_caller_gives() {
        assert_eq!(amount("1234500000", Some(6), "USDC", Form::Full, &W), "1,234.5 USDC");
        assert_eq!(amount("1234500000", Some(6), "USDC", Form::Plain, &W), "1234.5 USDC");
        assert_eq!(amount("300", None, "USDC", Form::Full, &W), "300 smallest unit \u{b7} USDC");
        assert_eq!(amount("300", Some(78), "USDC", Form::Full, &W), "300 smallest unit \u{b7} USDC", "77 以外不是小数位");
        assert_eq!(amount("0x2a", Some(6), "USDC", Form::Full, &W), "0x2a USDC", "不是整数即照原样");
        assert_eq!(figure("123456789", None, Form::Full, &W), "123456789 smallest unit", "位数未定不截短、不分组");
        assert_eq!(unlisted("0x4ed4e862860bed51a9570b96d89af5e1b0efef0b", &W), "Not listed 0x4ed4…ef0b");
        assert_eq!((short("0x1234"), short("0x1234567890"), short("0x123456789012")), ("0x1234".to_string(), "0x1234567890".to_string(), "0x1234…9012".to_string()));
        assert_eq!(short("代币甲乙丙丁戊己庚辛壬癸子"), "代币甲乙丙丁…辛壬癸子", "按字计");
    }

    #[test]
    fn a_short_writing_comes_only_with_its_whole_one() {
        let (cut, whole) = pair("123456789012345678", Some(18), Some("WETH"), &W);
        assert_eq!((cut.as_str(), whole.as_str()), ("0.123456… WETH", "0.123456789012345678 WETH"));
        assert_eq!(pair("1500000", Some(6), Some("USDC"), &W), ("1.5 USDC".to_string(), "1.5 USDC".to_string()), "没截即同");
        assert_eq!(pair("999", None, None, &W), ("999 smallest unit".to_string(), "999 smallest unit".to_string()), "位数未定从不截");
        assert_eq!(pair("9", Some(18), None, &W).0, "< 0.000001", "极小值");
    }

    #[test]
    fn the_plain_writing_reads_back_to_the_same_integer() {
        for d in [0u8, 1, 6, 18, 77] {
            for raw in ["0", "1", "10", "999999999999", "1000000000000000000", UINT256_MAX] {
                assert_eq!(units_of(&figure(raw, Some(d), Form::Plain, &W), d), Ok(raw.to_string()), "{raw} @ {d}");
            }
        }
    }

    #[test]
    fn an_action_takes_the_decimals_in_one_order() {
        let mut asked = 0;
        let ask = |a: Asked| move || a;
        assert_eq!(action_decimals((Source::Shipped, Some(6)), &mut || { asked += 1; Asked::Unreached }), Ok(6));
        assert_eq!(action_decimals((Source::Chain, Some(18)), &mut || { asked += 1; Asked::Unreached }), Ok(18));
        assert_eq!(asked, 0, "出厂与链读的不再问链");
        assert_eq!(action_decimals((Source::Typed, Some(6)), &mut ask(Asked::Decimals(8))), Ok(8), "手填与链上不一,照链上");
        assert_eq!(action_decimals((Source::Typed, Some(6)), &mut ask(Asked::NoFunction)), Ok(6), "没有小数位函数才照手填");
        assert_eq!(action_decimals((Source::Typed, Some(6)), &mut ask(Asked::Unreached)), Err(TOKEN_DECIMALS_UNREAD), "链不通不信手填");
        assert_eq!(action_decimals((Source::Typed, Some(6)), &mut ask(Asked::NoContract)), Err(TOKEN_DECIMALS_UNREAD));
        assert_eq!(action_decimals((Source::Pending, None), &mut ask(Asked::Decimals(6))), Ok(6));
        assert_eq!(action_decimals((Source::Absent, None), &mut ask(Asked::NoFunction)), Err(TOKEN_DECIMALS_UNREAD));
        assert_eq!(action_decimals((Source::Absent, None), &mut ask(Asked::Decimals(78))), Err(TOKEN_DECIMALS_UNREAD), "77 以外不是小数位");
    }
}
