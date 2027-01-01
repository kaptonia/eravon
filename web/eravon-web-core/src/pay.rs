use crate::book::Way;
use crate::safe::{buyer_of, Order};
use crate::shelf::Change;
use crate::web::{unstored, Go, Reply, Trouble, Web};
use eravon_literals::constants::generation_of_logic;
use eravon_order_form::order::{sealed_order, Ask, Signed};
use eravon_standard_abi::trade::{payable_under, Trade};

pub struct Wanted {
    pub link: Vec<u8>,
    pub listing: Vec<u8>,
    pub candidate: u64,
    pub seq: Option<u64>,
    pub payout: String,
    pub open_by: u64,
    pub prev: String,
    pub trade: Trade,
    pub attachments: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub id: String,
    pub instance: String,
    pub order_digest: String,
    pub receipt: Vec<u8>,
    pub receipt_text: String,
}

pub fn payout(typed: &str) -> Result<String, Trouble> {
    eravon_order_form::payout::accept(typed).map_err(|e| Trouble::new(e.name(), e.detail()))
}

pub fn open_by(expiry: u64, open_window: u64, now: u64) -> Result<u64, Trouble> {
    eravon_order_form::order::open_by_at(expiry, open_window, now).map_err(refused)
}

fn refused(f: eravon_order_form::fault::Fault) -> Trouble {
    Trouble::new(f.name(), f.detail())
}

pub fn signed(key: &[u8; 32], buyer: &str, w: &Wanted) -> Result<Signed, Trouble> {
    let p = eravon_link::listing::listing(&w.listing).map_err(|f| refused(f.into()))?;
    payable_under(generation_of_logic(p.chain_id, &p.logic), w.trade).map_err(|f| refused(f.into()))?;
    sealed_order(&Ask {
        key,
        buyer,
        payout: &w.payout,
        link: &w.link,
        listing: &w.listing,
        p: &p,
        candidate: w.candidate,
        seq: w.seq,
        open_by: w.open_by,
        prev: &w.prev,
        attachments: &w.attachments,
    })
    .map_err(refused)
}

impl Web {
    pub fn placed(&self) -> Option<&Placed> {
        self.placed.as_ref()
    }

    pub fn place(&mut self, w: Wanted) {
        self.work(move |me| {
            me.placing(w, None, None, |_, r| {
                Go::Done(match r {
                    Ok(_) => Reply::stay(),
                    Err(t) => Reply::default().trouble(t),
                })
            })
        });
    }

    pub(crate) fn placing(&mut self, w: Wanted, way: Option<Way>, later: Option<crate::later::Later>, then: impl FnOnce(&mut Web, Result<Placed, Trouble>) -> Go + 'static) -> Go {
        self.placed = None;
        let made = || -> Result<(Vec<Change>, Placed), Trouble> {
            let (safe, open) = self.safe.as_ref().zip(self.open.as_ref()).ok_or_else(|| Trouble::new("E_WEB_LOCKED", "locked"))?;
            let buyer = safe.entropy(&open.master).and_then(|e| buyer_of(&e)).ok_or_else(|| Trouble::new("E_WEB_VAULT", "words"))?;
            let s = signed(&buyer.key, &buyer.address, &w)?;
            let order = Order { id: s.case_id.clone(), at: self.secs(), pack: String::from_utf8_lossy(&s.pack).into_owned() };
            let mut changes = vec![order.change(&self.host, &open.master)?];
            if let Some(way) = &way {
                changes.push(self.way_change(&s.case_id, way)?);
            }
            if let Some(x) = &later {
                changes.push(self.later_change(&s.case_id, x)?);
            }
            Ok((changes, Placed { id: s.case_id, instance: s.instance, order_digest: s.order_digest, receipt_text: eravon_link::transport::encode_receipt(&s.receipt), receipt: s.receipt }))
        };
        let (changes, placed) = match made() {
            Ok(x) => x,
            Err(t) => return then(self, Err(t)),
        };
        Go::Save(changes, Box::new(move |me, took| {
            if !took {
                return then(me, Err(unstored()));
            }
            if let Some(way) = way {
                if let Some(h) = me.house().filter(|_| way.ship == Some(true)) {
                    let marks = eravon_web_post::ship::Marks { asked: true, auto: h.ship_book().auto, letter: None };
                    h.keep.set(vec![(format!("{}{}", eravon_web_post::ship::ORDER_HEAD, placed.id), Some(eravon_web_post::ship::marks_bytes(&marks)))]);
                    h.poke();
                }
                me.ways.insert(placed.id.clone(), way);
            }
            me.placed = Some(placed.clone());
            me.orders_known();
            then(me, Ok(placed))
        }))
    }

    pub fn order(&self, id: &str) -> Option<Order> {
        Order::read(&self.shelf, &self.open.as_ref()?.master, id)
    }

    pub fn bring_order(&mut self, pack: Vec<u8>) {
        self.work(move |me| {
            me.bringing(pack, |_, r| {
                Go::Done(match r {
                    Ok(()) => Reply::stay(),
                    Err(t) => Reply::default().trouble(t),
                })
            })
        });
    }

    pub(crate) fn order_change(&self, pack: &[u8]) -> Result<Option<Change>, Trouble> {
        let open = self.open.as_ref().ok_or_else(|| Trouble::new("E_WEB_LOCKED", "locked"))?;
        let order = std::str::from_utf8(pack).map_err(|_| "E_CANON_UTF8".to_string()).and_then(|p| Order::of(p, |b| self.buyers().iter().any(|a| a.eq_ignore_ascii_case(b)), self.secs())).map_err(|e| Trouble::new(e, ""))?;
        if self.order(&order.id).is_some() {
            return Ok(None);
        }
        Ok(Some(order.change(&self.host, &open.master)?))
    }

    pub(crate) fn bringing(&mut self, pack: Vec<u8>, then: impl FnOnce(&mut Web, Result<(), Trouble>) -> Go + 'static) -> Go {
        match self.order_change(&pack) {
            Err(t) => then(self, Err(t)),
            Ok(None) => then(self, Ok(())),
            Ok(Some(c)) => Go::Save(vec![c], Box::new(move |me, took| {
                if took {
                    me.orders_known();
                }
                then(me, if took { Ok(()) } else { Err(unstored()) })
            })),
        }
    }
}
