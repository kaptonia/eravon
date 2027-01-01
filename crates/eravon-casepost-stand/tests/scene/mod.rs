#![allow(dead_code)]

#[path = "../../src/stand/mod.rs"]
pub mod stand;

use eravon_casepost::host::{Fact, Host, Keys, Known, Said, Set, Shelf, Store, Want};
use eravon_casepost::letter::Case;
use eravon_casepost::member::{self, Members, Reading, SeatRead};
use eravon_casepost::post::{self, CaseRef};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

pub const NOW: u64 = 1_765_000_000;
pub const BUYER: [u8; 32] = [0x81; 32];
pub const SELLER: [u8; 32] = [0x82; 32];
pub const JUDGE: [u8; 32] = [0x83; 32];
pub const JUDGE2: [u8; 32] = [0x84; 32];
pub const SELLER2: [u8; 32] = [0x85; 32];

pub type Rec = (Vec<(String, String)>, BTreeMap<String, Vec<u8>>);
pub type Hook = Box<dyn Fn(&Mem)>;

pub struct Mem {
    pub keys: stand::keys::Raw,
    pub me: String,
    pub formers: RefCell<Vec<[u8; 32]>>,
    pub set: RefCell<Set>,
    pub reading: RefCell<Reading>,
    pub current: RefCell<Option<String>>,
    pub fresh: Cell<bool>,
    pub unread: Cell<bool>,
    pub asked: RefCell<Vec<Want>>,
    pub kept: RefCell<BTreeMap<(String, String, String), Rec>>,
    pub clock: Cell<u64>,
    pub now: Cell<u64>,
    pub on_facts: RefCell<Option<Hook>>,
    pub opened: Cell<Option<u64>>,
}

pub fn shelf(s: Shelf) -> String {
    format!("{s:?}")
}

impl Store for Mem {
    fn fields(&self, owner: &str, s: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        Ok(self.kept.borrow().get(&(owner.to_string(), shelf(s), name.to_string())).map(|r| r.0.clone()))
    }
    fn part(&self, owner: &str, s: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        Ok(self.kept.borrow().get(&(owner.to_string(), shelf(s), name.to_string())).and_then(|r| r.1.get(part).cloned()))
    }
    fn put(&self, owner: &str, s: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        let mut k = self.kept.borrow_mut();
        let r = k.entry((owner.to_string(), shelf(s), name.to_string())).or_insert_with(|| (Vec::new(), BTreeMap::new()));
        r.0 = fields.to_vec();
        for (n, b) in parts {
            r.1.insert(n.clone(), b.clone());
        }
        Ok(())
    }
    fn names(&self, owner: &str, s: Shelf) -> Result<Vec<String>, Said> {
        Ok(self.kept.borrow().keys().filter(|(o, x, _)| o == owner && *x == shelf(s)).map(|(_, _, n)| n.clone()).collect())
    }
    fn delete(&self, owner: &str, s: Shelf, name: &str) -> Result<(), Said> {
        self.kept.borrow_mut().remove(&(owner.to_string(), shelf(s), name.to_string()));
        Ok(())
    }
}

impl Keys for Mem {
    fn address(&self, owner: &str) -> Result<String, Said> {
        self.keys.address(owner)
    }
    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        if let Some(k) = self.formers.borrow().iter().find(|k| stand::keys::address(k).eq_ignore_ascii_case(owner)) {
            return stand::keys::Raw(*k).derive(owner, info);
        }
        self.keys.derive(owner, info)
    }
    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        self.keys.sign(owner, text)
    }
}

