use eravon::json::Value;
use eravon_literals::json::{In, Out};
use zikaron_webread::judge::FactTables;
use zikaron_webread::rpc::{Broke, Trouble as Raw};
use zikaron_webread::scan::{Asked as LogsAsked, LogFilter, Refusal, Topic};
use zikaron_webread::trouble::{said, Code as Coded, Trouble, Why};
use zikaron_webread::wire::{self, W};
use zikaron_webread::{How, LogsSaid, Outcome, Question, Said, Served, Told};

pub use crate::sending::{void_read, VoidSaid};

use crate::book::{self, Look, FIRST};
use crate::endpoints::Table;
use crate::fault::{Fault, R};
use crate::seam::{self, NodeAt};
use crate::transport::Transport;

pub const BLOCK_FACTS: [&str; 3] = ["baseFeePerGas", "number", "timestamp"];
pub const TX_FACTS: [&str; 5] = ["blockNumber", "from", "input", "to", "value"];
pub const RECEIPT_FACTS: [&str; 6] = ["blockNumber", "contractAddress", "effectiveGasPrice", "gasUsed", "logs", "status"];
pub const RECEIPT_LOG_FACTS: [&str; 7] = ["address", "blockNumber", "data", "logIndex", "topics", "transactionHash", "transactionIndex"];

pub(crate) const HOW: How = How {
    tables: FactTables { block: &BLOCK_FACTS, fee_history: &[], tx: &TX_FACTS, receipt: &RECEIPT_FACTS, receipt_maybe: &[], receipt_logs: &RECEIPT_LOG_FACTS },
    named: None,
    within: None,
    every: false,
};

