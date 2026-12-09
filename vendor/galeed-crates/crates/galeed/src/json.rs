pub const FILE_EXT: &str = ".json";

use crate::token::Token;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(u64),
    Str(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

pub const INT_MAX: u64 = (1u64 << 53) - 1;
pub const DEPTH_MAX: usize = 128;

impl Value {
    pub fn as_obj(&self) -> Option<&[(String, Value)]> {
        match self {
            Value::Obj(m) => Some(m),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn get(&self, k: &str) -> Option<&Value> {
        self.as_obj()?.iter().find(|(key, _)| key == k).map(|(_, v)| v)
    }
    pub fn member(&self, k: &str) -> Option<&Value> {
        self.get(k)
    }
    pub fn as_int(&self) -> Option<u64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }
    pub fn is_obj(&self) -> bool {
        matches!(self, Value::Obj(_))
    }
    pub fn as_arr(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }
}

pub fn accept(b: &[u8]) -> Result<Value, Token> {
    let v = read(b)?;
    if canonical(&v).as_deref() != Ok(b) {
        return Err(Token::NotCanonical);
    }
    Ok(v)
}

pub fn read(b: &[u8]) -> Result<Value, Token> {
    if std::str::from_utf8(b).is_err() {
        return Err(Token::Utf8);
    }
    let v = Parser { b, i: 0, pairs: false }.text()?;
    if has_dup_key(&v) {
        return Err(Token::DupKey);
    }
    if !keys_ok(&v) {
        return Err(Token::KeyCharset);
    }
    if !values_ok(&v, false) {
        return Err(Token::ValueCharset);
    }
    Ok(v)
}

pub fn parse(b: &[u8]) -> Result<Value, Token> {
    if std::str::from_utf8(b).is_err() {
        return Err(Token::Utf8);
    }
    Parser { b, i: 0, pairs: false }.text()
}

pub fn parse_tests_1_3(b: &[u8]) -> Result<Value, Token> {
    let v = parse(b)?;
    if has_dup_key(&v) {
        return Err(Token::DupKey);
    }
    Ok(v)
}

pub fn canon_bytes(v: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    write(v, &mut out);
    out
}

pub fn read_open(b: &[u8]) -> Option<Value> {
    if std::str::from_utf8(b).is_err() {
        return None;
    }
    let v = Parser { b, i: 0, pairs: true }.text().ok()?;
    if has_dup_key(&v) {
        return None;
    }
    Some(v)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    pairs: bool,
}

fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn ws(&mut self) {
        while self.peek().is_some_and(is_ws) {
            self.i += 1;
        }
    }

    fn text(&mut self) -> Result<Value, Token> {
        self.ws();
        let v = self.value(0)?;
        self.ws();
        if self.i != self.b.len() {
            return Err(Token::Json);
        }
        Ok(v)
    }

    fn value(&mut self, depth: usize) -> Result<Value, Token> {
        match self.peek() {
            None => Err(Token::Json),
            Some(b'{') => {
                if depth + 1 > DEPTH_MAX {
                    return Err(Token::Depth);
                }
                self.i += 1;
                self.object(depth + 1)
            }
            Some(b'[') => {
                if depth + 1 > DEPTH_MAX {
                    return Err(Token::Depth);
                }
                self.i += 1;
                self.array(depth + 1)
            }
            Some(b'"') => {
                self.i += 1;
                self.string().map(Value::Str)
            }
            Some(b't') => self.literal(b"true", Value::Bool(true)),
            Some(b'f') => self.literal(b"false", Value::Bool(false)),
            Some(b'n') => self.literal(b"null", Value::Null),
            Some(c) if c == b'-' || c == b'+' || c == b'.' || c.is_ascii_digit() => self.number(),
            Some(_) => Err(Token::Json),
        }
    }

    fn literal(&mut self, lit: &[u8], v: Value) -> Result<Value, Token> {
        if self.b[self.i..].starts_with(lit) {
            self.i += lit.len();
            Ok(v)
        } else {
            Err(Token::Json)
        }
    }

    fn number(&mut self) -> Result<Value, Token> {
        let start = self.i;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, b'+' | b'-' | b'.' | b'e' | b'E'))
        {
            self.i += 1;
        }
        let run = &self.b[start..self.i];
        let ok_form = !run.is_empty()
            && run.iter().all(u8::is_ascii_digit)
            && (run == b"0" || run[0] != b'0');
        if !ok_form {
            return Err(Token::Number);
        }
        let mut n: u64 = 0;
        for &d in run {
            n = n
                .checked_mul(10)
                .and_then(|n| n.checked_add(u64::from(d - b'0')))
                .filter(|n| *n <= INT_MAX)
                .ok_or(Token::Number)?;
        }
        Ok(Value::Int(n))
    }

    fn string(&mut self) -> Result<String, Token> {
        let mut s = String::new();
        loop {
            let c = self.peek().ok_or(Token::Json)?;
            match c {
                b'"' => {
                    self.i += 1;
                    return Ok(s);
                }
                b'\\' => {
                    self.i += 1;
                    let e = self.peek().ok_or(Token::Json)?;
                    self.i += 1;
                    match e {
                        b'"' => s.push('"'),
                        b'\\' => s.push('\\'),
                        b'/' => s.push('/'),
                        b'b' => s.push('\u{8}'),
                        b'f' => s.push('\u{c}'),
                        b'n' => s.push('\n'),
                        b'r' => s.push('\r'),
                        b't' => s.push('\t'),
                        b'u' => {
                            let cp = self.hex4()?;
                            let scalar = match cp {
                                0xD800..=0xDBFF if self.pairs => {
                                    if self.b.get(self.i..self.i + 2) != Some(b"\\u") {
                                        return Err(Token::Json);
                                    }
                                    self.i += 2;
                                    let lo = self.hex4()?;
                                    if !(0xDC00..=0xDFFF).contains(&lo) {
                                        return Err(Token::Json);
                                    }
                                    0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00)
                                }
                                0xD800..=0xDFFF => return Err(Token::Json),
                                _ => cp,
                            };
                            s.push(char::from_u32(scalar).ok_or(Token::Json)?);
                        }
                        _ => return Err(Token::Json),
                    }
                }
                0x00..=0x1F => return Err(Token::Json),
                0x20..=0x7F => {
                    s.push(char::from(c));
                    self.i += 1;
                }
                _ => {
                    let len = match c {
                        0xC0..=0xDF => 2,
                        0xE0..=0xEF => 3,
                        _ => 4,
                    };
                    let piece = self.b.get(self.i..self.i + len).ok_or(Token::Json)?;
                    let ch = std::str::from_utf8(piece).map_err(|_| Token::Json)?;
                    s.push_str(ch);
                    self.i += len;
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, Token> {
        let mut cp: u32 = 0;
        for _ in 0..4 {
            let h = self.peek().ok_or(Token::Json)?;
            let d = match h {
                b'0'..=b'9' => h - b'0',
                b'a'..=b'f' => h - b'a' + 10,
                b'A'..=b'F' => h - b'A' + 10,
                _ => return Err(Token::Json),
            };
            cp = (cp << 4) | u32::from(d);
            self.i += 1;
        }
        Ok(cp)
    }

    fn object(&mut self, depth: usize) -> Result<Value, Token> {
        let mut members: Vec<(String, Value)> = Vec::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Value::Obj(members));
        }
        loop {
            if self.peek() != Some(b'"') {
                return Err(Token::Json);
            }
            self.i += 1;
            let k = self.string()?;
            self.ws();
            if self.peek() != Some(b':') {
                return Err(Token::Json);
            }
            self.i += 1;
            self.ws();
            let v = self.value(depth)?;
            members.push((k, v));
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                    self.ws();
                }
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Value::Obj(members));
                }
                _ => return Err(Token::Json),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, Token> {
        let mut items: Vec<Value> = Vec::new();
        self.ws();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(Value::Arr(items));
        }
        loop {
            items.push(self.value(depth)?);
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                    self.ws();
                }
                Some(b']') => {
                    self.i += 1;
                    return Ok(Value::Arr(items));
                }
                _ => return Err(Token::Json),
            }
        }
    }
}

