use eravon_casepost::json::{self, Value};
use eravon_casepost::{b64, http};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Heard,
    Said,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub url: String,
    pub frames: Vec<(Way, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub url: String,
    pub method: String,
    pub path: String,
    pub head: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub status: u16,
    pub reason: String,
    pub answer: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reel {
    pub lines: Vec<Line>,
    pub asks: Vec<Ask>,
}

#[derive(Clone, Debug, Default)]
pub struct Tape {
    reel: Arc<Mutex<Reel>>,
    open: Arc<AtomicUsize>,
}

const HEADS: [&str; 6] = ["authorization", "content-length", "content-type", "x-content-length", "x-content-type", "x-sha-256"];

impl Tape {
    fn held(&self) -> MutexGuard<'_, Reel> {
        self.reel.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn line(&self, url: &str) -> usize {
        self.open.fetch_add(1, Ordering::SeqCst);
        let mut r = self.held();
        r.lines.push(Line { url: url.to_string(), frames: Vec::new() });
        r.lines.len() - 1
    }

    pub fn frame(&self, line: usize, way: Way, text: &str) {
        if let Some(l) = self.held().lines.get_mut(line) {
            l.frames.push((way, text.to_string()));
        }
    }

    pub fn ask(&self, url: &str, head: &str, body: &[u8], answer: &[u8]) {
        let mut first = head.lines().next().unwrap_or_default().split_whitespace();
        let (method, path) = (first.next().unwrap_or_default().to_string(), first.next().unwrap_or_default().to_string());
        let head = head.lines().skip(1).filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).filter(|(k, _)| HEADS.contains(&k.as_str())).collect();
        let a = http::read(answer, method != "HEAD").unwrap_or(http::Answer { status: 0, head: Vec::new(), body: Vec::new() });
        let reason = a.header("x-reason").unwrap_or_default().to_string();
        self.held().asks.push(Ask { url: url.to_string(), method, path, head, body: body.to_vec(), status: a.status, reason, answer: a.body });
    }

    pub fn hung_up(&self) {
        self.open.fetch_sub(1, Ordering::SeqCst);
    }

    pub fn reel(&self) -> Reel {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while self.open.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        self.held().clone()
    }
}

fn two(a: &str, b: &str) -> Value {
    Value::Arr(vec![Value::s(a), Value::s(b)])
}

impl Reel {
    pub fn value(&self) -> Vec<(String, Value)> {
        let lines = self.lines.iter().map(|l| Value::Obj(vec![("url".into(), Value::s(&l.url)), ("frames".into(), Value::Arr(l.frames.iter().map(|(w, t)| two(if *w == Way::Heard { ">" } else { "<" }, t)).collect()))])).collect();
        let asks = self
            .asks
            .iter()
            .map(|a| {
                Value::Obj(vec![
                    ("url".into(), Value::s(&a.url)),
                    ("method".into(), Value::s(&a.method)),
                    ("path".into(), Value::s(&a.path)),
                    ("head".into(), Value::Arr(a.head.iter().map(|(k, v)| two(k, v)).collect())),
                    ("body".into(), Value::Str(b64::std_encode(&a.body))),
                    ("status".into(), Value::n(a.status.into())),
                    ("reason".into(), Value::s(&a.reason)),
                    ("answer".into(), Value::Str(b64::std_encode(&a.answer))),
                ])
            })
            .collect();
        vec![("lines".into(), Value::Arr(lines)), ("asks".into(), Value::Arr(asks))]
    }

    pub fn of(v: &Value) -> Option<Reel> {
        let pair = |x: &Value| Some((x.arr()?.first()?.str()?.to_string(), x.arr()?.get(1)?.str()?.to_string()));
        let text = |x: &Value, k: &str| x.member(k)?.str().map(str::to_string);
        let bytes = |x: &Value, k: &str| b64::std_decode(x.member(k)?.str()?);
        let lines = v.member("lines")?.arr()?.iter().map(|l| {
            let frames = l.member("frames")?.arr()?.iter().map(|f| pair(f).map(|(w, t)| (if w == ">" { Way::Heard } else { Way::Said }, t))).collect::<Option<Vec<_>>>()?;
            Some(Line { url: text(l, "url")?, frames })
        });
        let asks = v.member("asks")?.arr()?.iter().map(|a| {
            Some(Ask {
                url: text(a, "url")?,
                method: text(a, "method")?,
                path: text(a, "path")?,
                head: a.member("head")?.arr()?.iter().map(pair).collect::<Option<Vec<_>>>()?,
                body: bytes(a, "body")?,
                status: u16::try_from(a.member("status")?.u64()?).ok()?,
                reason: text(a, "reason")?,
                answer: bytes(a, "answer")?,
            })
        });
        Some(Reel { lines: lines.collect::<Option<Vec<_>>>()?, asks: asks.collect::<Option<Vec<_>>>()? })
    }
}

pub fn written(members: &[(String, Value)]) -> String {
    let mut out = String::from("{\n");
    for (i, (k, v)) in members.iter().enumerate() {
        let end = if i + 1 < members.len() { ",\n" } else { "\n}\n" };
        let one = match v {
            Value::Arr(a) if !a.is_empty() => format!("[\n{}\n]", a.iter().map(json::wire).collect::<Vec<_>>().join(",\n")),
            v => json::wire(v),
        };
        out.push_str(&format!("{}: {one}{end}", json::wire_text(k)));
    }
    out
}
