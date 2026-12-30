use eravon_galeed::Value;
use eravon_store::record::{Kind, Record};
use eravon_store::seam::Box_;

use super::Fault;

pub const TEXT_MAX: usize = 8_000;
pub const FILES_MAX: usize = 10;
pub const FILE_MAX: u64 = 16 * 1024 * 1024;
pub const UNITS_MAX: usize = 10_000;

const SET: &str = "auto-";
const FILE: &str = "autofile-";
const SENT: &str = "autosent-";
const PART_CONTENT: &str = "content.json";
const PART_UNITS: &str = "units.json";
const PART_PLAN: &str = "plan.json";
const PART_BYTES: &str = "bytes";

mod field {
    pub const GROUP: &str = "group";
    pub const MODE: &str = "mode";
    pub const BEFORE: &str = "before";
    pub const CAP: &str = "cap";
    pub const STATE: &str = "state";
    pub const WHY: &str = "why";
    pub const TX: &str = "tx";
    pub const ORDER: &str = "order";
    pub const AT: &str = "at";
    pub const BY: &str = "by";
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Same,
    Each,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Off, Mode::Same, Mode::Each];

    pub const fn word(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Same => "same",
            Mode::Each => "each",
        }
    }

    pub fn of(w: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.word() == w)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub text: String,
    pub files: Vec<File>,
}

impl Content {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.files.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub what: Content,
    pub order: String,
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub group: String,
    pub mode: Mode,
    pub content: Content,
    pub units: Vec<Unit>,
    pub before: u64,
    pub skip: Vec<String>,
    pub gone: Vec<String>,
    pub ask: Vec<String>,
}

impl Settings {
    pub fn used(&self) -> u64 {
        self.units.iter().filter(|u| !u.order.is_empty()).count() as u64
    }

    pub fn left(&self) -> u64 {
        self.units.iter().filter(|u| u.order.is_empty()).count() as u64
    }


    pub fn cap(&self) -> Option<u64> {
        (self.mode == Mode::Each && !self.units.is_empty()).then(|| self.before + self.units.len() as u64)
    }