fn has_dup_key(v: &Value) -> bool {
    match v {
        Value::Obj(m) => {
            let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
            m.iter().any(|(k, _)| !seen.insert(k.as_str())) || m.iter().any(|(_, v)| has_dup_key(v))
        }
        Value::Arr(a) => a.iter().any(has_dup_key),
        _ => false,
    }
}

pub fn is_skeleton(s: &str) -> bool {
    s.chars().all(|c| ('\u{20}'..='\u{7e}').contains(&c))
}

fn keys_ok(v: &Value) -> bool {
    match v {
        Value::Obj(m) => m
            .iter()
            .all(|(k, v)| !k.is_empty() && is_skeleton(k) && keys_ok(v)),
        Value::Arr(a) => a.iter().all(keys_ok),
        _ => true,
    }
}

fn values_ok(v: &Value, prose: bool) -> bool {
    match v {
        Value::Str(s) => prose || is_skeleton(s),
        Value::Arr(a) => a.iter().all(|x| values_ok(x, prose)),
        Value::Obj(m) => m
            .iter()
            .all(|(k, x)| values_ok(x, prose || k.ends_with("_md"))),
        _ => true,
    }
}

pub fn canonical(v: &Value) -> Result<Vec<u8>, Token> {
    if !in_universe(v) {
        return Err(Token::Number);
    }
    let mut out = Vec::new();
    write(v, &mut out);
    Ok(out)
}