const SETTLES_AFTER_MS: [u64; 4] = [500, 1_500, 4_000, 7_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agreement {
    Agreed,
    Single,
}

impl Agreement {
    pub const fn word(self) -> &'static str {
        match self {
            Agreement::Agreed => "agreed",
            Agreement::Single => "single",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Reading {
    pub value: In,
    pub agreement: Agreement,
    pub endpoints: usize,
    pub left: Vec<(NodeAt, String)>,
}

impl Reading {
    pub fn rows(&self) -> Vec<(&'static str, Out)> {
        let mut m = vec![
            ("agreement", Out::S(self.agreement.word().to_string())),
            ("endpoints", Out::N(self.endpoints as u64)),
        ];
        if !self.left.is_empty() {
            let one = |(e, why): &(NodeAt, String)| Out::O(vec![("endpoint", Out::S(e.said())), ("why", Out::S(why.clone()))]);
            m.push(("left", Out::A(self.left.iter().map(one).collect())));
        }
        m
    }

    pub fn to_act_on(&self, table: &Table, what: &str) -> R<()> {
        if enough_to_act(table, self.endpoints) {
            return Ok(());
        }
        let left: Vec<String> = self.left.iter().map(|(n, why)| format!("{} {why}", n.said())).collect();
        Err(Fault::Unread(format!("{what}:只有一处这样答,没有两处同答;{}", left.join(";"))))
    }
}

fn reading(value: In, n: usize) -> Reading {
    Reading { value, agreement: agreement_of(n), endpoints: n, left: Vec::new() }
}

pub fn places<'a>(nodes: impl IntoIterator<Item = &'a NodeAt>) -> usize {
    crate::endpoints::distinct_places(nodes.into_iter().map(NodeAt::written))
}

fn table_places(table: &Table) -> usize {
    crate::endpoints::distinct_places(table.list.iter().map(String::as_str))
}

pub fn places_here(table: &Table) -> usize {
    let serves = book::serves(&asked_of(table));
    let here = |i: usize| !matches!(serves.get(i), Some(Served::Chain(c)) if *c != table.on);
    crate::endpoints::distinct_places(table.list.iter().enumerate().filter(|(i, _)| here(*i)).map(|(_, u)| u.as_str()))
}

pub fn enough_to_act(table: &Table, places: usize) -> bool {
    places >= 2 || places_here(table) <= 1
}

fn agreement_of(n: usize) -> Agreement {
    if n >= 2 { Agreement::Agreed } else { Agreement::Single }
}

pub fn settles_a_revert(table: &Table, status: Option<u64>, places: usize) -> bool {
    status != Some(0) || enough_to_act(table, places)
}

fn asked_of(table: &Table) -> zikaron_webread::Table {
    let indexes = if crate::deploy::asks_an_index(table.on, &table.list) { table.indexes.nodes.iter().filter(|(c, _)| *c == table.on).map(|(_, u)| u.clone()).collect() } else { Vec::new() };
    zikaron_webread::Table { chain: table.on, nodes: table.list.clone(), indexes, deployed: crate::deploy::deployed(table.on) }
}

pub(crate) fn ask(table: &Table, question: Question, how: Look) -> R<std::rc::Rc<Outcome>> {
    if table.is_empty() {
        return Err(Fault::Usage("端点表是空的".into()));
    }
    book::asked(&asked_of(table), question, how)
}

fn value_of(o: &Out) -> Value {
    match o {
        Out::S(s) => Value::Str(s.clone()),
        Out::N(n) => Value::Int(*n),
        Out::B(b) => Value::Bool(*b),
        Out::A(a) => Value::Arr(a.iter().map(value_of).collect()),
        Out::O(m) => Value::Obj(m.iter().map(|(k, v)| ((*k).to_string(), value_of(v))).collect()),
        Out::Null => Value::Null,
    }
}

fn in_of(v: &Value) -> In {
    match v {
        Value::Null => In::Null,
        Value::Bool(b) => In::Bool(*b),
        Value::Int(n) => In::Int(*n as i64),
        Value::Str(s) => In::Str(s.clone()),
        Value::Arr(a) => In::Arr(a.iter().map(in_of).collect()),
        Value::Obj(m) => In::Obj(m.iter().map(|(k, x)| (k.clone(), in_of(x))).collect()),
    }
}

fn moving(p: &Value) -> bool {
    matches!(p, Value::Str(tag) if tag == seam::TAG_LATEST)
}

fn pinned(table: &Table, params: Value) -> R<Value> {
    let Value::Arr(ps) = params else { return Ok(params) };
    if !ps.iter().any(moving) {
        return Ok(Value::Arr(ps));
    }
    let head = Value::Str(seam::quantity(head(table)?));
    Ok(Value::Arr(ps.into_iter().map(|p| if moving(&p) { head.clone() } else { p }).collect()))
}

fn node_of(table: &Table, said: &str) -> NodeAt {
    table.list.iter().find(|u| crate::sayable(u) == said).map_or_else(|| NodeAt::new(said), NodeAt::new)
}

pub(crate) const UNANSWERED: &str = "unanswered ";

pub(crate) fn none_answered(failed: Vec<(NodeAt, Fault)>, places: usize) -> Fault {
    if failed.is_empty() {
        return Fault::Usage("端点表是空的".into());
    }
    let says_no = |f: &Fault| matches!(f, Fault::Execution(_));
    let one_alone = places > 1 && self::places(failed.iter().filter(|(_, f)| says_no(f)).map(|(n, _)| n)) == 1;
    let first = |which: &dyn Fn(&Fault) -> bool| failed.iter().map(|(_, f)| f).find(|f| which(f)).cloned();
    let lead = first(&|f| says_no(f) && !one_alone)
        .or_else(|| first(&|f| matches!(f, Fault::OverAsks(_))))
        .or_else(|| first(&|f| matches!(f, Fault::LogIndex(_))))
        .or_else(|| first(&|f| !says_no(f)))
        .unwrap_or_else(|| Fault::Transport("late 别处没有答".into()));
    let each: Vec<String> = failed.iter().map(|(n, f)| format!("{n} {}:{}", f.name(), f.detail())).collect();
    let detail = format!("{} · 每一家都没答:{}", lead.detail(), each.join(";"));
    match lead {
        Fault::Transport(_) => Fault::Transport(detail),
        Fault::Endpoint(_) => Fault::Endpoint(detail),
        Fault::Execution(_) => Fault::Execution(detail),
        Fault::Disagree(_) => Fault::Disagree(detail),
        Fault::WrongChain(_) => Fault::WrongChain(detail),
        Fault::Usage(_) => Fault::Usage(detail),
        Fault::Unread(_) => Fault::Unread(detail),
        Fault::Echo(_) => Fault::Echo(detail),
        Fault::OverAsks(_) => Fault::OverAsks(detail),
        Fault::LogIndex(_) => Fault::LogIndex(detail),
        Fault::Unconfirmed(_) => Fault::Unconfirmed(detail),
    }
}

fn silent(t: &Raw) -> bool {
    matches!(t, Raw::Transport(Broke::Short))
}

pub(crate) fn fault_of(table: &Table, t: &Trouble) -> Fault {
    let words = said(&t.why);
    match t.code {
        Coded::NoEndpoint => return Fault::Usage("端点表是空的".into()),
        Coded::Disagree => return Fault::Disagree(words),
        Coded::WrongChain => return Fault::WrongChain(words),
        _ => {}
    }
    let one = |w: &Why| match w {
        Why::Node { node, trouble } if !silent(trouble) => {
            let n = node_of(table, node);
            Some((n.clone(), crate::fault::of_trouble(&n, trouble.clone())))
        }
        Why::Unreadable { node } => Some((node_of(table, node), Fault::Endpoint(format!("malformed {node} 的答这一问读不出")))),
        _ => None,
    };
    let each: Vec<(NodeAt, Fault)> = match &t.why {
        Why::Each(all) => all.iter().filter_map(one).collect(),
        w => one(w).into_iter().collect(),
    };
    if each.is_empty() { Fault::Endpoint(format!("malformed {words}")) } else { none_answered(each, places_here(table)) }
}

fn head(table: &Table) -> R<u64> {
    match &ask(table, Question::Head, FIRST)?.told {
        Ok(Told::Head { block, .. }) => Ok(*block),
        Ok(_) => Err(Fault::Unread("head".into())),
        Err(t) => Err(fault_of(table, t)),
    }
}

fn left_of(table: &Table, why: &Why) -> Option<(NodeAt, String)> {
    match why {
        Why::Node { node, trouble } if !silent(trouble) => {
            let n = node_of(table, node);
            let f = crate::fault::of_trouble(&n, trouble.clone());
            Some((n, format!("{UNANSWERED}{}:{}", f.name(), f.detail())))
        }
        Why::Node { node, .. } => Some((node_of(table, node), format!("{UNANSWERED}{} · {node}", NOT_WAITED))),
        Why::Unreadable { node } => Some((node_of(table, node), "unreadable".to_string())),
        _ => None,
    }
}

pub const NOT_WAITED: &str = "E_CHAIN_TRANSPORT:没等到:头一家答了之后它在宽限内没答";

fn answers<'a>(o: &'a Outcome, method: &'a str) -> impl Iterator<Item = (usize, &'a W)> {
    o.asked.iter().filter(move |a| a.method == method).flat_map(|a| &a.nodes).filter_map(|(i, s)| match s {
        Said::Answer(w) => Some((*i, w)),
        _ => None,
    })
}

const LOG_BLOCK: &str = "blockHash";

fn kept_log_blocks(value: &mut In, given: &[&W]) {
    let In::Obj(members) = value else { return };
    let Some(In::Arr(logs)) = members.iter_mut().find(|(k, _)| k == "logs").map(|(_, v)| v) else { return };
    let given: Vec<&[W]> = given.iter().filter_map(|w| w.member("logs")?.as_arr()).collect();
    for (i, log) in logs.iter_mut().enumerate() {
        let In::Obj(log) = log else { continue };
        let said: Vec<Option<&str>> = given.iter().map(|logs| logs.get(i)?.member(LOG_BLOCK)?.as_str()).collect();
        if let Some(Some(first)) = said.first().filter(|f| said.iter().all(|x| x == *f)) {
            log.push((LOG_BLOCK.to_string(), In::Str((*first).to_string())));
            log.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }
}

fn unsettled(table: &Table, o: &Outcome) -> R<bool> {
    let Some(block) = answers(o, seam::M_GET_RECEIPT).filter_map(|(_, w)| w.member("blockNumber").and_then(zikaron_webread::tx::hex_qty)).max() else { return Ok(false) };
    Ok(head(table)?.checked_sub(block).is_none_or(|deep| deep <= crate::settled::margin_of(table.on)))
}

fn asked_until_settled(table: &Table, method: &str, params: &Value) -> R<std::rc::Rc<Outcome>> {
    let question = || Question::Ask { method: method.to_string(), params: params.clone(), how: HOW };
    let mut o = ask(table, question(), FIRST)?;
    if method != seam::M_GET_RECEIPT {
        return Ok(o);
    }
    for (n, after_ms) in (1u32..).zip(SETTLES_AFTER_MS) {
        if !matches!(&o.told, Err(t) if t.code == Coded::Disagree) || !unsettled(table, &o)? {
            break;
        }
        o = ask(table, question(), Look { nth: n, after_ms, anew: true })?;
    }
    Ok(o)
}

fn names_its_chain(table: &Table, row: usize, o: &Outcome) -> R<bool> {
    if matches!(o.chains.get(row), Some(Served::Chain(_))) {
        return Ok(true);
    }
    let again = ask(table, Question::Nodes, Look { nth: 1, after_ms: 0, anew: true })?;
    Ok(matches!(again.chains.get(row), Some(Served::Chain(c)) if *c == table.on))
}

pub fn read_agreed<T: Transport>(_t: &T, table: &Table, method: &'static str, params: Vec<Out>) -> R<Reading> {
    let params = pinned(table, Value::Arr(params.iter().map(value_of).collect()))?;
    let o = asked_until_settled(table, method, &params)?;
    let r = match &o.told {
        Ok(Told::Reading(r)) => r,
        Ok(_) => return Err(Fault::Unread(method.to_string())),
        Err(t) => return Err(fault_of(table, t)),
    };
    let rows: Vec<&str> = r.sources.iter().filter_map(|i| table.list.get(*i)).map(String::as_str).collect();
    let n = crate::endpoints::distinct_places(rows.iter().copied());
    if let (true, Some(row)) = (n < 2, r.sources.first()) {
        if !names_its_chain(table, *row, &o)? {
            return Err(Fault::Unread(format!("{UNANSWERED}{} 还没答过链号,它独自答的读不当成链 {} 的", NodeAt::new(rows.first().copied().unwrap_or_default()).said(), table.on)));
        }
    }
    let mut value = in_of(&r.value);
    if method == seam::M_GET_RECEIPT {
        let given: Vec<&W> = answers(&o, method).filter(|(i, _)| r.sources.contains(i)).map(|(_, w)| w).collect();
        kept_log_blocks(&mut value, &given);
    }
    let left = r.unanswered.iter().filter_map(|w| left_of(table, w)).collect();
    Ok(Reading { value, agreement: agreement_of(n), endpoints: n, left })
}

pub(crate) fn whole<T: Transport>(_t: &T, table: &Table, method: &str, params: Value) -> R<Value> {
    match &ask(table, Question::Ask { method: method.to_string(), params, how: HOW }, FIRST)?.told {
        Ok(Told::Reading(r)) => Ok(r.value.clone()),
        Ok(_) => Err(Fault::Unread(method.to_string())),
        Err(t) => Err(fault_of(table, t)),
    }
}

pub fn as_str(r: &Reading) -> R<String> {
    r.value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| Fault::Endpoint(format!("答该是一串文本,给的是 {:?}", r.value)))
}

pub fn balance<T: Transport>(t: &T, table: &Table, addr: &str, at: &str) -> R<(String, Reading)> {
    seam::need_address(addr)?;
    let r = read_agreed(
        t,
        table,
        seam::M_GET_BALANCE,
        vec![Out::S(addr.to_string()), Out::S(at.to_string())],
    )?;
    let dec = seam::read_big_decimal(&as_str(&r)?)?;
    Ok((dec, r))
}

pub fn call<T: Transport>(
    t: &T,
    table: &Table,
    to: &str,
    data: &str,
    at: &str,
) -> R<(String, Reading)> {
    seam::need_address(to)?;
    seam::need_hex_bytes("calldata", data)?;
    let r = read_agreed(
        t,
        table,
        seam::M_CALL,
        vec![
            Out::O(vec![("data", Out::S(data.to_string())), ("to", Out::S(to.to_string()))]),
            Out::S(at.to_string()),
        ],
    )?;
    let out = as_str(&r)?;
    Ok((out, r))
}

pub fn call_from<T: Transport>(
    t: &T,
    table: &Table,
    from: &str,
    to: &str,
    data: &str,
    at: &str,
) -> R<(String, Reading)> {
    seam::need_address(from)?;
    seam::need_address(to)?;
    seam::need_hex_bytes("calldata", data)?;
    let r = read_agreed(
        t,
        table,
        seam::M_CALL,
        vec![
            Out::O(vec![("data", Out::S(data.to_string())), ("from", Out::S(from.to_string())), ("to", Out::S(to.to_string()))]),
            Out::S(at.to_string()),
        ],
    )?;
    let out = as_str(&r)?;
    Ok((out, r))
}

pub fn code<T: Transport>(t: &T, table: &Table, addr: &str, at: &str) -> R<(Vec<u8>, Reading)> {
    seam::need_address(addr)?;
    let r = read_agreed(
        t,
        table,
        seam::M_GET_CODE,
        vec![Out::S(addr.to_string()), Out::S(at.to_string())],
    )?;
    let hex = as_str(&r)?;
    let body = hex
        .strip_prefix("0x")
        .ok_or_else(|| Fault::Endpoint(format!("运行码该以 0x 起头:{hex:?}")))?;
    if body.len() % 2 != 0 || !body.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Fault::Endpoint(format!("运行码不是偶数位十六进制:{hex:?}")));
    }
    let mut out = Vec::with_capacity(body.len() / 2);
    let b = body.as_bytes();
    for p in b.chunks(2) {
        let v = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
        out.push((v(p[0]) << 4) | v(p[1]));
    }
    Ok((out, r))
}

