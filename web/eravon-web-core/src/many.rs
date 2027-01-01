use crate::book::{Order, Receipt};
use crate::checkout::host_of;
use crate::fmt::Coin;
use crate::gate::Seen;
use crate::say::{list, maybe, obj, say, str_of, text, Word as W};
use crate::web::{Args, Go, How, Reply, Standing, Web};
use eravon_buyer::page::sign::{self, Stands};
use eravon_literals::json::{Out, Raw};
use eravon_literals::literals as lit;
use eravon_terms::u256::U256;

pub const BACK_MOST: usize = 2_000;

#[derive(Clone, Debug, Default)]
pub struct Many {
    pub first: String,
    pub going: bool,
    pub stopped: bool,
    pub back_long: bool,
    pub alone: Option<String>,
}

pub(crate) fn times(amount: &U256, n: u64) -> U256 {
    amount.mul_wide(&U256::from_u64(n)).narrow().unwrap_or(U256::MAX)
}

fn over(s: &Seen) -> bool {
    s.paid || s.done
}

fn dead(s: &Seen) -> bool {
    match &s.stands {
        Some(Ok(Stands::Stopped { short: true, .. })) => true,
        Some(Ok(Stands::Late { have } | Stands::Stopped { have, .. })) => have == "0",
        _ => false,
    }
}

impl Web {
    pub(crate) fn lot_here(&self, id: &str) -> Vec<String> {
        if self.many.alone.as_deref() == Some(id) { vec![id.to_string()] } else { self.lot_of(id) }
    }

    pub(crate) fn receipts_of(&self, ids: &[String]) -> String {
        let all: Vec<&Order> = ids.iter().filter_map(|id| self.booked(id)).collect();
        match all.as_slice() {
            [one] => eravon_link::transport::encode_receipt(&one.pack.receipt.bytes),
            all => eravon_buyer::deskops::batch::encode(&all.iter().map(|o| o.pack.receipt.bytes.clone()).collect::<Vec<_>>()).unwrap_or_default(),
        }
    }

    fn arrived(&self, id: &str) -> bool {
        self.seen.get(id).is_some_and(over)
    }

    fn batch_now(&self) -> (Vec<String>, usize) {
        let ids = self.order_now().map(|o| self.lot_of(&o.id)).unwrap_or_default();
        let (mut all, left): (Vec<String>, Vec<String>) = ids.into_iter().partition(|id| self.arrived(id));
        let n = all.len();
        let (dead, live): (Vec<String>, Vec<String>) = left.into_iter().partition(|id| self.seen.get(id).is_some_and(dead));
        all.extend(live);
        all.extend(dead);
        (all, n)
    }

    pub(crate) fn batch_from(&mut self, id: &str, how: How) -> Reply {
        let lot = self.lot_here(id);
        if self.many.first != lot[0] {
            self.many = Many { first: lot[0].clone(), ..Many::default() };
        }
        self.goes_to_batch(how)
    }

    fn goes_to_batch(&mut self, how: How) -> Reply {
        self.many.alone = None;
        let (ids, paid) = self.batch_now();
        if let Some(next) = ids.get(paid).or(ids.last()).cloned() {
            self.paying_order = Some(next.clone());
            if paid < ids.len() {
                self.looks(&next, true);
            }
        }
        let sub = self.batch_state();
        let args = if sub == "list" { Args::default() } else { Args { n: Some(ids.len() as u64), k: Some((paid as u64 + 1).min(ids.len() as u64)), ..Args::default() } };
        self.go("pay-batch", sub, how, args)
    }

