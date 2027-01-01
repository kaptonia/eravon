#![allow(dead_code)]

use std::collections::BTreeMap;

use eravon_literals::json::{In, Out};

pub const MULTICALL: &str = "0xca11bde05977b3631167028862be2a173976ca11";
const AGGREGATE: &str = "82ad56cb";

#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    Ok(String),
    Err(String),
    Http(u16),
    Late,
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub chain: u64,
    pub head: u64,
    pub now: u64,
    pub logs: Vec<In>,
    pub tape: BTreeMap<String, String>,
    pub over: Vec<(String, String, String)>,
}

pub type Ask<'a> = dyn Fn(&str, &[In]) -> Result<String, String> + 'a;

pub fn text(v: &In) -> String {
    match v {
        In::Null => "null".into(),
        In::Bool(b) => b.to_string(),
        In::Int(n) => n.to_string(),
        In::Str(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
        In::Arr(a) => format!("[{}]", a.iter().map(text).collect::<Vec<_>>().join(",")),
        In::Obj(m) => {
            let mut m: Vec<(String, String)> = m.iter().map(|(k, v)| (k.clone(), text(v))).collect();
            m.sort();
            format!("{{{}}}", m.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect::<Vec<_>>().join(","))
        }
    }
}

fn low(v: Option<&In>) -> String {
    v.and_then(In::as_str).unwrap_or_default().to_ascii_lowercase()
}

fn num(h: &str) -> Option<u64> {
    u64::from_str_radix(h.strip_prefix("0x")?, 16).ok()
}

fn word(b: &str, at: usize) -> usize {
    b.get(at * 2 + 48..at * 2 + 64).and_then(|w| usize::from_str_radix(w, 16).ok()).unwrap_or(0)
}

fn inner(data: &str) -> Option<Vec<(String, String)>> {
    let b = data.strip_prefix("0x")?.strip_prefix(AGGREGATE)?;
    let arr = word(b, 0);
    let (n, base) = (word(b, arr), arr + 32);
    (0..n)
        .map(|i| {
            let t = base + word(b, base + 32 * i);
            let to = format!("0x{}", b.get(t * 2 + 24..t * 2 + 64)?);
            let bytes = t + word(b, t + 64);
            let from = (bytes + 32) * 2;
            Some((to, format!("0x{}", b.get(from..from + word(b, bytes) * 2)?)))
        })
        .collect()
}

fn outer(outs: &[(bool, String)]) -> String {
    let (mut head, mut tail, mut off) = (format!("{:064x}{:064x}", 0x20, outs.len()), String::new(), 32 * outs.len());
    for (ok, out) in outs {
        let out = out.trim_start_matches("0x");
        let pad = "0".repeat((64 - out.len() % 64) % 64);
        let one = format!("{:064x}{:064x}{:064x}{out}{pad}", u8::from(*ok), 0x40, out.len() / 2);
        head.push_str(&format!("{off:064x}"));
        off += one.len() / 2;
        tail.push_str(&one);
    }
    format!("0x{head}{tail}")
}

pub fn call_key(from: &str, to: &str, data: &str) -> String {
    format!("call {from} {to} {data}")
}

fn matches(l: &In, f: &In, head: u64) -> bool {
    let at = num(&low(l.get("blockNumber"))).unwrap_or(0);
    let bound = |k: &str, none: u64| match low(f.get(k)).as_str() {
        "" | "latest" | "safe" | "finalized" | "pending" => none,
        "earliest" => 0,
        h => num(h).unwrap_or(none),
    };
    let here = match f.get("blockHash") {
        Some(h) => low(l.get("blockHash")) == low(Some(h)),
        None => (bound("fromBlock", 0)..=bound("toBlock", head)).contains(&at),
    };
    let one_of = |want: Option<&In>, got: String| match want {
        None | Some(In::Null) => true,
        Some(In::Arr(a)) => a.is_empty() || a.iter().any(|x| low(Some(x)) == got),
        some => low(some) == got,
    };
    let topics = l.get("topics").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default();
    here && one_of(f.get("address"), low(l.get("address"))) && f.get("topics").and_then(In::as_arr).is_none_or(|t| t.iter().enumerate().all(|(i, want)| topics.get(i).map_or(matches!(want, In::Null), |g| one_of(Some(want), low(Some(g))))))
}

impl World {
    pub fn read(v: &In) -> World {
        let n = |k: &str| match v.get(k) {
            Some(In::Int(n)) => u64::try_from(*n).unwrap_or(0),
            _ => 0,
        };
        let tape = match v.get("tape") {
            Some(In::Obj(m)) => m.iter().map(|(k, x)| (k.clone(), x.as_str().unwrap_or_default().to_string())).collect(),
            _ => BTreeMap::new(),
        };
        World { chain: n("chain"), head: n("head"), now: n("now"), logs: v.get("logs").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default(), tape, over: Vec::new() }
    }

    pub fn written(&self) -> String {
        let quote = |s: &str| String::from_utf8(eravon_literals::json::write(&Out::S(s.to_string()))).expect("text");
        let tape: Vec<String> = self.tape.iter().map(|(k, v)| format!("{}:{}", quote(k), quote(v))).collect();
        format!("{{\"chain\":{},\"head\":{},\"logs\":[{}],\"now\":{},\"tape\":{{\n{}\n}}}}", self.chain, self.head, self.logs.iter().map(text).collect::<Vec<_>>().join(",\n"), self.now, tape.join(",\n"))
    }

    fn one(&mut self, key: String, method: &str, params: &[In], miss: &Ask<'_>) -> Result<String, String> {
        if let Some(v) = self.tape.get(&key) {
            return match v.strip_prefix('!') {
                Some(e) => Err(e.to_string()),
                None => Ok(v.clone()),
            };
        }
        let said = miss(method, params);
        self.tape.insert(key, match &said {
            Ok(v) => v.clone(),
            Err(e) => format!("!{e}"),
        });
        said
    }

    fn called(&mut self, from: &str, to: &str, data: &str, miss: &Ask<'_>) -> Result<String, String> {
        if let Some((.., out)) = self.over.iter().find(|(t, d, _)| t == to && data.starts_with(d.as_str())) {
            return Ok(format!("\"0x{out}\""));
        }
        let mut c = vec![("data".to_string(), In::Str(data.into())), ("to".to_string(), In::Str(to.into()))];
        if !from.is_empty() {
            c.push(("from".to_string(), In::Str(from.into())));
        }
        self.one(call_key(from, to, data), "eth_call", &[In::Obj(c), In::Str("latest".into())], miss)
    }

    pub fn answer(&mut self, method: &str, params: &[In], miss: &Ask<'_>) -> Say {
        let quoted = |s: String| Say::Ok(format!("\"{s}\""));
        let said = |r: Result<String, String>| r.map_or_else(Say::Err, Say::Ok);
        match method {
            "eth_chainId" => quoted(format!("0x{:x}", self.chain)),
            "eth_blockNumber" => quoted(format!("0x{:x}", self.head)),
            "eth_getLogs" => {
                let f = params.first().cloned().unwrap_or(In::Null);
                Say::Ok(format!("[{}]", self.logs.iter().filter(|l| matches(l, &f, self.head)).map(text).collect::<Vec<_>>().join(",")))
            }
            "eth_getBlockByNumber" => {
                let n = num(&low(params.first())).unwrap_or(self.head);
                if n > self.head {
                    return Say::Ok("null".into());
                }
                let at = In::Str(format!("0x{n:x}"));
                said(self.one(format!("block {n}"), method, &[at, In::Bool(false)], miss))
            }
            "eth_call" => {
                let c = params.first().cloned().unwrap_or(In::Null);
                let data = low(c.get("data").or_else(|| c.get("input")));
                let (from, to) = (low(c.get("from")), low(c.get("to")));
                match inner(&data).filter(|_| to == MULTICALL) {
                    Some(calls) => {
                        let outs: Vec<(bool, String)> = calls
                            .iter()
                            .map(|(to, data)| match self.called("", to, data, miss) {
                                Ok(v) => (true, v.trim_matches('"').to_string()),
                                Err(_) => (false, "0x".into()),
                            })
                            .collect();
                        quoted(outer(&outs))
                    }
                    None => said(self.called(&from, &to, &data, miss)),
                }
            }
            "eth_getProof" | "eth_feeHistory" | "eth_maxPriorityFeePerGas" | "eth_gasPrice" | "debug_traceTransaction" | "trace_transaction" | "eth_getBlockReceipts" => Say::Err("{\"code\":-32601,\"message\":\"the method does not exist/is not available\"}".into()),
            _ => {
                let at_head: Vec<In> = params.iter().map(|p| if matches!(method, "eth_getCode" | "eth_getBalance" | "eth_getStorageAt" | "eth_getTransactionCount") && p.as_str().is_some_and(|s| s.len() < 40 && s != "0x0") && num(&low(Some(p))).is_none_or(|n| n > 0xffff) { In::Str("latest".into()) } else { p.clone() }).collect();
                let key = format!("{method} {}", at_head.iter().map(|p| text(p).to_ascii_lowercase()).collect::<Vec<_>>().join(" "));
                said(self.one(key, method, &at_head, miss))
            }
        }
    }
}

pub fn never(method: &str, params: &[In]) -> Result<String, String> {
    panic!("this world was not asked this when it was recorded: {method} {}", params.iter().map(text).collect::<Vec<_>>().join(" "))
}