fn noted<X>(_: R<X>) {}

pub fn holds_ahead(table: &Table) -> bool {
    book::is_open() && !table.is_empty()
}

pub fn together<T: Transport, X>(_t: &T, _table: &Table, work: impl FnOnce() -> X) -> X {
    work()
}

pub fn ahead_codes<T: Transport>(t: &T, table: &Table, addrs: &[String], at: &str) {
    addrs.iter().for_each(|a| noted(code(t, table, a, at)));
}

pub fn ahead_codes_by<T: Transport>(t: &T, table: &Table, wants: &[(String, u64)]) {
    wants.iter().for_each(|(a, b)| noted(code(t, table, a, &seam::quantity(*b))));
}

pub fn ahead_calls<T: Transport>(t: &T, table: &Table, from: Option<&str>, calls: &[(String, String)], at: &str) {
    for (to, data) in calls {
        noted(match from {
            Some(f) => call_from(t, table, f, to, data, at),
            None => call(t, table, to, data, at),
        });
    }
}

pub fn ahead_reads<T: Transport>(t: &T, table: &Table, codes: &[String], balances: &[String], calls: &[(String, String)], at: &str) {
    ahead_codes(t, table, codes, at);
    balances.iter().for_each(|a| noted(balance(t, table, a, at)));
    ahead_calls(t, table, None, calls, at);
}

