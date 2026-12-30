use super::ops::{self, CaseRef, Done, Sending};
use eravon_casepost::hidden::{Of, Pairs};
use eravon_casepost::letter::{self, Line, Type};
use eravon_casepost::post::{self, Book, Delivery, Stored};
use eravon_literals::json::Out;
use eravon_orders::shipto::{self, Kept};
use eravon_shipto::Sent;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Here {
    pub id: String,
    pub at: u64,
    pub sent: Sent,
}

#[derive(Clone, Debug, Default)]
pub struct Ships {
    rows: Vec<Here>,
    last: Option<String>,
}

fn spoken(e: &Stored) -> Option<Sent> {
    (e.line == Line::Group && letter::read(&e.letter).is_some_and(|l| l.kind == Type::Note)).then(|| eravon_shipto::read(&e.letter.content)).flatten()
}

impl Ships {
    pub fn any(book: &Book) -> bool {
        book.entries.iter().any(|e| spoken(e).is_some())
    }

    pub fn of(book: &Book, buyer: &dyn Fn(&Stored) -> bool) -> Ships {
        let rows: Vec<Here> = book.entries.iter().filter(|e| buyer(e)).filter_map(|e| Some(Here { id: e.letter.id_hex(), at: e.letter.created_at, sent: spoken(e)? })).collect();
        let last = eravon_shipto::latest(rows.iter().map(|h| (h.at, h.id.clone())));
        Ships { rows, last }
    }

    pub fn get(&self, id: &str) -> Option<&Here> {
        self.rows.iter().find(|h| h.id == id)
    }

    pub fn last(&self) -> Option<&Here> {
        self.last.as_deref().and_then(|id| self.get(id))
    }