impl Host for Mem {
    fn set(&self) -> Option<Set> {
        Some(self.set.borrow().clone())
    }
    fn widen(&self, set: &Set) -> Result<(), Said> {
        *self.set.borrow_mut() = set.clone();
        Ok(())
    }
    fn facts(&self, _owner: &str, case: &Case, _since: u64) -> Known<Fact<Members>> {
        let hook = self.on_facts.borrow_mut().take();
        if let Some(h) = hook {
            h(self);
        }
        if self.unread.get() {
            return Known::No((eravon_casepost::host::UNREAD.to_string(), "the node did not answer".to_string()));
        }
        if !self.fresh.get() {
            return Known::NotYet;
        }
        match (Reading { case: case.clone(), ..self.reading.borrow().clone() }).members() {
            Ok(m) => Known::Is(Fact { value: m, block: 1, read: u64::MAX }),
            Err(e) => Known::No(eravon_casepost::host::said(e)),
        }
    }
    fn current(&self, owner: &str, _chain: u64, _since: u64) -> Known<Fact<String>> {
        if !self.fresh.get() {
            return Known::NotYet;
        }
        Known::Is(Fact { value: self.current.borrow().clone().unwrap_or_else(|| owner.to_string()), block: 1, read: u64::MAX })
    }
    fn ask(&self, _owner: &str, want: &Want) {
        self.asked.borrow_mut().push(want.clone());
    }
    fn locals(&self) -> Vec<(String, String)> {
        vec![(self.me.clone(), "party".to_string())]
    }
    fn formers(&self, _owner: &str) -> Vec<String> {
        self.formers.borrow().iter().map(stand::keys::address).collect()
    }
    fn first_opened(&self, _owner: &str, _only: Option<&Case>) -> Option<u64> {
        self.opened.get()
    }
    fn title(&self, case: &Case) -> String {
        case.venue.clone()
    }
    fn now(&self) -> u64 {
        self.now.get()
    }
    fn stamp(&self) -> u64 {
        self.clock.set(self.clock.get() + 1);
        self.clock.get()
    }
}

pub fn sample() -> (Case, Reading) {
    let a = stand::keys::address;
    let case = Case::new(31337, "0x00000000000000000000000000000000000000ac", "0x11").expect("a case");
    let reading = Reading { case: case.clone(), roles: "buyer,seller".into(), parties: vec![a(&BUYER), a(&SELLER)], seats: vec![SeatRead { judge: a(&JUDGE), state: member::SEATED, accepted: 1 }], current: vec![] };
    (case, reading)
}

pub fn mem(k: [u8; 32], set: Set, reading: Reading) -> Mem {
    Mem {
        keys: stand::keys::Raw(k),
        me: stand::keys::address(&k),
        formers: RefCell::new(Vec::new()),
        set: RefCell::new(set),
        reading: RefCell::new(reading),
        current: RefCell::new(None),
        fresh: Cell::new(true),
        unread: Cell::new(false),
        asked: RefCell::new(Vec::new()),
        kept: RefCell::new(BTreeMap::new()),
        clock: Cell::new(NOW * 1000),
        now: Cell::new(NOW),
        on_facts: RefCell::new(None),
        opened: Cell::new(None),
    }
}

static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub struct Scene {
    pub st: stand::Running,
    pub case: Case,
    pub reading: Reading,
    pub _alone: std::sync::MutexGuard<'static, ()>,
}

impl Scene {
    pub fn new(knobs: stand::Knobs) -> Scene {
        let alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let st = stand::start(&knobs).expect("the local stand listens");
        eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![st.relay.clone()], inbox: vec![st.relay.clone()], files: vec![st.files.clone()] }));
        let (case, reading) = sample();
        Scene { st, case, reading, _alone: alone }
    }

    pub fn host(&self, k: [u8; 32]) -> Mem {
        mem(k, Set { on: true, inbox: vec![self.st.relay.clone()], files: vec![self.st.files.clone()] }, self.reading.clone())
    }

    pub fn cref(&self) -> CaseRef {
        CaseRef { case: self.case.clone(), title: self.case.venue.clone(), seat: "party".into() }
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        eravon_casepost::table::set_stations(None);
    }
}

pub fn ids(h: &Mem, c: &CaseRef) -> Vec<String> {
    post::book_of(h, &h.me, c).expect("the book").entries.iter().map(|e| e.letter.id_hex()).collect()
}

pub fn row_of(o: &post::Out, who: &Mem) -> post::Delivery {
    o.to.iter().find(|d| d.address.eq_ignore_ascii_case(&who.me)).cloned().unwrap_or_else(|| panic!("{} is one of the rows: {:?}", who.me, o.to))
}

pub fn forget_cards(h: &Mem) {
    let _g = post::guard();
    let mut m = post::mine_of(h, &h.me);
    m.cards.clear();
    post::save_mine(h, &h.me, &m).expect("the cards forgotten");
}

pub fn stations(sc: &Scene, directory: &str) {
    eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![directory.to_string()], inbox: vec![sc.st.relay.clone()], files: vec![sc.st.files.clone()] }));
}