pub fn ahead_blocks<T: Transport>(t: &T, table: &Table, numbers: &[u64]) {
    numbers.iter().for_each(|n| noted(read_agreed(t, table, seam::M_GET_BLOCK, vec![Out::S(seam::quantity(*n)), Out::B(false)])));
}

pub fn chain_guard<T: Transport>(_t: &T, table: &Table, expect: u64) -> R<()> {
    if table.on == expect { Ok(()) } else { Err(Fault::WrongChain(format!("these nodes are on chain {}, this reads chain {expect}", table.on))) }
}

pub fn ask_ahead<T: Transport>(t: &T, table: &Table, method: &'static str, params: &[String]) {
    for p in params {
        if let Ok(In::Arr(v)) = eravon_literals::json::read(p.as_bytes()) {
            noted(read_agreed(t, table, method, v.iter().filter_map(In::as_str).map(|x| Out::S(x.to_string())).collect()));
        }
    }
}

pub fn ahead_receipts<T: Transport>(t: &T, table: &Table, hashes: &[String]) {
    hashes.iter().for_each(|h| noted(read_agreed(t, table, seam::M_GET_RECEIPT, vec![Out::S(h.clone())])));
}

pub fn ahead_anchors<T: Transport>(t: &T, table: &Table, _chain: u64, wants: &[crate::ahead::Want]) {
    for w in wants {
        noted(transaction(t, table, &seam::hex_of(&w.tx)));
        noted(read_agreed(t, table, seam::M_GET_RECEIPT, vec![Out::S(seam::hex_of(&w.tx))]));
        ahead_blocks(t, table, &[w.number]);
        let who = seam::hex_of(&w.who);
        ahead_codes_by(t, table, &w.number.checked_sub(1).into_iter().chain([w.number]).map(|n| (who.clone(), n)).collect::<Vec<_>>());
    }
}

