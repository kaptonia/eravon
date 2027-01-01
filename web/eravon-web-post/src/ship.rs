use crate::air::Air;
use crate::desk::House;
use eravon_casepost::hidden::{Before, Hide, Of};
use eravon_casepost::host::{Host, Said};
use eravon_casepost::json::{self, Value};
use eravon_casepost::letter::{self, Line, Type};
use eravon_casepost::post::{self, CaseRef, Entry, Out};
use eravon_casepost::wire::Wire as _;
use eravon_shipto::auto;
use eravon_shipto::book::{Book, Kept, Why, E_NOT_IN};
use eravon_shipto::{Address, Field, Label, Sent, Tongue, Words};

pub const HEAD: &str = "ship/";
pub const ORDER_HEAD: &str = "order-ship/";
const AUTO: &str = "ship/auto";
const FUNDED: u64 = 1;

pub trait Says {
    fn tongue(&self) -> Tongue;
    fn label(&self, l: Label) -> String;
    fn head(&self, again: bool) -> String;
    fn before(&self, of: Of) -> Before;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bought {
    pub at: CaseRef,
    pub seller: String,
    pub buyer: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub asked: bool,
    pub auto: bool,
    pub letter: Option<String>,
}

fn flag(v: &Value, k: &str) -> bool {
    v.member(k).and_then(Value::bool).unwrap_or(false)
}

fn of_bytes(b: Option<std::rc::Rc<Vec<u8>>>) -> Option<Value> {
    json::parse(&b?)
}

fn kept_of(id: &str, v: &Value, me: &str) -> Option<Kept> {
    let text = |k: &str| v.member(k).and_then(Value::str).unwrap_or_default().to_string();
    let mut a = Address { dial: text("dial"), ..Address::default() };
    for f in Field::ALL {
        *a.slot(f) = text(f.word());
    }
    Some(Kept { id: id.to_string(), owner: me.to_string(), address: a, default: flag(v, "default"), nth: v.member("nth")?.u64()? })
}

fn bytes_of(a: &Address, default: bool, nth: u64) -> Vec<u8> {
    let mut m: Vec<(String, Value)> = Field::ALL.into_iter().filter(|f| !a.get(*f).is_empty()).map(|f| (f.word().to_string(), Value::s(a.get(f)))).collect();
    m.push(("dial".into(), Value::s(&a.dial)));
    m.push(("default".into(), Value::Bool(default)));
    m.push(("nth".into(), Value::n(nth)));
    json::wire(&Value::Obj(m)).into_bytes()
}

pub fn marks_bytes(m: &Marks) -> Vec<u8> {
    json::wire(&Value::Obj(vec![("asked".into(), Value::Bool(m.asked)), ("auto".into(), Value::Bool(m.auto)), ("letter".into(), m.letter.as_deref().map_or(Value::Null, Value::s))])).into_bytes()
}

impl House {
    pub fn ship_book(&self) -> Book {
        let mut rows: Vec<Kept> = self.keep.under(HEAD).into_iter().filter(|id| id != "auto").filter_map(|id| kept_of(&id, &of_bytes(self.keep.get(&format!("{HEAD}{id}")))?, &self.me)).collect();
        rows.sort_by(|a, b| (a.nth, &a.id).cmp(&(b.nth, &b.id)));
        if !rows.iter().any(|k| k.default) {
            rows.iter_mut().take(1).for_each(|k| k.default = true);
        }
        Book { rows, auto: of_bytes(self.keep.get(AUTO)).is_some_and(|v| flag(&v, "auto")) }
    }

    fn alone_by_default(&self, b: &Book, own: &str, changes: &mut Vec<crate::Change>) {
        for k in b.rows.iter().filter(|k| k.default && k.id != own) {
            changes.push((format!("{HEAD}{}", k.id), Some(bytes_of(&k.address, false, k.nth))));
        }
    }

    pub fn ship_add(&self, id: &str, a: Address, default: bool) -> Result<String, Why> {
        let b = self.ship_book();
        let a = b.fit(a, None)?;
        let default = default || b.rows.is_empty();
        let mut changes = vec![(format!("{HEAD}{id}"), Some(bytes_of(&a, default, b.next_nth())))];
        if default {
            self.alone_by_default(&b, id, &mut changes);
        }
        self.keep.set(changes);
        self.poke();
        Ok(a.label)
    }

    pub fn ship_edit(&self, label: &str, a: Address, default: bool) -> Result<String, Why> {
        let b = self.ship_book();
        let k = b.found(label)?;
        let a = b.fit(a, Some(&k.id))?;
        let default = default || k.default;
        let mut changes = vec![(format!("{HEAD}{}", k.id), Some(bytes_of(&a, default, k.nth)))];
        if default {
            self.alone_by_default(&b, &k.id, &mut changes);
        }
        self.keep.set(changes);
        self.poke();
        Ok(a.label)
    }

    pub fn ship_remove(&self, label: &str) -> Result<(), Why> {
        let b = self.ship_book();
        self.keep.set(vec![(format!("{HEAD}{}", b.found(label)?.id), None)]);
        self.poke();
        Ok(())
    }

    pub fn ship_auto(&self, on: bool) {
        self.keep.set(vec![(AUTO.to_string(), Some(json::wire(&Value::Obj(vec![("auto".into(), Value::Bool(on))])).into_bytes()))]);
        self.poke();
    }

