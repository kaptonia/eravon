use crate::safe::{opened, sealed, Lack};
use crate::say::{bool_of, maybe, num_of, obj, str_of, text};
use crate::shelf::Change;
use crate::web::Web;
use eravon_buyer::page::orders::Kept;
use eravon_buyer::page::{Held, Orders};
use eravon_link::pack::Pack;
use eravon_literals::json::{read_raw, write, Out};
use std::sync::Arc;

pub const WAY: &str = "order-way/";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Receipt {
    #[default]
    No,
    Held,
    Told,
    Copied,
}

impl Receipt {
    fn word(self) -> &'static str {
        match self {
            Receipt::No => "",
            Receipt::Held => "held",
            Receipt::Told => "told",
            Receipt::Copied => "copied",
        }
    }

    fn of(w: &str) -> Receipt {
        [Receipt::Held, Receipt::Told, Receipt::Copied].into_iter().find(|r| r.word() == w).unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Way {
    pub kept: bool,
    pub receipt: Receipt,
    pub ship: Option<bool>,
    pub back: Option<String>,
    pub lot: Option<(String, u64)>,
}

impl Way {
    fn bytes(&self) -> Vec<u8> {
        write(&obj(vec![("back", maybe(self.back.clone(), text)), ("kept", Out::B(self.kept)), ("lot", maybe(self.lot.clone(), |(id, k)| obj(vec![("id", text(id)), ("k", Out::N(k))]))), ("receipt", text(self.receipt.word())), ("ship", maybe(self.ship, Out::B))]))
    }

    fn read(b: &[u8]) -> Option<Way> {
        let v = read_raw(b).ok()?;
        Some(Way { kept: bool_of(&v, "kept")?, receipt: Receipt::of(&str_of(&v, "receipt")?), ship: bool_of(&v, "ship"), back: str_of(&v, "back"), lot: v.get("lot").and_then(|l| Some((str_of(l, "id")?, num_of(l, "k")?))) })
    }

}

#[derive(Clone, Debug)]
pub struct Order {
    pub id: String,
    pub at: u64,
    pub pack: Arc<Pack>,
    pub bytes: Arc<String>,
}

impl Order {
    pub fn number(&self) -> String {
        eravon_literals::constants::order_number(self.pack.chain_id, &self.pack.instance)
    }

    pub fn title(&self) -> String {
        eravon_buyer::deskops::buyerpage::facts(Some(self.bytes.as_bytes()), "").0
    }
}

impl Web {
    pub fn orders_here(&self) -> &[Order] {
        &self.book
    }

    pub(crate) fn fill_book(&mut self) {
        self.book = self.orders().iter().filter_map(|id| self.order(id)).filter_map(|o| Some(Order { pack: Arc::new(eravon_link::pack::pack(o.pack.as_bytes()).ok()?), id: o.id, at: o.at, bytes: Arc::new(o.pack) })).collect();
    }

    pub(crate) fn held_on(&self, chain: u64) -> Orders {
        Arc::new(self.book.iter().filter(|o| o.pack.chain_id == chain).map(|o| Held { id: o.id.clone(), instance: o.pack.instance.clone(), pack: o.bytes.as_bytes().to_vec() }).collect())
    }

    pub(crate) fn kept_on(&self, chain: u64) -> Vec<Kept> {
        self.book.iter().filter(|o| o.pack.chain_id == chain).map(|o| Kept { pack: o.pack.clone(), bytes: o.bytes.as_bytes().to_vec(), at: o.at, handed_by: self.handed_by(&o.id, chain) }).collect()
    }

    pub(crate) fn booked(&self, id: &str) -> Option<&Order> {
        self.book.iter().find(|o| o.id == id)
    }

    pub(crate) fn lot_of(&self, id: &str) -> Vec<String> {
        let Some((lot, _)) = self.way_now(id).lot else { return vec![id.to_string()] };
        let mut all: Vec<(u64, String)> = self.book.iter().filter_map(|o| self.way_now(&o.id).lot.filter(|(l, _)| *l == lot).map(|(_, k)| (k, o.id.clone()))).collect();
        all.sort();
        all.into_iter().map(|(_, id)| id).collect()
    }

    pub(crate) fn way(&self, id: &str) -> Way {
        let name = format!("{WAY}{id}");
        self.open.as_ref().zip(self.shelf.get(&name)).and_then(|(o, b)| opened(&o.master, b, &name)).and_then(|b| Way::read(&b)).unwrap_or_default()
    }

    pub(crate) fn way_change(&self, id: &str, way: &Way) -> Result<Change, Lack> {
        let name = format!("{WAY}{id}");
        let master = self.open.as_ref().map(|o| o.master.clone()).ok_or(Lack::Memory)?;
        Ok((name.clone(), Some(sealed(&self.host, &master, &way.bytes(), &name)?)))
    }
}