pub fn canonical_text(v: &Value) -> String {
    match canonical(v) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(t) => t.name().to_string(),
    }
}

pub fn int_text(t: &str) -> Option<u64> {
    match read(t.as_bytes()) {
        Ok(Value::Int(n)) => Some(n),
        _ => None,
    }
}

fn in_universe(v: &Value) -> bool {
    match v {
        Value::Int(n) => *n <= INT_MAX,
        Value::Arr(a) => a.iter().all(in_universe),
        Value::Obj(m) => m.iter().all(|(_, x)| in_universe(x)),
        _ => true,
    }
}

fn write(v: &Value, out: &mut Vec<u8>) {
    match v {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Int(n) => out.extend_from_slice(n.to_string().as_bytes()),
        Value::Str(s) => write_str(s, out),
        Value::Arr(a) => {
            out.push(b'[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write(x, out);
            }
            out.push(b']');
        }
        Value::Obj(m) => {
            out.push(b'{');
            for (i, idx) in member_order(m).into_iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_str(&m[idx].0, out);
                out.push(b':');
                write(&m[idx].1, out);
            }
            out.push(b'}');
        }
    }
}

#[cfg(not(feature = "ablate-k1-json-canon"))]
fn member_order(m: &[(String, Value)]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..m.len()).collect();
    idx.sort_by(|a, b| m[*a].0.as_bytes().cmp(m[*b].0.as_bytes()));
    idx
}

#[cfg(feature = "ablate-k1-json-canon")]
fn member_order(m: &[(String, Value)]) -> Vec<usize> {
    (0..m.len()).collect()
}