    pub fn ready(&self) -> bool {
        match self.mode {
            Mode::Off => false,
            Mode::Same => !self.content.is_empty(),
            Mode::Each => !self.units.is_empty(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Waiting,
    Out,
    Sending,
    Sent,
    Claimed,
    Closed,
}

impl State {
    pub const ALL: [State; 6] = [State::Waiting, State::Out, State::Sending, State::Sent, State::Claimed, State::Closed];

    pub const fn word(self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Out => "out",
            State::Sending => "sending",
            State::Sent => "sent",
            State::Claimed => "claimed",
            State::Closed => "closed",
        }
    }

    fn of(w: &str) -> State {
        State::ALL.into_iter().find(|s| s.word() == w).unwrap_or_default()
    }

    pub const fn over(self) -> bool {
        matches!(self, State::Claimed | State::Closed)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub file: Option<File>,
    pub after: Option<u64>,
    pub id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub order: String,
    pub group: String,
    pub state: State,
    pub why: String,
    pub tx: String,
    pub at: u64,
    pub by: u64,
    pub messages: Vec<Message>,
}

impl Plan {
    pub fn fixed(&self) -> bool {
        !self.messages.is_empty()
    }

    pub fn text(&self) -> String {
        self.messages.iter().find(|m| m.file.is_none()).map(|m| m.text.clone()).unwrap_or_default()
    }

    pub fn files(&self) -> Vec<File> {
        self.messages.iter().filter_map(|m| m.file.clone()).collect()
    }
}

fn id_of(prefix: &str, of: &str) -> String {
    let plain = format!("{prefix}{of}");
    if eravon_store::seam::need_name("", &plain).is_ok() { plain } else { format!("{prefix}h{}", &crate::refs::digest(of.as_bytes())[..40]) }
}

pub fn holds_bytes(id: &str) -> bool {
    id.starts_with(FILE)
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn int(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_int).unwrap_or(0)
}

fn obj(mut m: Vec<(&str, Value)>) -> Value {
    m.sort_by(|a, b| a.0.cmp(b.0));
    Value::Obj(m.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn file_value(f: &File) -> Value {
    obj(vec![("bytes", Value::Int(f.bytes)), ("name", Value::Str(f.name.clone())), ("sha256", Value::Str(f.sha256.clone()))])
}

fn file_of(v: &Value) -> File {
    File { name: text(v, "name"), sha256: text(v, "sha256"), bytes: int(v, "bytes") }
}

fn files_of(v: &Value) -> Vec<File> {
    v.get("files").and_then(Value::as_arr).map(|a| a.iter().map(file_of).collect()).unwrap_or_default()
}

fn content_value(c: &Content, more: Vec<(&str, Value)>) -> Value {
    let mut m = vec![("files", Value::Arr(c.files.iter().map(file_value).collect())), ("text", Value::Str(c.text.clone()))];
    m.extend(more);
    obj(m)
}

fn names_of(v: Option<&Value>, k: &str) -> Vec<String> {
    v.and_then(|v| v.get(k)).and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

fn content_of(v: &Value) -> Content {
    Content { text: text(v, "text"), files: files_of(v) }
}

fn sealed(id: &str, v: &Value) -> Result<Vec<u8>, Fault> {
    eravon_galeed::canon::canonical(v).map_err(|t| Fault::Form(format!("{id}: {}", t.name())))
}

fn opened(id: &str, b: &[u8]) -> Result<Value, Fault> {
    eravon_galeed::canon::read_open(b).ok_or_else(|| Fault::Form(id.to_string()))
}

fn settings_of(r: &Record, content: Option<Vec<u8>>, units: Option<Vec<u8>>) -> Result<Settings, Fault> {
    let content = content.map(|b| opened(&r.id, &b)).transpose()?;
    let units = units.map(|b| opened(&r.id, &b)).transpose()?;
    Ok(Settings {
        group: r.field(field::GROUP).unwrap_or_default().to_string(),
        mode: r.field(field::MODE).and_then(Mode::of).unwrap_or_default(),
        content: content.as_ref().map(content_of).unwrap_or_default(),
        units: units.as_ref().and_then(|v| v.get("units")).and_then(Value::as_arr).map(|a| a.iter().map(|u| Unit { what: content_of(u), order: text(u, "order"), at: int(u, "at") }).collect()).unwrap_or_default(),
        before: r.field(field::BEFORE).and_then(|n| n.parse().ok()).unwrap_or(0),
        skip: names_of(content.as_ref(), "skip"),
        gone: names_of(content.as_ref(), "gone"),
        ask: names_of(content.as_ref(), "ask"),
    })
}

fn rows(data: &str, me: &str, prefix: &str) -> Result<Vec<(String, Record)>, Fault> {
    Ok(super::records(data, me)?.into_iter().filter(|(_, r)| r.kind == Kind::Payload && r.id.starts_with(prefix)).collect())
}

fn part(data: &str, owner: &str, id: &str, name: &str) -> Result<Option<Vec<u8>>, Fault> {
    let s = eravon_vault::store::open_read(data)?;
    match s.part(owner, Box_::Products, id, name) {
        Ok(b) => Ok(Some(b)),
        Err(eravon_store::fault::Fault::Missing(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn owned(data: &str, me: &str, id: &str) -> Result<Option<(String, Record)>, Fault> {
    let s = eravon_vault::store::open_read(data)?;
    for owner in eravon_vault::store::archive_of(data, me)? {
        match s.get(&owner, Box_::Products, id) {
            Ok(r) if r.kind == Kind::Payload => return Ok(Some((owner, r))),
            Ok(_) | Err(eravon_store::fault::Fault::Missing(_)) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(None)
}

fn whole(data: &str, owner: &str, r: &Record) -> Result<Settings, Fault> {
    settings_of(r, part(data, owner, &r.id, PART_CONTENT)?, part(data, owner, &r.id, PART_UNITS)?)
}

pub fn load(data: &str, me: &str, group: &str) -> Result<Settings, Fault> {
    match owned(data, me, &id_of(SET, group))? {
        Some((owner, r)) => whole(data, &owner, &r),
        None => Ok(Settings { group: group.to_string(), ..Settings::default() }),
    }
}

pub fn on(data: &str, me: &str) -> Result<Vec<Settings>, Fault> {
    rows(data, me, SET)?.iter().filter(|(_, r)| r.field(field::MODE).and_then(Mode::of).is_some_and(|m| m != Mode::Off)).map(|(owner, r)| whole(data, owner, r)).collect()
}

pub(super) fn cap_in(rows: &[Record], group: &str) -> Option<u64> {
    let id = id_of(SET, group);
    rows.iter().find(|r| r.kind == Kind::Payload && r.id == id)?.field(field::CAP)?.parse().ok()
}

pub fn cap_of(data: &str, me: &str, group: &str) -> Option<u64> {
    owned(data, me, &id_of(SET, group)).ok()??.1.field(field::CAP)?.parse().ok()
}

static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn change<E: From<Fault>>(data: &str, writer: &str, me: &str, now: u64, group: &str, f: impl FnOnce(&mut Settings) -> Result<(), E>) -> Result<Settings, E> {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let mut x = load(data, me, group)?;
    f(&mut x)?;
    save(data, writer, me, now, &x)?;
    Ok(x)
}

fn save(data: &str, writer: &str, me: &str, now: u64, x: &Settings) -> Result<(), Fault> {
    let id = id_of(SET, &x.group);
    let owner = owned(data, me, &id)?.map_or_else(|| me.to_string(), |(o, _)| o);
    let names = |a: &[String]| Value::Arr(a.iter().map(|s| Value::Str(s.clone())).collect());
    let lists = vec![("ask", names(&x.ask)), ("gone", names(&x.gone)), ("skip", names(&x.skip))];
    let units = obj(vec![("units", Value::Arr(x.units.iter().map(|u| content_value(&u.what, vec![("at", Value::Int(u.at)), ("order", Value::Str(u.order.clone()))])).collect()))]);
    let mut fields = vec![(field::GROUP.to_string(), x.group.clone()), (field::MODE.to_string(), x.mode.word().to_string()), (field::BEFORE.to_string(), x.before.to_string())];
    fields.extend(x.cap().map(|c| (field::CAP.to_string(), c.to_string())));
    let parts = [(PART_CONTENT.to_string(), sealed(&id, &content_value(&x.content, lists))?), (PART_UNITS.to_string(), sealed(&id, &units)?)];
    eravon_vault::store::open_write(data, writer, now)?.put(&owner, Kind::Payload, &id, &fields, &parts, now)?;
    Ok(())
}

pub fn keep_file(data: &str, writer: &str, me: &str, now: u64, name: &str, bytes: &[u8]) -> Result<File, Fault> {
    let sha256 = crate::refs::digest(bytes);
    let id = id_of(FILE, &sha256);
    if owned(data, me, &id)?.is_none() {
        eravon_vault::store::open_write(data, writer, now)?.put(me, Kind::Payload, &id, &[], &[(PART_BYTES.to_string(), bytes.to_vec())], now)?;
    }
    Ok(File { name: name.to_string(), sha256, bytes: bytes.len() as u64 })
}

pub fn bytes_of(data: &str, me: &str, f: &File) -> Result<Vec<u8>, Fault> {
    let id = id_of(FILE, &f.sha256);
    let (owner, _) = owned(data, me, &id)?.ok_or_else(|| Fault::Missing(f.name.clone()))?;
    let b = part(data, &owner, &id, PART_BYTES)?.ok_or_else(|| Fault::Missing(f.name.clone()))?;
    if crate::refs::digest(&b) != f.sha256 {
        return Err(Fault::Form(f.name.clone()));
    }
    Ok(b)
}

fn plan_of(r: &Record, b: Option<Vec<u8>>) -> Result<Plan, Fault> {
    let v = b.map(|b| opened(&r.id, &b)).transpose()?;
    let get = |k: &str| r.field(k).unwrap_or_default().to_string();
    Ok(Plan {
        order: get(field::ORDER),
        group: get(field::GROUP),
        state: State::of(&get(field::STATE)),
        why: get(field::WHY),
        tx: get(field::TX),
        at: get(field::AT).parse().unwrap_or(0),
        by: get(field::BY).parse().unwrap_or(0),
        messages: v
            .as_ref()
            .and_then(|v| v.get("messages"))
            .and_then(Value::as_arr)
            .map(|a| a.iter().map(|m| Message { text: text(m, "text"), file: files_of(m).into_iter().next(), after: m.get("after").and_then(Value::as_int), id: text(m, "id") }).collect())
            .unwrap_or_default(),
    })
}

pub fn plan(data: &str, me: &str, order: &str) -> Result<Option<Plan>, Fault> {
    let id = id_of(SENT, order);
    match owned(data, me, &id)? {
        Some((owner, r)) => plan_of(&r, part(data, &owner, &id, PART_PLAN)?).map(Some),
        None => Ok(None),
    }
}

pub fn plans(data: &str, me: &str) -> Result<Vec<Plan>, Fault> {
    rows(data, me, SENT)?.iter().map(|(_, r)| plan_of(r, None)).collect()
}

pub fn save_plan(data: &str, writer: &str, me: &str, now: u64, p: &Plan) -> Result<(), Fault> {
    let id = id_of(SENT, &p.order);
    let owner = owned(data, me, &id)?.map_or_else(|| me.to_string(), |(o, _)| o);
    let messages = p
        .messages
        .iter()
        .map(|m| {
            let mut more = vec![("id", Value::Str(m.id.clone()))];
            more.extend(m.after.map(|n| ("after", Value::Int(n))));
            content_value(&Content { text: m.text.clone(), files: m.file.iter().cloned().collect() }, more)
        })
        .collect();
    let f = |k: &str, v: String| (k.to_string(), v);
    let fields = [f(field::ORDER, p.order.clone()), f(field::GROUP, p.group.clone()), f(field::STATE, p.state.word().into()), f(field::WHY, p.why.clone()), f(field::TX, p.tx.clone()), f(field::AT, p.at.to_string()), f(field::BY, p.by.to_string())];
    let body = sealed(&id, &obj(vec![("messages", Value::Arr(messages))]))?;
    eravon_vault::store::open_write(data, writer, now)?.put(&owner, Kind::Payload, &id, &fields, &[(PART_PLAN.to_string(), body)], now)?;
    Ok(())
}

fn free(u: &Unit) -> bool {
    u.order.is_empty()
}


pub fn take(data: &str, writer: &str, me: &str, now: u64, group: &str, order: &str) -> Result<Option<Content>, Fault> {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let mut x = load(data, me, group)?;
    match x.mode {
        Mode::Off => Ok(None),
        Mode::Same => Ok(Some(x.content).filter(|c| !c.is_empty())),
        Mode::Each => {
            if let Some(u) = x.units.iter().find(|u| u.order == order) {
                return Ok(Some(u.what.clone()));
            }
            let Some(u) = x.units.iter_mut().find(|u| free(u)) else { return Ok(None) };
            (u.order, u.at) = (order.to_string(), now);
            let what = u.what.clone();
            save(data, writer, me, now, &x)?;
            Ok(Some(what))
        }
    }
}

pub fn messages_of(c: &Content) -> Vec<Message> {
    let text = (!c.text.trim().is_empty()).then(|| Message { text: c.text.clone(), ..Message::default() });
    text.into_iter().chain(c.files.iter().map(|f| Message { file: Some(f.clone()), ..Message::default() })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_790_000_000;

    fn seller() -> (String, String) {
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "主钥", Some("test test test test test test test test test test test junk"), NOW).expect("a vault");
        v.write(&data).expect("on disk");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("it opens");
        let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("the key").to_ascii_lowercase();
        let s = eravon_vault::store::open_write(&data, "t", NOW).expect("writable");
        s.init(&eravon_store::settings::Global::default()).expect("laid");
        s.init_identity(&me, NOW).expect("the identity");
        std::mem::forget(session);
        (data, me)
    }

    fn unit(t: &str) -> Unit {
        Unit { what: Content { text: t.into(), files: Vec::new() }, order: String::new(), at: 0 }
    }

    #[test]
    fn one_unit_goes_to_one_order_and_the_same_one_when_asked_again() {
        let (data, me) = seller();
        save(&data, "t", &me, NOW, &Settings { group: "g".into(), mode: Mode::Each, units: vec![unit("AAA"), unit("BBB")], before: 3, ..Settings::default() }).expect("kept");
        let ask = |o: &str| take(&data, "t", &me, NOW, "g", o).expect("read").map(|c| c.text);
        assert_eq!((ask("o1"), ask("o1"), ask("o2")), (Some("AAA".into()), Some("AAA".into()), Some("BBB".into())), "victim: two buyers handed the same code");
        assert_eq!(ask("o3"), None, "none is left, and none is taken back from an order");
        let x = load(&data, &me, "g").expect("read");
        assert_eq!((x.left(), x.used(), x.cap(), cap_of(&data, &me, "g")), (0, 2, Some(5), Some(5)));
    }

    #[test]
    fn units_added_while_orders_take_theirs_are_neither_lost_nor_given_twice() {
        let (data, me) = seller();
        let add = |k: usize| change::<Fault>(&data, "t", &me, NOW, "g", |x| {
            x.mode = Mode::Each;
            x.units.extend((0..4).map(|i| unit(&format!("U{k}-{i}"))));
            Ok(())
        });
        add(0).expect("the first ones");
        let got: Vec<String> = std::thread::scope(|s| {
            let takes: Vec<_> = (0..2).map(|t| {
                let (data, me) = (&data, &me);
                s.spawn(move || (0..6).filter_map(|i| take(data, "t", me, NOW, "g", &format!("o{t}-{i}")).expect("read").map(|c| c.text)).collect::<Vec<_>>())
            }).collect();
            for k in 1..5 {
                add(k).expect("more");
            }
            takes.into_iter().flat_map(|t| t.join().expect("it ends")).collect()
        });
        let mut one = got.clone();
        one.sort();
        one.dedup();
        assert_eq!(one.len(), got.len(), "victim: two buyers handed the same code: {got:?}");
        let x = load(&data, &me, "g").expect("read");
        assert_eq!((x.units.len(), x.used() as usize), (20, got.len()), "victim: a seller whose added codes vanished");
    }

    #[test]
    fn choosing_one_for_each_order_before_any_is_put_in_stops_nothing() {
        let x = Settings { mode: Mode::Each, before: 2, ..Settings::default() };
        assert_eq!((x.ready(), x.cap()), (false, None), "victim: a seller whose product went off sale by picking a mode");
        let y = Settings { units: vec![unit("A")], ..x };
        assert_eq!((y.ready(), y.cap()), (true, Some(3)));
    }

    #[test]
    fn a_plan_and_its_files_read_back_and_a_file_is_kept_once() {
        let (data, me) = seller();
        let f = keep_file(&data, "t", &me, NOW, "a.zip", b"bytes").expect("kept");
        assert_eq!(keep_file(&data, "t", &me, NOW, "b.zip", b"bytes").expect("kept").sha256, f.sha256);
        assert_eq!(bytes_of(&data, &me, &f).expect("read"), b"bytes");
        let mut p = Plan { order: "o1".into(), group: "g".into(), state: State::Sending, at: NOW, messages: messages_of(&Content { text: "谢谢".into(), files: vec![f] }), ..Plan::default() };
        p.messages[0].after = Some(4);
        p.messages[1].id = "ab".into();
        save_plan(&data, "t", &me, NOW, &p).expect("kept");
        assert_eq!(plan(&data, &me, "o1").expect("read"), Some(p));
        assert_eq!(plan(&data, &me, "o2").expect("read"), None);
        assert_eq!(load(&data, &me, "none").expect("read").mode, Mode::Off);
    }
}
