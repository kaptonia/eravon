use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eravon_chain as theirs;
use eravon_chain_page as ours;
use eravon_literals::json::In;
use ours::drive::{Reader, Reading};
use zikaron_webread::Came;

#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    Ok(String),
    Err(String),
    Http(u16),
    Late,
}

pub fn ok(json: impl Into<String>) -> (u64, Say) {
    (0, Say::Ok(json.into()))
}

pub fn quoted(s: &str) -> (u64, Say) {
    ok(format!("\"{s}\""))
}

pub fn err(code: i64, message: &str) -> (u64, Say) {
    (0, Say::Err(format!("{{\"code\":{code},\"message\":\"{message}\"}}")))
}

pub struct Ask<'a> {
    pub node: usize,
    pub index: bool,
    pub method: &'a str,
    pub params: &'a [In],
    pub nth: usize,
}

impl Ask<'_> {
    pub fn text(&self, i: usize) -> &str {
        self.params.get(i).and_then(In::as_str).unwrap_or_default()
    }

    pub fn number(&self, i: usize) -> u64 {
        u64::from_str_radix(self.text(i).trim_start_matches("0x"), 16).unwrap_or(0)
    }

    pub fn range(&self) -> (u64, u64) {
        let at = |k: &str| self.params.first().and_then(|f| f.get(k)).and_then(In::as_str).and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        (at("fromBlock"), at("toBlock"))
    }
}

type Script = Arc<dyn Fn(&Ask) -> (u64, Say) + Send + Sync>;

#[derive(Clone)]
pub struct World {
    pub chain: u64,
    pub nodes: Vec<String>,
    pub indexes: Vec<String>,
    script: Script,
    asked: Arc<Mutex<BTreeMap<(String, String), usize>>>,
}

pub const BEAT_MS: u64 = 20;

impl World {
    pub fn new(chain: u64, nodes: usize, indexes: usize, script: impl Fn(&Ask) -> (u64, Say) + Send + Sync + 'static) -> World {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::SeqCst);
        let named = |what: &str, n: usize| (0..n).map(|i| format!("https://w{id}-{what}{i}.example/")).collect();
        World { chain, nodes: named("n", nodes), indexes: named("x", indexes), script: Arc::new(script), asked: Arc::default() }
    }

    fn says(&self, host: &str, method: &str, params: &[In]) -> (u64, Say) {
        let is = |u: &String| u.trim_start_matches("https://").trim_end_matches('/') == host;
        let index = self.indexes.iter().position(is);
        let node = index.or_else(|| self.nodes.iter().position(is)).expect("a node of this world");
        let nth = {
            let mut a = self.asked.lock().unwrap();
            let n = a.entry((host.to_string(), method.to_string())).or_insert(0);
            *n += 1;
            *n - 1
        };
        (self.script)(&Ask { node, index: index.is_some(), method, params, nth })
    }

    fn fresh(&self) {
        self.asked.lock().unwrap().clear();
    }

    pub fn theirs(&self) -> theirs::endpoints::Table {
        let logs: Vec<&str> = self.indexes.iter().map(String::as_str).collect();
        theirs::endpoints::Table::new(self.chain, self.nodes.clone()).unwrap().with_indexes(theirs::table::Indexes::written(self.chain, &logs))
    }

    pub fn ours(&self) -> ours::endpoints::Table {
        let logs: Vec<&str> = self.indexes.iter().map(String::as_str).collect();
        ours::endpoints::Table::new(self.chain, self.nodes.clone()).unwrap().with_indexes(ours::table::Indexes::written(self.chain, &logs))
    }
}

fn question(q: &In) -> (String, String, Vec<In>) {
    let id = match q.get("id") {
        Some(In::Int(n)) => n.to_string(),
        Some(In::Str(s)) => format!("\"{s}\""),
        _ => "null".into(),
    };
    (id, q.get("method").and_then(In::as_str).unwrap_or_default().to_string(), q.get("params").and_then(In::as_arr).map(<[In]>::to_vec).unwrap_or_default())
}

impl theirs::transport::Transport for World {
    fn post(&self, url: &theirs::seam::Url, body: &[u8]) -> theirs::fault::R<theirs::transport::Answer> {
        let q = eravon_literals::json::read(body).expect("a question in json");
        let answer = |status: u16, body: String| Ok(theirs::transport::Answer { status, location: None, body: body.into_bytes() });
        if matches!(q, In::Arr(_)) {
            return answer(400, "one at a time".into());
        }
        let (id, method, params) = question(&q);
        let (rank, say) = self.says(&url.host, &method, &params);
        std::thread::sleep(Duration::from_millis(rank * BEAT_MS));
        match say {
            Say::Ok(json) => answer(200, format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{json}}}")),
            Say::Err(json) => answer(200, format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{json}}}")),
            Say::Http(status) => answer(status, "no".into()),
            Say::Late => Err(theirs::fault::Fault::Transport("late".into())),
        }
    }
}

pub fn run<T>(world: &World, work: impl FnMut() -> T + 'static) -> (T, u64) {
    let reader = Reader::default();
    let mut r = Reading::new(&reader, work);
    let mut now = 1_000u64;
    let mut due: BTreeMap<(u64, u64), Came> = BTreeMap::new();
    let mut beat = r.beat(now, None);
    loop {
        for a in &beat.ask {
            let q = eravon_literals::json::read(&a.body).expect("a question in json");
            let (id, method, params) = question(&q);
            let host = a.url.trim_start_matches("https://").trim_end_matches('/').to_string();
            let (rank, say) = world.says(&host, &method, &params);
            let came = match say {
                Say::Ok(json) => Came::Answer { status: 200, body: format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{json}}}").into_bytes() },
                Say::Err(json) => Came::Answer { status: 200, body: format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{json}}}").into_bytes() },
                Say::Http(status) => Came::Answer { status, body: b"no".to_vec() },
                Say::Late => Came::Late,
            };
            due.insert((now + rank * BEAT_MS, a.ticket), came);
        }
        due.retain(|(_, t), _| !beat.drop.contains(t));
        if let Some(done) = beat.done {
            return (done.expect("an end"), now - 1_000);
        }
        let next = due.keys().next().copied();
        beat = match (next, beat.wake_ms) {
            (Some((at, ticket)), wake) if wake.is_none_or(|w| at <= w) => {
                now = now.max(at);
                let came = due.remove(&(at, ticket)).expect("due");
                r.beat(now, Some((ticket, came)))
            }
            (_, Some(wake)) => {
                now = now.max(wake);
                r.beat(now, None)
            }
            _ => panic!("nothing out and nothing to wait for"),
        };
    }
}

pub fn alike(world: &World, a: impl Fn(&World, &theirs::endpoints::Table) -> String, b: impl Fn(&ours::transport::Auto, &ours::endpoints::Table) -> String + 'static) -> String {
    theirs::patience::set_waits(Some(Duration::ZERO));
    let desktop = {
        let _one = theirs::action::open(None);
        let t = world.theirs();
        a(world, &t)
    };
    world.fresh();
    let t = world.ours();
    let (page, _) = run(world, move || b(&ours::transport::Auto, &t));
    assert_eq!(page, desktop, "the page and the desktop part");
    page
}