    pub fn ship_marks(&self, case: &letter::Case) -> Option<Marks> {
        let v = of_bytes(self.keep.get(&format!("{ORDER_HEAD}{}", case.case_id)))?;
        Some(Marks { asked: flag(&v, "asked"), auto: flag(&v, "auto"), letter: v.member("letter").and_then(Value::str).map(str::to_string) })
    }

    pub fn ship_text(&self, a: &Address, again: bool) -> String {
        let says = self.says();
        eravon_shipto::write(a, &Words { tongue: says.tongue(), head: says.head(again), label: &|l| says.label(l) }, again)
    }

    pub fn ship_last(&self, c: &CaseRef) -> Result<Option<(String, Sent)>, Said> {
        let b = post::book_of(self, &self.who(&c.case.venue), c)?;
        let mine: Vec<(u64, String, Sent)> = b.entries.iter().filter(|e| e.mine && e.line == Line::Group && letter::read(&e.letter).is_some_and(|l| l.kind == Type::Note)).filter_map(|e| Some((e.letter.created_at, e.letter.id_hex(), eravon_shipto::read(&e.letter.content)?))).collect();
        let last = eravon_shipto::latest(mine.iter().map(|(at, id, _)| (*at, id.clone())));
        Ok(mine.into_iter().find(|(_, id, _)| Some(id) == last.as_ref()).map(|(_, id, s)| (id, s)))
    }

    pub fn ship_last_at(&self, c: &CaseRef) -> Option<u64> {
        let (id, _) = self.ship_last(c).ok()??;
        post::book_of(self, &self.who(&c.case.venue), c).ok()?.entry(&id).map(|e| e.letter.created_at)
    }

    pub fn ship_enter(&self, c: &CaseRef, k: &Kept) -> Result<Out, Said> {
        let again = self.ship_last(c)?.is_some();
        self.ship_put(c, k, again)
    }

    fn ship_put(&self, c: &CaseRef, k: &Kept, again: bool) -> Result<Out, Said> {
        let e = Entry::note("all", &self.ship_text(&k.address, again), None).hidden(Some(Hide { of: Of::Address, before: self.says().before(Of::Address) }));
        post::enter(self, &self.who(&c.case.venue), c, e)
    }

    pub fn ship_state(&self, c: &CaseRef, id: &str) -> Option<post::Delivery> {
        post::book_of(self, &self.who(&c.case.venue), c).ok()?.told(id).into_iter().find(|d| d.seat == "seller")
    }
}

pub async fn send(air: Air, h: std::rc::Rc<House>, c: CaseRef, label: String) -> Result<Out, Said> {
    let b = h.ship_book();
    let k = b.named(&label).ok_or_else(|| (E_NOT_IN.to_string(), label.clone()))?;
    let out = h.ship_enter(&c, k)?;
    if !air.kept().await {
        return Err((post::E_STORE.to_string(), "the browser did not store it".to_string()));
    }
    h.poke();
    Ok(out)
}

pub async fn round(air: &Air, h: &House) {
    let book = h.ship_book();
    if !book.auto {
        return;
    }
    for x in h.bought() {
        let Some(m) = h.ship_marks(&x.at.case).filter(|m| m.asked && m.auto) else { continue };
        let _ = one(air, h, &book, &x, &m).await;
    }
}

pub fn waits(h: &House, x: &Bought) -> auto::Next {
    let (m, read) = (h.ship_marks(&x.at.case).unwrap_or_default(), h.case(&x.at.case));
    let sent = match h.ship_last(&x.at) {
        Ok(Some((id, _))) if Some(&id) == m.letter.as_ref() => auto::Sent::ByItself,
        Ok(Some(_)) => auto::Sent::ByHand,
        _ => auto::Sent::None,
    };
    auto::next(&auto::Look {
        over: read.as_ref().is_some_and(|c| c.phase > FUNDED),
        sent,
        accepted: read.as_ref().is_some_and(|c| c.members.judge_accepted()),
        address: h.ship_book().default_one().is_some(),
        set_up: h.set().is_some_and(|s| s.on),
    })
}

async fn one(air: &Air, h: &House, book: &Book, x: &Bought, m: &Marks) -> Option<()> {
    match waits(h, x) {
        auto::Next::FindSeller => {}
        auto::Next::CarryOn => {
            let id = m.letter.clone()?;
            let d = h.ship_state(&x.at, &id)?;
            if !d.done() && d.state != post::SENDING {
                post::resend_over(air, h, &h.who(&x.at.case.venue), &x.at, &id, Some(&d.address)).await.ok()?;
            }
            return None;
        }
        _ => return None,
    }
    let k = book.default_one()?;
    let mut dir = eravon_casepost::book::Round::directory(air, &post::directory(), h.now());
    let found = dir.find(&x.seller).await;
    dir.close();
    if auto::seller(found.word()).is_some() {
        return None;
    }
    post::pull_all_over(air, h, None).await.ok()?;
    if h.ship_last(&x.at).ok()?.is_some() {
        return None;
    }
    let out = h.ship_put(&x.at, k, false).ok()?;
    h.keep.set(vec![(format!("{ORDER_HEAD}{}", x.at.case.case_id), Some(marks_bytes(&Marks { letter: Some(out.id.clone()), ..m.clone() })))]);
    if !air.kept().await {
        return None;
    }
    h.poke();
    post::deliver_over(air, h, &h.who(&x.at.case.venue), &x.at, &out.id).await.ok()?;
    None
}