pub fn side_by_side<I: Send + 'static, X: Send + 'static>(items: Vec<I>, work: impl Fn(I) -> X + Send + Sync + 'static) -> Vec<X> {
    items.into_iter().map(work).collect()
}

pub fn both<A: Send + 'static, B: Send + 'static>(a: impl FnOnce() -> A + Send + 'static, b: impl FnOnce() -> B + Send + 'static) -> (A, B) {
    (a(), b())
}

pub fn instance_from(table: &Table, opened: u64) -> u64 {
    opened.saturating_sub(eravon_literals::constants::scan_backoff(table.on))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Topic(usize),
    Instance(Deployed),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deployed {
    Known,
    Look,
}

impl Deployed {
    pub fn by(opened: u64) -> Deployed {
        if opened > 0 { Deployed::Known } else { Deployed::Look }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sought {
    pub instance: String,
    pub from: u64,
    pub deployed: Deployed,
}

impl Sought {
    pub fn of(instance: &str, opened: Option<u64>) -> Sought {
        let from = opened.unwrap_or(0);
        Sought { instance: instance.to_string(), from, deployed: Deployed::by(from) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogAsk {
    pub addrs: Vec<String>,
    pub topics: Vec<Vec<String>>,
    pub subject: Subject,
    pub from: u64,
    pub to: seam::Upto,
}

impl LogAsk {
    pub fn instance(addr: &str, deployed: Deployed, from: u64, to: seam::Upto) -> LogAsk {
        LogAsk { addrs: vec![addr.to_string()], topics: Vec::new(), subject: Subject::Instance(deployed), from, to }
    }

    pub fn named(addr: Option<&str>, topics: Vec<Vec<String>>, at: usize, from: u64, to: seam::Upto) -> LogAsk {
        LogAsk { addrs: addr.map(str::to_string).into_iter().collect(), topics, subject: Subject::Topic(at), from, to }
    }

    pub fn rest(&self) -> R<String> {
        match self.subject {
            Subject::Topic(i) => {
                if i == 0 || !matches!(self.topics.get(i), Some(x) if !x.is_empty() && x.iter().all(|v| !v.is_empty())) {
                    return Err(Fault::Usage(format!("取日志要点名主体:主题位 {i} 空着")));
                }
            }
            Subject::Instance(_) => {
                if self.addrs.is_empty() {
                    return Err(Fault::Usage("取日志要点名主体:查询地址空着".into()));
                }
            }
        }
        if self.addrs.len() > seam::FILTER_FAN {
            return Err(Fault::Usage(format!("一问的地址该有 1 至 {} 个,给的是 {} 个", seam::FILTER_FAN, self.addrs.len())));
        }
        match self.addrs.as_slice() {
            [] => filter_any(None, &self.topics),
            [one] => filter_any(Some(one), &self.topics),
            many => {
                for a in many {
                    seam::need_address(a)?;
                }
                let list: Vec<String> = many.iter().map(|a| format!("\"{}\"", a.to_ascii_lowercase())).collect();
                Ok(format!(",\"address\":[{}]{}", list.join(","), topics_rest(&self.topics)?))
            }
        }
    }
}

pub fn logs_asked<T: Transport>(t: &T, table: &Table, ask: &LogAsk) -> R<(Vec<In>, Reading)> {
    logs_where_code(t, table, ask, table.facts.floor)
}

pub fn logs_asked_whole<T: Transport>(t: &T, table: &Table, ask: &LogAsk) -> R<(Vec<In>, Reading)> {
    logs_where_code(t, table, ask, u64::MAX)
}

fn logs_where_code<T: Transport>(t: &T, table: &Table, ask: &LogAsk, first: u64) -> R<(Vec<In>, Reading)> {
    let rest = ask.rest()?;
    if let (Subject::Instance(deployed), [addr]) = (ask.subject, ask.addrs.as_slice())
        && let Code::None(r) = code_there(t, table, addr, deployed)?
    {
        return Ok((Vec::new(), Reading { value: In::Arr(Vec::new()), ..r }));
    }
    logs_over(table, &rest, ask.from, ask.to, first)
}

enum Code {
    There,
    None(Reading),
    OneSaysNone,
}

fn code_there<T: Transport>(t: &T, table: &Table, addr: &str, deployed: Deployed) -> R<Code> {
    if deployed == Deployed::Known {
        return Ok(Code::There);
    }
    let (body, r) = code(t, table, addr, seam::TAG_LATEST)?;
    match (body.is_empty(), r.agreement) {
        (false, _) => {}
        (true, Agreement::Single) if table_places(table) > 1 => return Ok(Code::OneSaysNone),
        (true, _) => return Ok(Code::None(r)),
    }
    match call(t, table, addr, &stage_call(), seam::TAG_LATEST) {
        Ok((out, r)) if untouched(&out) && (r.agreement != Agreement::Single || table_places(table) < 2) => Ok(Code::None(r)),
        Err(Fault::Unread(d)) if d == book::WAITS => Err(Fault::Unread(d)),
        _ => Ok(Code::There),
    }
}

pub const STAGE: &str = "stage()";

fn stage_call() -> String {
    eravon::hexfmt::encode(&eravon::cryptox::keccak256(STAGE.as_bytes())[..4])
}

fn untouched(stage: &str) -> bool {
    stage.strip_prefix("0x").is_some_and(|w| w.len() >= 128 && w.as_bytes()[..128].iter().all(|b| *b == b'0'))
}

fn batches(sorted: &[(u64, String)], young: u64) -> Vec<&[(u64, String)]> {
    let (unknown, known) = sorted.split_at(sorted.partition_point(|(f, _)| *f == 0));
    let (old, fresh) = known.split_at(known.partition_point(|(f, _)| *f < young));
    unknown.chunks(1).chain(old.chunks(seam::FILTER_FAN)).chain(fresh.chunks(seam::FILTER_FAN)).collect()
}

pub fn logs_of_instances<T: Transport>(t: &T, table: &Table, sought: &[Sought]) -> R<Vec<In>> {
    let unseen: Vec<String> = sought.iter().filter(|s| s.deployed == Deployed::Look).map(|s| s.instance.clone()).collect();
    ahead_codes(t, table, &unseen, seam::TAG_LATEST);
    ahead_calls(t, table, None, &unseen.into_iter().map(|i| (i, stage_call())).collect::<Vec<_>>(), seam::TAG_LATEST);
    let (mut there, mut unsure): (Vec<(u64, String)>, Vec<(u64, String)>) = (Vec::new(), Vec::new());
    for s in sought {
        let one = (s.from, s.instance.to_ascii_lowercase());
        match code_there(t, table, &s.instance, s.deployed)? {
            Code::There => there.push(one),
            Code::OneSaysNone => unsure.push(one),
            Code::None(_) => {}
        }
    }
    there.sort();
    unsure.sort();
    if there.is_empty() && unsure.is_empty() {
        return Ok(Vec::new());
    }
    let young = match there.iter().any(|(f, _)| *f > 0) {
        true => head(table)?.saturating_sub(eravon_literals::constants::scan_backoff(table.on)),
        false => u64::MAX,
    };
    let asks: Vec<LogAsk> = batches(&there, young)
        .into_iter()
        .chain(unsure.chunks(seam::FILTER_FAN))
        .map(|part| LogAsk { addrs: part.iter().map(|(_, i)| i.clone()).collect(), topics: Vec::new(), subject: Subject::Instance(Deployed::Known), from: instance_from(table, part[0].0), to: seam::Upto::Latest })
        .collect();
    logs_asked_ahead(t, table, &asks, false);
    let mut out = Vec::new();
    for ask in &asks {
        out.extend(logs_asked(t, table, ask)?.0);
    }
    Ok(out)
}

pub fn logs_asked_ahead<T: Transport>(t: &T, table: &Table, asks: &[LogAsk], whole: bool) {
    asks.iter().for_each(|a| noted(if whole { logs_asked_whole(t, table, a) } else { logs_asked(t, table, a) }));
}

fn filter_any(addr: Option<&str>, topics: &[Vec<String>]) -> R<String> {
    if addr.is_none() && topics.iter().all(Vec::is_empty) {
        return Err(Fault::Usage(
            "取日志的过滑不许全空:地址与 topic 至少要有一样(零全局订阅)".into(),
        ));
    }
    let mut rest = String::new();
    if let Some(aa) = addr {
        seam::need_address(aa)?;
        rest.push_str(&format!(",\"address\":\"{aa}\""));
    }
    rest.push_str(&topics_rest(topics)?);
    Ok(rest)
}

fn topics_rest(topics: &[Vec<String>]) -> R<String> {
    if topics.is_empty() {
        return Ok(String::new());
    }
    let mut parts = Vec::with_capacity(topics.len());
    for x in topics {
        let mut each = Vec::with_capacity(x.len());
        for v in x {
            seam::need_hex_bytes("topic", v)?;
            if v.len() != 66 {
                return Err(Fault::Usage(format!("topic 要恰三十二字节:{v:?}")));
            }
            each.push(format!("\"{v}\""));
        }
        parts.push(match each.len() {
            0 => "null".to_string(),
            1 => each.remove(0),
            _ => format!("[{}]", each.join(",")),
        });
    }
    Ok(format!(",\"topics\":[{}]", parts.join(",")))
}

fn floored(from: u64, head: u64, floor: u64) -> u64 {
    if head >= floor { from.max(floor) } else { from }
}

pub fn records_from(floor: u64, head: u64) -> u64 {
    floored(0, head, floor)
}

fn unanswered(f: &Fault) -> bool {
    matches!(f, Fault::Transport(_) | Fault::Usage(_) | Fault::Unread(_)) || f.detail().starts_with("malformed ")
}

fn filter_value(rest: &str) -> R<Value> {
    let text = format!("{{\"fromBlock\":null,\"toBlock\":null{rest}}}");
    wire::parse(text.as_bytes()).and_then(|w| wire::to_core(&w)).ok_or_else(|| Fault::Usage(format!("一问的参数读不成值:{text}")))
}

fn log_filter(rest: &str) -> R<LogFilter> {
    let v = filter_value(rest)?;
    let bytes = |x: &Value, n: usize| -> R<Vec<u8>> {
        let s = x.as_str().ok_or_else(|| Fault::Usage(format!("过滤里该是一串十六进制:{x:?}")))?;
        let b = seam::bytes_of("过滤", s)?;
        if b.len() != n {
            return Err(Fault::Usage(format!("过滤里 {s} 该恰 {n} 字节")));
        }
        Ok(b)
    };
    let address = |x: &Value| -> R<[u8; 20]> { bytes(x, 20).map(|b| b.try_into().unwrap_or([0u8; 20])) };
    let topic = |x: &Value| -> R<[u8; 32]> { bytes(x, 32).map(|b| b.try_into().unwrap_or([0u8; 32])) };
    let addresses = match v.member("address") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Arr(xs)) => xs.iter().map(address).collect::<R<_>>()?,
        Some(x) => vec![address(x)?],
    };
    let topics = match v.member("topics") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Arr(ps)) => ps
            .iter()
            .map(|p| match p {
                Value::Null => Ok(Topic::Any),
                Value::Arr(xs) if xs.is_empty() => Ok(Topic::Any),
                Value::Arr(xs) => xs.iter().map(topic).collect::<R<Vec<_>>>().map(Topic::AnyOf),
                x => topic(x).map(Topic::One),
            })
            .collect::<R<_>>()?,
        Some(x) => return Err(Fault::Usage(format!("过滤的 topics 该是一列:{x:?}"))),
    };
    Ok(LogFilter { addresses, topics })
}

fn refused_of(node: &NodeAt, refused: &Refusal, index_left: &[(NodeAt, String)]) -> (String, Option<Fault>) {
    let failed = |f: Fault| (format!("{UNANSWERED}{}:{}", f.name(), f.detail()), Some(f));
    let trouble = match &refused.asked {
        LogsAsked::OverAsks { .. } => return failed(Fault::OverAsks(format!("{node} {}", refused.detail()))),
        LogsAsked::NoAddress => {
            let said: Vec<String> = index_left.iter().map(|(n, w)| format!("{n} {w}")).collect();
            let said = if said.is_empty() { refused.detail() } else { said.join(";") };
            return failed(Fault::LogIndex(format!("日志索引读不成,不带合约地址的日志未向公共节点读取:{said}")));
        }
        LogsAsked::NotLogs => return failed(Fault::Endpoint(format!("malformed {node} 取日志答的不是一张日志表:{}", refused.detail()))),
        LogsAsked::Declined { said, .. } => Raw::Node(said.clone()),
        LogsAsked::Broke { broke, .. } => Raw::Transport(broke.clone()),
    };
    let limited = zikaron_webread::patience::class_of(&trouble) == zikaron_webread::patience::Class::RateLimited;
    let f = crate::fault::of_trouble(node, trouble);
    if limited || unanswered(&f) { failed(f) } else { (refused.detail(), None) }
}

fn logs_in(list: &[W]) -> Option<Vec<In>> {
    list.iter().map(|l| wire::to_core(l).map(|v| in_of(&v))).collect()
}

fn agreed_logs(table: &Table, filter: LogFilter, from: u64, to: u64) -> R<(Vec<In>, Reading)> {
    let question = || Question::Logs { filter: filter.clone(), from, to };
    let mut o = ask(table, question(), FIRST)?;
    let split = |o: &Outcome| matches!(&o.told, Ok(Told::Logs { read, .. }) if read.answered > 1 && !read.agreed);
    let unheard = |o: &Outcome| matches!(&o.told, Ok(Told::Logs { each, .. }) if each.iter().any(|(_, s)| matches!(s, LogsSaid::Unwaited)));
    if split(&o) && unheard(&o) {
        o = ask(table, question(), Look { nth: 1, after_ms: 0, anew: false })?;
    }
    let (got, each) = match &o.told {
        Ok(Told::Logs { read, each }) => (read, each),
        Ok(_) => return Err(Fault::Unread("logs".into())),
        Err(t) => return Err(fault_of(table, t)),
    };
    let missed: Vec<(NodeAt, String)> = o.index_missed.iter().map(|m| (NodeAt::new(m.node.clone()), m.evidence())).collect();
    let row = |i: &usize| NodeAt::new(table.list.get(*i).map(String::as_str).unwrap_or_default());
    let left: Vec<(NodeAt, String, Option<Fault>)> = each
        .iter()
        .filter_map(|(i, s)| match s {
            LogsSaid::Refused(r) => {
                let (why, f) = refused_of(&row(i), r, &missed);
                Some((row(i), why, f))
            }
            _ => None,
        })
        .collect();
    let list = || logs_in(&got.logs).ok_or_else(|| Fault::Endpoint("malformed 取日志答的日志读不进值域".into()));
    match got.answered {
        0 => {
            let failed: Vec<(NodeAt, Fault)> = left.iter().filter_map(|(n, _, f)| f.clone().map(|f| (n.clone(), f))).collect();
            if failed.len() == left.len() {
                return Err(none_answered(failed.into_iter().chain(missed.into_iter().map(|(n, w)| (n, Fault::Endpoint(w)))).collect(), places_here(table)));
            }
            let why: Vec<String> = left.iter().map(|(e, w, _)| format!("{e}:{w}")).chain(missed.iter().map(|(e, w)| format!("{e}:{w}"))).collect();
            Err(Fault::Endpoint(format!("left 取日志每一家都出列了:{}", why.join(";"))))
        }
        n if got.agreed => {
            let list = list()?;
            Ok((list.clone(), Reading { value: In::Arr(list), agreement: agreement_of(n), endpoints: n, left: missed }))
        }
        1 => {
            let list = list()?;
            Ok((list.clone(), Reading { value: In::Arr(list), agreement: agreement_of(1), endpoints: 1, left: left.into_iter().map(|(n, w, _)| (n, w)).chain(missed).collect() }))
        }
        _ => {
            let said: Vec<String> = each.iter().filter_map(|(i, s)| if let LogsSaid::Read(n) = s { Some(format!("{} {n} 条", row(i))) } else { None }).collect();
            Err(Fault::Disagree(format!("取日志 各家说法不一:{}", said.join("、"))))
        }
    }
}

fn logs_over(table: &Table, rest: &str, from: u64, to: seam::Upto, first: u64) -> R<(Vec<In>, Reading)> {
    let hi = match to {
        seam::Upto::Block(n) => n,
        seam::Upto::Latest => head(table)?,
    };
    let lo = floored(from, hi, first);
    if lo > hi {
        return Ok((Vec::new(), reading(In::Arr(Vec::new()), table_places(table))));
    }
    agreed_logs(table, log_filter(rest)?, lo, hi)
}

pub fn proven_transaction<T: Transport>(_t: &T, table: &Table, _chain: u64, hash: &[u8; 32]) -> Option<In> {
    let params = Value::Arr(vec![Value::Str(seam::hex_of(hash))]);
    let o = ask(table, Question::Ask { method: seam::M_GET_TX.to_string(), params, how: HOW }, FIRST).ok()?;
    let proves = |w: &W| zikaron_webread::tx::read(w).is_ok_and(|tx| tx.hash == *hash && !tx.raw.is_empty());
    answers(&o, seam::M_GET_TX).find(|(_, w)| proves(w)).and_then(|(_, w)| wire::to_core(w)).map(|v| in_of(&v))
}

pub fn proved_time(_chain: u64, _block_hash: &[u8; 32], _number: u64) -> Option<u64> {
    None
}

pub fn proved_code(_chain: u64, _block_hash: &[u8; 32], _who: &[u8; 20], _number: u64) -> Option<bool> {
    None
}

pub fn held_alike(_table: &Table, _method: &str, _params: &[Out], _member: &str) -> Option<String> {
    None
}

pub fn height<T: Transport>(_t: &T, table: &Table) -> R<(u64, Reading)> {
    let h = head(table)?;
    Ok((h, reading(In::Str(seam::quantity(h)), places_here(table))))
}

pub fn transaction<T: Transport>(t: &T, table: &Table, hash: &str) -> R<(In, Reading)> {
    let r = read_agreed(t, table, seam::M_GET_TX, vec![Out::S(hash.to_string())])?;
    Ok((r.value.clone(), r))
}