    pub fn out(&self, id: &str) -> Option<Out> {
        let h = self.get(id)?;
        let s = |x: &str| Out::S(x.to_string());
        let rows = crate::house::shipto::rows(&h.sent).into_iter().map(|(f, label, value)| Out::O(vec![("field", s(f.word())), ("label", Out::S(label)), ("value", Out::S(value))])).collect();
        Some(Out::O(vec![("country", s(&h.sent.country)), ("current", Out::B(self.last.as_deref() == Some(id))), ("formatted", Out::S(h.sent.block())), ("rows", Out::A(rows))]))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Told {
    pub pairs: Pairs,
    pub ships: Ships,
}

impl std::ops::Deref for Told {
    type Target = Pairs;

    fn deref(&self) -> &Pairs {
        &self.pairs
    }
}

fn no((n, d): (String, String)) -> String {
    ops::no(&n, d)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letter {
    pub label: String,
    pub text: String,
    pub replaces: Option<Here>,
}

pub fn letter_of(data: &str, me: &str, c: &CaseRef, label: &str) -> Done<Letter> {
    let book = shipto::book(data, me).map_err(no)?;
    let k = book.found(label).map_err(no)?;
    let replaces = last_sent(data, me, c)?;
    Ok(Letter { label: k.address.label.clone(), text: crate::house::shipto::text(&k.address, replaces.is_some()), replaces })
}

pub fn last_sent(data: &str, me: &str, c: &CaseRef) -> Done<Option<Here>> {
    let b = ops::book_of(data, me, c)?;
    Ok(super::hidden::pairs(data, me, &b).ships.last().cloned())
}

type Read = (String, u64, Option<String>);

static READ: std::sync::Mutex<Option<Read>> = std::sync::Mutex::new(None);

pub fn forget() {
    *READ.lock().unwrap_or_else(|e| e.into_inner()) = None;
    LOOKED.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

#[cfg(test)]
pub(crate) fn kept_in_memory() -> String {
    format!("{:?}{:?}", READ.lock().unwrap_or_else(|e| e.into_inner()), LOOKED.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn preview(data: &str, me: &str, args: &[(String, String)]) -> Option<String> {
    let arg = |k: &str| args.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let (instance, label) = (arg("instance"), arg("label"));
    let (key, now) = (format!("{data}|{me}|{instance}|{label}"), super::listen::generation());
    if let Some((_, _, t)) = READ.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(k, g, _)| *k == key && *g == now) {
        return t.clone();
    }
    let text = match super::case_known(data, me, eravon_store::vault::Seat::Buyer, &instance) {
        Ok(super::Found::Here(c)) => letter_of(data, me, &c, &label).map(|l| l.text),
        Ok(super::Found::NotYet) => shipto::book(data, me).map_err(no).and_then(|b| b.found(&label).map(|k| crate::house::shipto::text(&k.address, false)).map_err(no)),
        Err(e) => Err(e),
    }
    .unwrap_or_else(|e| e);
    *READ.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, now, Some(text.clone())));
    Some(text)
}

static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub struct Went {
    pub out: ops::Out,
    pub label: String,
    pub replaces: Option<String>,
}

pub fn enter(x: &Sending, c: &CaseRef, label: &str) -> Done<Went> {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    entered(x, c, letter_of(x.data, x.me, c, label)?)
}

pub fn enter_first(x: &Sending, c: &CaseRef, k: &Kept) -> Done<Option<Went>> {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    if last_sent(x.data, x.me, c)?.is_some() {
        return Ok(None);
    }
    entered(x, c, Letter { label: k.address.label.clone(), text: crate::house::shipto::text(&k.address, false), replaces: None }).map(Some)
}

fn entered(x: &Sending, c: &CaseRef, l: Letter) -> Done<Went> {
    let out = ops::enter(x, c, "all", &l.text, None, super::hidden::Hiding::As(Of::Address))?;
    Ok(Went { out, label: l.label, replaces: l.replaces.map(|h| h.id) })
}

pub fn went_out(o: Out, label: &str, replaces: Option<&str>) -> Out {
    let Out::O(mut m) = o else { return o };
    m.push(("label", Out::S(label.to_string())));
    m.push(("replaces", replaces.map_or(Out::Null, |r| Out::S(r.to_string()))));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub fn quote(a: &super::page::Ask, c: &CaseRef, label: &str) -> Done<Out> {
    a.pulled(Some(c));
    let l = letter_of(&a.data, &a.me, c, label)?;
    let f = match super::facts::case_since(&a.data, &a.me, &c.case, super::facts::stamp(), true) {
        eravon_casepost::host::Known::Is(f) => f,
        eravon_casepost::host::Known::No(s) => return Err(ops::said(s)),
        eravon_casepost::host::Known::NotYet => return Err(ops::no(ops::E_CHAIN_UNREAD, &c.case.venue)),
    };
    let m = f.members().map_err(ops::said)?;
    let states = super::page::member_states(a, &m);
    let s = |x: &str| Out::S(x.to_string());
    let mut to = Vec::new();
    for x in m.parties.iter().chain(m.judges.iter()).filter(|x| !x.address.eq_ignore_ascii_case(&a.me)) {
        let seat = ops::role_word(&m, &x.address);
        let state = states.iter().find(|(k, _)| *k == x.address).map(|(_, v)| v.clone()).unwrap_or_default();
        to.push(Out::O(vec![("address", s(&x.address)), ("reads", Out::B(seat != "judge")), ("seat", Out::S(seat)), ("state", Out::S(state))]));
    }
    let why = ops::may_enter(&a.sending(), c, "all", &l.text, Of::Address, f).err().map(|e| e.split_once(": ").map_or(e.as_str(), |(n, _)| n).to_string());
    let quote = Out::O(vec![("ok", Out::B(true)), ("quote", Out::B(true)), ("sendable", Out::B(why.is_none())), ("text", Out::S(l.text)), ("to", Out::A(to)), ("why", why.map_or(Out::Null, Out::S))]);
    Ok(went_out(quote, &l.label, l.replaces.as_ref().map(|h| h.id.as_str())))
}

pub fn to_seller(data: &str, me: &str, c: &CaseRef, id: &str) -> Option<Delivery> {
    ops::book_of(data, me, c).ok()?.told(id).into_iter().find(|d| d.seat == "seller")
}

pub fn ended(state: &str) -> bool {
    !matches!(state, post::SENDING | post::WAITING)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub ship: Option<eravon_cli::deskops::buyerpage::Ship>,
    pub accepted: bool,
    pub phase: Option<u64>,
    pub auto: bool,
    pub label: Option<String>,
    pub on: bool,
    pub sent: Option<(String, u64, Option<String>)>,
}

fn look(data: &str, me: &str, record: (&str, &str), instance: &str) -> Seen {
    let book = shipto::book(data, me).unwrap_or_default();
    let f = super::facts::load_case(data, me, None, instance);
    let sent = match super::case_known(data, me, eravon_store::vault::Seat::Buyer, instance) {
        Ok(super::Found::Here(c)) => last_sent(data, me, &c).ok().flatten().map(|h| {
            let told = to_seller(data, me, &c, &h.id).map(|d| d.state);
            (h.id, h.at, told)
        }),
        _ => None,
    };
    Seen {
        ship: eravon_cli::deskops::buyerpage::ship_of(data, record.0, record.1),
        accepted: f.as_ref().is_some_and(super::facts::CaseFacts::judge_accepted),
        phase: f.as_ref().map(|f| f.phase),
        auto: book.auto,
        label: crate::house::shipto::default_label(&book),
        on: ops::set_of(data).is_some_and(|s| s.on),
        sent,
    }
}

type Looked = (String, u64, Seen);

static LOOKED: std::sync::Mutex<Vec<Looked>> = std::sync::Mutex::new(Vec::new());

pub fn seen(data: &str, me: &str, record: (&str, &str), instance: &str) -> Seen {
    let (key, now) = (format!("{data}|{me}|{instance}|{}", record.1), super::listen::generation());
    if let Some((_, _, s)) = LOOKED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, g, _)| *k == key && *g == now) {
        return s.clone();
    }
    let s = look(data, me, record, instance);
    let mut l = LOOKED.lock().unwrap_or_else(|e| e.into_inner());
    l.retain(|(k, g, _)| *g == now && *k != key);
    l.push((key, now, s.clone()));
    s
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    No,
    Book,
    Send,
    Messages,
}

impl Go {
    pub fn word(self) -> &'static str {
        match self {
            Go::No => "",
            Go::Book => "book",
            Go::Send => "send",
            Go::Messages => "messages",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Later,
    Auto,
    Hold,
    NotSent,
    Sending,
    Sent,
    Elsewhere,
    Failed,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Later => "later",
            State::Auto => "auto",
            State::Hold => "hold",
            State::NotSent => "notSent",
            State::Sending => "sending",
            State::Sent => "sent",
            State::Elsewhere => "elsewhere",
            State::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stand {
    pub state: State,
    pub go: Go,
    pub asked: bool,
    pub will: bool,
    pub label: String,
    pub at: u64,
    pub id: String,
}

pub fn stand_of(s: &Seen, held: Option<&str>, over: bool) -> Option<Stand> {
    let asked = s.ship.is_some_and(|x| x.wanted);
    let row = |state, go| Stand { state, go, asked, will: false, label: String::new(), at: 0, id: String::new() };
    if let Some((id, at, state)) = &s.sent {
        let (st, go) = match state.as_deref() {
            None => (State::Elsewhere, Go::Send),
            Some(post::DELIVERED | post::RECEIVED) => (State::Sent, Go::Send),
            Some(post::SENDING) => (State::Sending, Go::Send),
            Some(_) => (State::Failed, Go::Messages),
        };
        return Some(Stand { at: *at, id: id.clone(), ..row(st, go) });
    }
    if over || s.ship.is_some_and(|x| !x.wanted) || s.phase.is_some_and(|p| p > eravon_deliver::deliver::FUNDED) {
        return None;
    }
    let auto = s.auto && s.ship.is_some_and(|x| x.auto);
    if !s.accepted {
        return Some(match s.label.as_ref().filter(|_| auto) {
            Some(l) => Stand { label: l.clone(), ..row(State::Auto, Go::Book) },
            None => row(State::Later, Go::No),
        });
    }
    let go = if s.on { Go::Send } else { Go::Messages };
    let may = auto && s.label.is_some() && s.on;
    Some(match held {
        Some(super::autoship::SELLER_NOT_SET_UP) if may => row(State::Hold, go),
        _ => Stand { will: may && held.is_none(), ..row(State::NotSent, go) },
    })
}

pub fn on_row(s: Seen, r: &eravon_orders::table::Row) -> Seen {
    use eravon_orders::status;
    match r.chain.as_ref().filter(|v| status::opened(Some(v))) {
        Some(v) => Seen { accepted: status::seat(v) == status::Seat::Accepted, phase: s.phase.max(Some(v.phase)), ..s },
        None => s,
    }
}

pub fn stand_now(data: &str, me: &str, r: &eravon_cli::deskops::buyerpage::BRow) -> Option<Stand> {
    stood(on_row(look(data, me, (&r.owner, &r.record), &r.row.instance), &r.row), data, me, r)
}

pub fn stand(data: &str, me: &str, r: &eravon_cli::deskops::buyerpage::BRow) -> Option<Stand> {
    stood(on_row(seen(data, me, (&r.owner, &r.record), &r.row.instance), &r.row), data, me, r)
}

fn stood(s: Seen, data: &str, me: &str, r: &eravon_cli::deskops::buyerpage::BRow) -> Option<Stand> {
    stand_of(&s, super::autoship::held(data, me, &r.row.instance).as_deref(), eravon_orders::table::done(&r.row))
}

pub fn no_ship(data: &str, me: &str, r: &eravon_cli::deskops::buyerpage::BRow) -> bool {
    seen(data, me, (&r.owner, &r.record), &r.row.instance).ship.is_some_and(|x| !x.wanted)
}
