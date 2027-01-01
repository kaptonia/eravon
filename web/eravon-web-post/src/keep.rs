use crate::air::Stored;
use eravon_casepost::host::{Said, Shelf, Store};
use eravon_casepost::json::{self, Value};
use eravon_casepost::post::E_STORE;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub type Change = (String, Option<Vec<u8>>);

pub const PAPER: &str = "paper/";
pub const HEADS: [&str; 5] = ["post/", "outbox/", crate::ship::HEAD, crate::ship::ORDER_HEAD, PAPER];
const FIELDS: &str = "fields";
const BESIDE: char = '~';

pub trait Chest {
    fn shut(&self, name: &str, plain: &[u8]) -> Option<Vec<u8>>;
    fn open(&self, name: &str, shut: &[u8]) -> Option<Vec<u8>>;
}

type Held = BTreeMap<String, Rc<Vec<u8>>>;

struct Books {
    now: Held,
    stored: Held,
    moved: BTreeSet<String>,
    going: Option<Going>,
    marks: u64,
    settled: u64,
    lost: (u64, u64),
}

struct Going {
    upto: u64,
    held: Held,
}

pub struct Keep {
    chest: Box<dyn Chest>,
    books: RefCell<Books>,
    turn: RefCell<u64>,
    main: RefCell<String>,
}

fn head(shelf: Shelf) -> &'static str {
    match shelf {
        Shelf::Post => HEADS[0],
        Shelf::Outbox => HEADS[1],
    }
}

fn place(shelf: Shelf, name: &str, part: &str) -> String {
    format!("{}{name}/{part}", head(shelf))
}

fn fields_of(b: &[u8]) -> Option<Vec<(String, String)>> {
    json::parse(b)?.arr()?.iter().map(|p| Some((p.arr()?.first()?.str()?.to_string(), p.arr()?.get(1)?.str()?.to_string()))).collect()
}

impl Keep {
    pub fn of<'a>(kept: impl Iterator<Item = (&'a str, &'a [u8])>, chest: Box<dyn Chest>) -> Keep {
        let now: Held = kept.filter(|(k, _)| HEADS.iter().any(|h| k.starts_with(h))).filter_map(|(k, b)| Some((k.to_string(), Rc::new(chest.open(k, b)?)))).collect();
        Keep { chest, books: RefCell::new(Books { stored: now.clone(), now, moved: BTreeSet::new(), going: None, marks: 0, settled: 0, lost: (0, 0) }), turn: RefCell::new(0), main: RefCell::default() }
    }

    pub fn belongs_to(&self, main: &str) {
        *self.main.borrow_mut() = main.to_ascii_lowercase();
    }

    fn of_owner(&self, owner: &str) -> String {
        let (o, main) = (owner.to_ascii_lowercase(), self.main.borrow());
        if main.is_empty() || o == *main { String::new() } else { format!("{o}{BESIDE}") }
    }

    fn place(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> String {
        place(shelf, &format!("{}{name}", self.of_owner(owner)), part)
    }

    pub fn copies(&self, from: &str, to: &str, shelf: Shelf, name: &str) {
        let (old, new) = (self.place(from, shelf, name, ""), self.place(to, shelf, name, ""));
        let all: Vec<Change> = self.books.borrow().now.iter().filter_map(|(k, v)| Some((format!("{new}{}", k.strip_prefix(&old)?), Some(v.to_vec())))).collect();
        self.moved(all);
    }

    pub fn get(&self, key: &str) -> Option<Rc<Vec<u8>>> {
        self.books.borrow().now.get(key).cloned()
    }

    pub fn under(&self, head: &str) -> Vec<String> {
        self.books.borrow().now.keys().filter_map(|k| k.strip_prefix(head)).map(str::to_string).collect()
    }

    pub fn set(&self, changes: Vec<Change>) {
        self.moved(changes);
    }

    pub fn turn(&self) -> u64 {
        *self.turn.borrow()
    }

    fn moved(&self, keys: Vec<Change>) {
        if keys.is_empty() {
            return;
        }
        let mut b = self.books.borrow_mut();
        for (k, v) in keys {
            match v {
                Some(v) => b.now.insert(k.clone(), Rc::new(v)),
                None => b.now.remove(&k),
            };
            b.moved.insert(k);
        }
        b.marks += 1;
        *self.turn.borrow_mut() += 1;
    }

    pub fn going_out(&self) -> Option<Vec<Change>> {
        let mut b = self.books.borrow_mut();
        if b.going.is_some() || b.moved.is_empty() {
            return None;
        }
        let keys = std::mem::take(&mut b.moved);
        let mut out = Vec::new();
        for k in keys {
            let v = match b.now.get(&k) {
                None => None,
                Some(plain) => match self.chest.shut(&k, plain) {
                    Some(s) => Some(s),
                    None => {
                        self.gone(&mut b);
                        return None;
                    }
                },
            };
            out.push((k, v));
        }
        b.going = Some(Going { upto: b.marks, held: b.now.clone() });
        Some(out)
    }

    fn gone(&self, b: &mut Books) {
        b.now = b.stored.clone();
        b.moved.clear();
        b.going = None;
        b.lost = (b.settled, b.marks);
        b.settled = b.marks;
        *self.turn.borrow_mut() += 1;
    }

    pub fn landed(&self, took: bool) {
        let mut b = self.books.borrow_mut();
        let Some(g) = b.going.take() else { return };
        if !took {
            self.gone(&mut b);
            return;
        }
        b.stored = g.held;
        b.settled = g.upto;
    }
}

impl Stored for Keep {
    fn mark(&self) -> u64 {
        self.books.borrow().marks
    }

    fn settled(&self, mark: u64) -> Option<bool> {
        let b = self.books.borrow();
        if b.lost.0 < mark && mark <= b.lost.1 {
            return Some(false);
        }
        (b.settled >= mark).then_some(true)
    }
}

impl Store for Keep {
    fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        match self.books.borrow().now.get(&self.place(owner, shelf, name, FIELDS)) {
            None => Ok(None),
            Some(b) => fields_of(b).map(Some).ok_or_else(|| (E_STORE.to_string(), format!("{name} does not read"))),
        }
    }

    fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        Ok(self.books.borrow().now.get(&self.place(owner, shelf, name, part)).map(|b| b.as_ref().clone()))
    }

    fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        let f = Value::Arr(fields.iter().map(|(k, v)| Value::Arr(vec![Value::s(k), Value::s(v)])).collect());
        let all = std::iter::once((FIELDS, json::wire(&f).into_bytes())).chain(parts.iter().map(|(k, b)| (k.as_str(), b.clone())));
        let changed = {
            let b = self.books.borrow();
            all.map(|(k, v)| (self.place(owner, shelf, name, k), Some(v))).filter(|(k, v)| b.now.get(k).map(|x| x.as_slice()) != v.as_deref()).collect()
        };
        self.moved(changed);
        Ok(())
    }

    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
        let (b, own) = (self.books.borrow(), self.of_owner(owner));
        Ok(b.now.keys().filter_map(|k| k.strip_prefix(head(shelf))?.strip_suffix(FIELDS)?.strip_suffix('/')?.strip_prefix(&own)).filter(|n| !n.contains(BESIDE)).map(str::to_string).collect())
    }

    fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said> {
        let under = self.place(owner, shelf, name, "");
        let keys = self.books.borrow().now.keys().filter(|k| k.starts_with(&under)).map(|k| (k.clone(), None)).collect();
        self.moved(keys);
        Ok(())
    }
}