    pub(crate) fn batch_state(&self) -> &'static str {
        let (ids, paid) = self.batch_now();
        if !ids.is_empty() && paid == ids.len() {
            if self.many.back_long { "back-long" } else { "done" }
        } else if self.many.stopped || (self.many.going && ids.get(paid).and_then(|id| self.seen.get(id)).is_some_and(dead)) {
            "stopped"
        } else if self.many.going {
            "k-of-n"
        } else {
            "list"
        }
    }

    pub(crate) fn batch_looked(&mut self, id: &str) {
        let Some(said) = self.seen.get(id).and_then(|s| s.stands.clone()) else { return };
        if self.seen.get(id).is_some_and(dead) {
            self.many.alone = Some(id.to_string());
            let sub = self.address_state();
            let r = self.go("pay-address", sub, How::Push, Args::default());
            return self.leads(r);
        }
        if !self.arrived(id) && !matches!(said, Ok(Stands::Late { .. } | Stands::Stopped { .. })) {
            return;
        }
        let (ids, paid) = self.batch_now();
        if paid == ids.len() && self.site.as_ref().is_some_and(|s| s.receipts.is_some()) {
            self.handing = Default::default();
            self.hands(id);
        }
        let r = self.goes_to_batch(How::Replace);
        self.leads(r);
    }

    pub(crate) fn batching(&mut self, here: &str, name: &str) -> Option<Go> {
        if here != "pay-batch" || self.standing() != Standing::Open {
            return None;
        }
        let (ids, paid) = self.batch_now();
        match name {
            "bo-open" | "pl-count" | "refresh" => {
                (self.many.going, self.many.stopped) = (self.many.going || name != "refresh", false);
                Some(Go::Done(self.goes_to_batch(How::Replace)))
            }
            "pl-stop" if paid < ids.len() && self.many.going && !self.many.stopped => {
                self.many.stopped = true;
                Some(Go::Done(self.goes_to_batch(How::Replace)))
            }
            "pl-stop" => {
                let at = self.booked(ids.get(paid).or(ids.last())?)?.pack.instance.clone();
                let r = self.opens_order(&at);
                Some(Go::Done(Reply { how: Some(How::Replace), ..r }))
            }
            "pl-back" if paid == ids.len() => match self.back_of_all(&ids) {
                Some(url) => Some(Go::Done(Reply { leave: Some(url), ..Reply::stay() })),
                None => {
                    self.many.back_long = true;
                    Some(Go::Done(self.go("pay-batch", "back-long", How::Replace, Args::default()).failed()))
                }
            },
            _ => None,
        }
    }

    fn back_of_all(&self, ids: &[String]) -> Option<String> {
        let orders: Vec<&Order> = ids.iter().filter_map(|id| self.booked(id)).collect();
        let last = orders.last()?;
        let to = ids.iter().find_map(|id| self.way_now(id).back)?;
        let opened = |id: &String| matches!(self.seen.get(id).and_then(|s| s.stands.as_ref()), Some(Ok(Stands::Opened(_))));
        let q = [
            (lit::BACK_STATUS, if ids.last().is_some_and(opened) { lit::BACK_OPENED.to_string() } else { lit::BACK_PAID.to_string() }),
            (lit::BACK_RECEIPT, self.receipts_of(ids)),
            (lit::BACK_CHAIN, last.pack.chain_id.to_string()),
            (lit::BACK_ORDER, last.pack.instance.clone()),
            (lit::BACK_COUNT, orders.len().to_string()),
            (lit::BACK_ORDERS, orders.iter().map(|o| o.pack.instance.to_ascii_lowercase()).collect::<Vec<_>>().join(",")),
        ];
        let url = eravon_buyer::deskops::back::with_query(&to, &q);
        (url.len() <= BACK_MOST).then_some(url)
    }

    pub(crate) fn lot_handed(&mut self, lot: &[String], orders: &[Raw]) -> Result<(&'static str, bool), String> {
        let mut all = Vec::new();
        for id in lot {
            let at = self.booked(id).map(|o| o.pack.instance.to_ascii_lowercase()).unwrap_or_default();
            let one = orders.iter().find(|o| str_of(o, "order").is_some_and(|a| a.eq_ignore_ascii_case(&at))).ok_or("another order")?;
            let kept = crate::say::bool_of(one, "kept").unwrap_or(false);
            all.push(match str_of(one, "state").as_deref() {
                Some("unpaid") => (id.clone(), if kept { "held" } else { "noshop" }),
                Some("told" | "opened" | "late" | "refunded") => (id.clone(), "told"),
                Some("lapsed") => (id.clone(), "lapsed"),
                other => return Err(other.unwrap_or("no state").to_string()),
            });
        }
        for (id, s) in &all {
            match *s {
                "held" => self.way_becomes(id, |w| w.receipt = Receipt::Held),
                "told" => self.way_becomes(id, |w| w.receipt = Receipt::Told),
                _ => {}
            }
        }
        let any = |s: &str| all.iter().any(|(_, x)| *x == s);
        Ok(match () {
            () if any("noshop") => ("noshop", true),
            () if any("held") => ("held", false),
            () if any("lapsed") => ("lapsed", false),
            () => ("told", false),
        })
    }

    pub(crate) fn batch_fields(&self) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let (ids, paid) = self.batch_now();
        let orders: Vec<&Order> = ids.iter().filter_map(|id| self.booked(id)).collect();
        let Some(now) = orders.get(paid).or(orders.last()) else { return Vec::new() };
        let p = &now.pack;
        let coin = Coin { chain: p.chain_id, token: &p.listing.token, decimals: self.decimals_of(now), lang: l };
        let need = p.listing.order.amount;
        let shows = self.many.going && !self.many.stopped && self.order_now().is_some_and(|o| o.id == now.id) && self.shows_address();
        let (have, owe) = match self.seen.get(&now.id).and_then(|s| s.stands.as_ref()) {
            Some(Ok(Stands::Owes { have, owe })) => (have.clone(), owe.clone()),
            _ => ("0".to_string(), need.to_dec()),
        };
        let uri = shows.then(|| sign::uri(p, &owe).ok()).flatten();
        let none = || obj(vec![("rows", Out::A(Vec::new()))]);
        let back = ids.iter().find_map(|id| self.way_now(id).back);
        vec![
            ("back", Out::B(back.is_some())),
            ("backHost", maybe(back.as_deref().map(host_of), text)),
            ("batch", obj(vec![
                ("at", Out::N(paid as u64 + 1)),
                ("backLong", Out::B(self.many.back_long)),
                ("n", Out::N(ids.len() as u64)),
                ("receipts", text(self.receipts_of(&ids))),
                ("rows", list(orders.iter().enumerate(), |(i, o)| {
                    let shown = i < paid || (shows && i == paid);
                    obj(vec![("instance", text(if shown { o.pack.instance.to_ascii_lowercase() } else { o.id.to_ascii_lowercase() })), ("number", text(o.number())), ("short", text(if shown { crate::fmt::short(&o.pack.instance) } else { say(W::PlSignedUnpaid, l).to_string() }))])
                })),
            ])),
            ("count", Out::N(ids.len() as u64)),
            ("countBad", Out::B(false)),
            ("fuel", self.later_out(&now.id)),
            ("item", obj(vec![("amount", coin.out(&need.to_dec())), ("chain", text(self.name_on(p.chain_id))), ("coin", text(crate::fmt::coin(p.chain_id, &p.listing.token, l))), ("title", text(crate::orders::title_said(&now.title(), l)))])),
            ("now", obj(vec![("code", uri.as_deref().map_or_else(none, |u| match crate::fmt::code(u) { Out::Null => none(), c => c })), ("have", coin.out(&have)), ("uri", text(uri.unwrap_or_default()))])),
            ("oneOnly", Out::B(false)),
            ("total", text(coin.shown(&times(&need, ids.len() as u64).to_dec()))),
            ("watch", obj(vec![("state", text(match self.address_state() {
                "unread" => "unread",
                "disagree" => "disagree",
                "reading" | "locked" => "reading",
                _ => "ok",
            }))])),
        ]
    }
}