fn write_str(s: &str, out: &mut Vec<u8>) {
    out.push(b'"');
    for c in s.chars() {
        match c {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\u{8}' => out.extend_from_slice(b"\\b"),
            '\t' => out.extend_from_slice(b"\\t"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\u{c}' => out.extend_from_slice(b"\\f"),
            '\r' => out.extend_from_slice(b"\\r"),
            c if (c as u32) < 0x20 => {
                let n = c as u32;
                out.extend_from_slice(b"\\u00");
                out.push(b"0123456789abcdef"[(n >> 4) as usize]);
                out.push(b"0123456789abcdef"[(n & 0xf) as usize]);
            }
            c => {
                let mut buf = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
    out.push(b'"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tok(b: &[u8]) -> Result<Vec<u8>, Token> {
        accept(b).map(|v| canonical(&v).unwrap())
    }

    #[test]
    fn six_tests_in_order() {
        assert_eq!(tok(b"\xff"), Err(Token::Utf8));
        assert_eq!(tok(b"\xef\xbb\xbf{}"), Err(Token::Json));
        assert_eq!(tok(b"{\"a\":1}"), Ok(b"{\"a\":1}".to_vec()));
        assert_eq!(tok(b"{\"a\":01}"), Err(Token::Number));
        assert_eq!(tok(b"[-0]"), Err(Token::Number));
        assert_eq!(tok(b"[1.0]"), Err(Token::Number));
        assert_eq!(tok(b"[9007199254740992]"), Err(Token::Number));
        assert_eq!(tok(b"[9007199254740991]"), Ok(b"[9007199254740991]".to_vec()));
        assert_eq!(tok(b"0x10"), Err(Token::Json));
        assert_eq!(tok(b"-Infinity"), Err(Token::Number));
        assert_eq!(tok(b"NaN"), Err(Token::Json));
        assert_eq!(tok(b"{\"a\":1,\"a\":2}"), Err(Token::DupKey));
        assert_eq!(tok(b"{\"\":1}"), Err(Token::KeyCharset));
        assert_eq!(tok("{\"é\":1}".as_bytes()), Err(Token::KeyCharset));
        assert_eq!(tok("{\"a\":\"é\"}".as_bytes()), Err(Token::ValueCharset));
        assert_eq!(tok("{\"x_md\":\"é\"}".as_bytes()), Ok("{\"x_md\":\"é\"}".as_bytes().to_vec()));
        assert_eq!(tok(b"{\"b\":1,\"a\":2}"), Err(Token::NotCanonical));
        assert_eq!(tok(b"{\"a\":1}\n"), Err(Token::NotCanonical));
        assert_eq!(tok(b"[\"\\ud83d\\ude00\"]"), Err(Token::Json));
        assert_eq!(tok(b"[\"\x01\"]"), Err(Token::Json));
        assert_eq!(tok(b"{\"a_md\":\"\\u0001\"}"), Ok(b"{\"a_md\":\"\\u0001\"}".to_vec()));
        assert_eq!(tok(b"{\"a\":1,\"a\":\xc3\xa9}"), Err(Token::Json));
    }

    #[test]
    fn number_faults_named_at_the_position() {
        for spelled in [
            "[+1]", "[.5]", "[01]", "[-0]", "[-1]", "[1.0]", "[1e5]", "[1E5]", "[1e+5]", "0-", "[1-2]", "[1,-2]", "[-]", "[+]",
            "[9007199254740992]", "[18446744073709551616]", "[99999999999999999999999999]", "-Infinity", "{\"a\":-1}",
        ] {
            assert_eq!(tok(spelled.as_bytes()), Err(Token::Number), "{spelled}");
        }
        for spelled in ["0x10", "[1 -2]", "[1x]", "{1:2}", "[Infinity]", "[1,]", "[,1]"] {
            assert_eq!(tok(spelled.as_bytes()), Err(Token::Json), "{spelled}");
        }
        for (spelled, canon) in [("0", "0"), ("[]", "[]"), ("[0]", "[0]"), ("[0,1]", "[0,1]"), ("9007199254740991", "9007199254740991")] {
            assert_eq!(tok(spelled.as_bytes()), Ok(canon.as_bytes().to_vec()), "{spelled}");
        }
        assert_eq!(tok(b"[01,x]"), Err(Token::Number));
        assert_eq!(tok(b"[x,01]"), Err(Token::Json));
        assert_eq!(tok(b"{\"a\":1,\"a\":-1}"), Err(Token::Number));
    }

    #[test]
    fn open_reader_two_laws() {
        assert_eq!(read(b"[\"\\ud83d\\ude00\"]"), Err(Token::Json));
        assert_eq!(read_open(b"[\"\\ud83d\\ude00\"]"), Some(Value::Arr(vec![Value::Str("\u{1F600}".into())])));
        assert_eq!(read_open(b"[\"\\ud83d\"]"), None);
        assert_eq!(read_open(b"[\"\\ude00\"]"), None);
        assert_eq!(read_open(b"[\"\\ud83dx\"]"), None);
        assert!(read_open("{\"\u{e9}\":\"\\u0001\"}".as_bytes()).is_some(), "字符集不及 audit 输入");
        assert_eq!(read_open(b"{\"a\":1,\"\\u0061\":2}"), None, "解码后重名");
        assert_eq!(read_open(b"[1.5]"), None);
        assert_eq!(read_open(b"\xef\xbb\xbf{}"), None);
        assert_eq!(read_open(b"[\"\x01\"]"), None, "原生控制字节是文法错");
        assert!(read_open(b"{ \"b\" : 1 , \"a\" : 2 }").is_some(), "第 6 道不问");
    }

    #[test]
    fn depth_wall() {
        let ok = format!("{}{}", "[".repeat(128), "]".repeat(128));
        assert!(accept(ok.as_bytes()).is_ok());
        let bad = format!("{}{}", "[".repeat(129), "]".repeat(129));
        assert_eq!(accept(bad.as_bytes()), Err(Token::Depth));
        let bad2 = format!("{}\x01", "[".repeat(129));
        assert_eq!(accept(bad2.as_bytes()), Err(Token::Depth));
    }

    #[test]
    fn canon_reorders_and_escapes() {
        let v = read(b" { \"b_md\" : \"\\u0041\\/\\u001f\" , \"a\" : [ true , null ] } ").unwrap();
        assert_eq!(canonical(&v).unwrap(), b"{\"a\":[true,null],\"b_md\":\"A/\\u001f\"}");
    }

    #[test]
    fn the_write_exit_writes_only_what_the_reader_reads_back() {
        let at = |n: u64| Value::Obj(vec![("a".to_string(), Value::Arr(vec![Value::Int(n)]))]);
        assert_eq!(canonical(&at(INT_MAX)).unwrap(), b"{\"a\":[9007199254740991]}");
        assert_eq!(canonical(&at(INT_MAX + 1)), Err(Token::Number), "上界加一:拒写,与读那一侧同名");
        assert_eq!(canonical(&at(u64::MAX)), Err(Token::Number));
        assert_eq!(read(&canonical(&at(INT_MAX)).unwrap()), Ok(at(INT_MAX)), "写得出即读得回");
        assert_eq!(canonical_text(&at(INT_MAX + 1)), "E_NUMBER");
        assert_eq!(int_text("9007199254740991"), Some(INT_MAX));
        assert_eq!(int_text("9007199254740992"), None, "过界");
        assert_eq!(int_text("18446744073709551616"), None, "过 u64");
        assert_eq!(int_text("0"), Some(0));
        assert_eq!(int_text("054"), None, "前导零不是 §3.2 的 int");
        assert_eq!(int_text("-1"), None);
        assert_eq!(int_text("x"), None);
        assert_eq!(int_text(""), None);
    }
}
