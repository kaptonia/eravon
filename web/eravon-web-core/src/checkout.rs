use crate::book::Order;
use crate::fault;
use crate::fmt::{dot, lasts, row, short, Coin};
use crate::say::{fill, list, maybe, num_of, obj, say, str_of, text, Lang, Word as W};
use crate::site::chain_name;
use crate::web::{Args, Go, How, Reply, Standing, Trouble, Web};
use eravon_buyer::deskops::{follow, many};
use eravon_buyer::deskops::paypage::{self as pp, Cand, Opened, State};
use eravon_buyer::page::check::{self, Asked, Got, On};
use eravon_buyer::page::sign::Stop;
use eravon_link::listing::Listing;
use eravon_literals::json::{Out, Raw};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Payout {
    pub value: String,
    pub accepted: Option<String>,
    pub why: Option<&'static str>,
}

#[derive(Clone, Debug, Default)]
pub enum Sign {
    #[default]
    No,
    Going(u32),
    Done { ids: Vec<String>, short: Option<String> },
    Stopped { stop: &'static str, raw: String },
}

#[derive(Clone, Debug, Default)]
pub enum Inner {
    #[default]
    None,
    Doc { goods: bool, checked: Option<(&'static str, String)> },
    Lapse(usize),
    History { who: String, party: bool, from: Option<usize> },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Follow {
    #[default]
    None,
    Seeking,
    Unread(String),
    On(usize),
}

pub enum Whole {
    Reading,
    Read(Vec<(String, String)>, bool),
    Failed(String, String),
}

pub struct Checkout {
    pub asked: Rc<Asked>,
    pub at: u64,
    pub got: Rc<RefCell<Got>>,
    pub job: Option<u64>,
    pub pick: Option<usize>,
    pub payout: Payout,
    pub ship: Option<bool>,
    pub back: Option<String>,
    pub back_refused: bool,
    pub count_bad: bool,
    pub count: u64,
    pub cap: Option<u64>,
    pub over_cap: bool,
    pub lot: Vec<String>,
    pub lot_name: String,
    pub gas: Option<eravon_terms::u256::U256>,
    pub fuel: Option<crate::later::Offered>,
    pub fuel_on: bool,
    pub fuel_job: Option<u64>,
    pub texts: BTreeMap<&'static str, String>,
    pub sign: Sign,
    pub inner: Inner,
    pub follow: Follow,
    pub given: String,
    pub history: BTreeMap<String, Whole>,
}

pub(crate) fn unread_kind(name: &str) -> &'static str {
    match name {
        "E_CHAIN_DISAGREE" => "split",
        "E_CHAIN_WRONG" => "wrongchain",
        "E_CHAIN_UNREAD" => "one",
        _ => "down",
    }
}

fn title_of(step: &str) -> W {
    match step {
        pp::PL_STEP_PAYLOAD => W::PlStepPayload,
        pp::PL_STEP_TERMS => W::PlStepTerms,
        pp::PL_STEP_BOUND => W::PlStepBound,
        pp::PL_STEP_BOOK => W::PlStepBook,
        pp::PL_STEP_PLACE => W::PlStepPlace,
        pp::PL_STEP_REVOKED => W::PlStepRevoked,
        pp::PL_STEP_EXPIRY => W::PlStepExpiry,
        pp::PL_STEP_SERIES => W::PlStepSeries,
        pp::PL_STEP_JUDGES => W::PlStepJudges,
        pp::PL_STEP_QUOTE => W::CandsTabQuotes,
        pp::PL_STEP_STANDARD => W::PlStepStandard,
        pp::PL_STEP_PRICE => W::PlStepPrice,
        pp::PL_STEP_CONSENT => W::PlStepConsent,
        pp::PL_STEP_CURRENT => W::PlStepCurrent,
        pp::PL_STEP_DEPOSIT => W::PlSellerDeposit,
        _ => W::PlStepAct,
    }
}

fn gap_of(detail: &str) -> Option<(String, String, String)> {
    let (who, rest) = detail.split_once(" 上有 ")?;
    let (have, need) = rest.split_once(",这一笔要 ")?;
    let vault = who.rsplit(':').next().unwrap_or(who);
    Some((vault.trim().to_string(), have.trim().to_string(), need.trim().to_string()))
}

pub(crate) fn gap_said(detail: &str, l: Lang) -> Option<String> {
    gap_of(detail).map(|(v, h, n)| fill(W::PlDepositGap, l, &[&short(&v), &h, &n]))
}

fn why_of(step: &str, name: &str, detail: &str, l: Lang) -> (String, String) {
    if matches!(step, pp::PL_STEP_REVOKED | pp::PL_STEP_PLACE | pp::PL_STEP_BOOK) || name != "E_P3_NO_CANDIDATE" {
        let (gate, _) = fault::gate_in(detail);
        let (head, next) = fault::words(name, gate, l);
        return (head, gap_said(detail, l).unwrap_or(next));
    }
    let head = match step {
        pp::PL_STEP_CONSENT => W::PlAllHiddenUnregistered,
        pp::PL_STEP_DEPOSIT => W::OrdersStateDepositShort,
        pp::PL_STEP_ACT => W::PlAllHiddenAct,
        _ => W::PlAllHiddenDocs,
    };
    (say(head, l).into(), String::new())
}

pub(crate) fn note_of(c: &Cand, l: Lang) -> String {
    if c.choosable {
        return String::new();
    }
    if c.refusal.is_empty() {
        let w = match c.note.as_str() {
            eravon_roster::gate::NOTE_NOT_REGISTERED => W::PlNotRegistered,
            eravon_roster::gate::NOTE_UNVERIFIED => W::PlUnverified,
            _ => W::PlAllHiddenAct,
        };
        return say(w, l).into();
    }
    fault::words(&c.refusal, fault::gate_in(&c.note).0, l).0
}

pub(crate) fn lapse_word(code: u64) -> W {
    match eravon_cands::lapse::Lapse::of(code) {
        Some(eravon_cands::lapse::Lapse::Half) => W::LapseHalf,
        Some(eravon_cands::lapse::Lapse::ToSeller) => W::LapseToSeller,
        _ => W::LapseFullRefund,
    }
}

pub(crate) fn lapse_rows(guild: bool, accept: u64, ruling: u64, lapse: u64, l: Lang) -> Out {
    let to = say(lapse_word(lapse), l);
    let one = |title: String, sub: String, word: &str| obj(vec![("sub", text(sub)), ("title", text(title)), ("word", text(word))]);
    let s = |w| say(w, l).to_string();
    Out::A(vec![
        one(fill(W::LapseNotTaken, l, &[&lasts(accept, l)]), s(if guild { W::LapseNotTakenGuildSub } else { W::LapseNotTakenSub }), say(if guild { W::LapseRedraw } else { W::LapseFullRefund }, l)),
        one(s(W::LapseBeforeDelivery), if guild { dot(say(W::LapseDepositBack, l), say(W::LapseNoRedraw, l)) } else { s(W::LapseDepositBack) }, say(W::LapseFullRefund, l)),
        one(s(W::LapseAfterDelivery), fill(W::LapseAfterDeliverySub, l, &[to]), say(W::LapseGoesOn, l)),
        one(s(W::LapseInDispute), s(W::LapseInDisputeSub), to),
        one(fill(W::LapseNoRuling, l, &[&lasts(ruling, l)]), s(W::LapseNoRulingSub), to),
    ])
}

impl Checkout {
    fn p(&self) -> &Listing {
        &self.asked.p
    }

    pub fn opened(&self) -> Opened {
        self.asked.opened(&self.got.borrow())
    }

    pub fn one_only(&self) -> bool {
        many::one_only(self.p(), self.asked.now).is_some()
    }

    pub fn count_top(&self) -> u64 {
        if self.one_only() { 1 } else { many::count_top(self.cap, 0) }
    }

    pub fn orders_now(&self) -> u64 {
        self.count.clamp(1, self.count_top())
    }

    pub fn whole(&self) -> bool {
        self.got.borrow().gated.is_some()
    }

    fn chosen<'a>(&self, o: &'a Opened) -> Option<&'a Cand> {
        let free: Vec<&Cand> = o.cands.iter().filter(|c| c.choosable).collect();
        match self.pick {
            Some(n) => o.cands.iter().find(|c| c.n == n),
            None if free.len() == 1 => free.first().copied(),
            None => None,
        }
    }

    pub fn text_of(&self, goods: bool) -> Option<String> {
        let (md, hash, seg) = if goods { ("goods_md", "goodsHash", "goods") } else { ("delivery_md", "deliveryHash", "delivery") };
        let block = &self.p().terms.block;
        let on_board = block.get(md).and_then(eravon_galeed::Value::as_str).map(str::to_string);
        on_board.or_else(|| {
            let want = block.get(hash).and_then(eravon_galeed::Value::as_str)?;
            self.texts.get(seg).filter(|t| eravon_goods::terms::segment_hash(t).eq_ignore_ascii_case(want)).cloned()
        })
    }

    fn digest_of(&self, goods: bool) -> Option<String> {
        self.p().terms.block.get(if goods { "goodsHash" } else { "deliveryHash" }).and_then(eravon_galeed::Value::as_str).map(str::to_string)
    }

    pub fn attachments(&self) -> Vec<String> {
        [true, false].into_iter().filter(|g| self.digest_of(*g).is_some()).filter_map(|g| self.text_of(g)).collect()
    }

    fn missing(&self, l: Lang) -> Vec<String> {
        [(true, W::PlSegGoods), (false, W::GoodsDeliveryNote)].into_iter().filter(|(g, _)| self.digest_of(*g).is_some() && self.text_of(*g).is_none()).map(|(_, w)| fill(W::PlSegWithout, l, &[say(w, l)])).collect()
    }

    pub fn steps_state(&self, o: &Opened) -> &'static str {
        let checks = || o.steps.iter().filter(|(n, _)| *n != pp::PL_STEP_BALANCE);
        if !self.whole() || checks().any(|(_, s)| *s == State::Due) && !checks().any(|(_, s)| matches!(s, State::Fail(..))) {
            "due"
        } else if checks().any(|(_, s)| matches!(s, State::Fail(..))) {
            "fail"
        } else if checks().any(|(_, s)| matches!(s, State::Unread(..))) {
            "unread"
        } else {
            "pass"
        }
    }

    pub fn title(&self, l: Lang) -> String {
        match self.text_of(true) {
            None => say(W::PlGoodsPrivate, l).into(),
            Some(t) => Some(eravon_goods::terms::name_of(&t)).filter(|t| !t.is_empty()).unwrap_or_else(|| say(W::BoUntitled, l).into()),
        }
    }

    pub fn decimals(&self) -> Option<u64> {
        self.got.borrow().balance.as_ref().and_then(|b| b.as_ref().ok()).and_then(|b| b.decimals)
    }

    fn coin(&self, l: Lang) -> Coin<'_> {
        Coin { chain: self.p().chain_id, token: &self.p().token, decimals: self.decimals(), lang: l }
    }
}

pub(crate) fn page_in(text: &str) -> Option<String> {
    text.split_whitespace().map(|w| w.trim_matches(|c: char| "()<>[]\"'".contains(c))).find(|w| w.starts_with("https://") && !w.contains("sha256=")).map(str::to_string)
}

pub(crate) fn images_in(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in text.split("![").skip(1) {
        let Some((name, rest)) = part.split_once("](") else { continue };
        let Some((at, _)) = rest.split_once(')') else { continue };
        let hash = at.rsplit("sha256").next().unwrap_or_default().trim_start_matches([':', '=', '-', '/']).trim_start_matches("0x").to_ascii_lowercase();
        if at.contains("sha256") && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            let shown = if name.trim().is_empty() { at.rsplit('/').next().unwrap_or(at) } else { name.trim() };
            out.push((shown.to_string(), hash));
        }
    }
    out
}

impl Web {
    pub(crate) fn co(&self) -> Option<&Checkout> {
        self.checkouts.get(self.paying_link.as_ref()?)
    }

    pub(crate) fn co_mut(&mut self) -> Option<&mut Checkout> {
        self.checkouts.get_mut(self.paying_link.as_ref()?)
    }

    pub(crate) fn name_on(&self, chain: u64) -> String {
        self.site.as_ref().and_then(|s| s.chain(chain)).map_or_else(|| chain_name(chain), |c| c.name.clone())
    }

    pub(crate) fn opens_link(&mut self, link: eravon_link::link::Link) -> Option<Go> {
        let key = link.hash.clone();
        self.set("entry", "opening");
        let Some(on) = self.on(link.chain_id) else {
            self.entry_fail = Some(("nonode", "E_WEB_NO_NODE".into()));
            return Some(Go::Done(self.go("entry", "fail-nonode", How::Replace, Args::default()).failed()));
        };
        self.entry_fail = None;
        let bytes = Rc::new(crate::entry::link_bytes(&link));
        let (at, read) = (on.clone(), bytes.clone());
        let slot = self.read_into(move || check::posted(&at, &read));
        Some(Go::Wait(Box::new(move |w| {
            let said = slot.take()?;
            Some(Go::Done(w.link_read(&on, &bytes, &key, said)))
        })))
    }

    fn link_read(&mut self, on: &On, link: &[u8], key: &str, said: Option<Result<(Vec<u8>, u64), eravon_buyer::fault::Fault>>) -> Reply {
        let fail = |w: &mut Web, kind: &'static str, name: String, detail: String| {
            let sub = match kind {
                "down" => "fail-down",
                "one" => "fail-one",
                "split" => "fail-split",
                "wrongchain" => "fail-wrongchain",
                "unposted" => "fail-unposted",
                _ => "fail-listing",
            };
            w.entry_fail = Some((kind, format!("{name}\n{detail}")));
            w.go("entry", sub, How::Replace, Args::default()).failed()
        };
        let named = |f: eravon_buyer::fault::Fault| match f {
            eravon_buyer::fault::Fault::Down { token, why, .. } => (token, why),
            f => (f.name().to_string(), f.detail()),
        };
        let (listing, at) = match said {
            Some(Ok(x)) => x,
            Some(Err(f)) => {
                let (name, detail) = named(f);
                let kind = if name == eravon_buyer::buyer::E_LINK_UNPOSTED { "unposted" } else if eravon_watch::act::unread(&name) { unread_kind(&name) } else { "listing" };
                return fail(self, kind, name, detail);
            }
            None => return fail(self, "down", "E_CHAIN_UNREAD".into(), String::new()),
        };
        let p = match check::listed(link, &listing) {
            Ok(p) => p,
            Err(f) => {
                let (name, detail) = named(f);
                return fail(self, "listing", name, detail);
            }
        };
        let (Some(buyer), chain) = (self.address(), p.chain_id) else { return self.go("unlock", "", How::Clear, Args::default()) };
        let asked = Asked { on: on.clone(), link: link.to_vec(), listing, p, buyer: buyer.to_ascii_lowercase(), now: self.secs(), orders: self.held_on(chain) };
        let e = self.way_in.clone();
        self.checkouts.insert(key.to_string(), Checkout {
            asked: Rc::new(asked),
            at,
            got: Rc::default(),
            job: None,
            pick: None,
            payout: Payout::default(),
            ship: e.ship,
            back: e.back,
            back_refused: e.back_refused,
            count_bad: e.count_bad,
            count: e.count,
            cap: e.cap,
            over_cap: false,
            lot: Vec::new(),
            lot_name: String::new(),
            gas: e.gas,
            fuel: None,
            fuel_on: !e.gas.is_some_and(|g| g.is_zero()),
            fuel_job: None,
            texts: BTreeMap::new(),
            sign: Sign::No,
            inner: Inner::None,
            follow: Follow::None,
            given: key.to_string(),
            history: BTreeMap::new(),
        });
        self.paying_link = Some(key.to_string());
        self.checks();
        let sub = self.pay_state();
        self.go("pay", sub, How::Clear, Args::default())
    }

    pub(crate) fn checks(&mut self) {
        let Some(key) = self.paying_link.clone() else { return };
        let Some(c) = self.checkouts.get(&key) else { return };
        let old = c.job;
        let (chain, was) = (c.asked.p.chain_id, c.asked.clone());
        if let Some(j) = old {
            self.drop_job(j);
        }
        let orders = self.held_on(chain);
        let on = self.on(chain).unwrap_or_else(|| was.on.clone());
        let asked = Rc::new(Asked { on, link: was.link.clone(), listing: was.listing.clone(), p: was.p.clone(), buyer: was.buyer.clone(), now: self.secs(), orders });
        let got: Rc<RefCell<Got>> = Rc::default();
        let (a, g, k) = (asked.clone(), got.clone(), key.clone());
        let id = self.read(
            move || {
                a.go(&mut g.borrow_mut());
            },
            move |w, _| w.checked(&k),
        );
        if let Some(c) = self.checkouts.get_mut(&key) {
            (c.asked, c.got, c.job) = (asked, got, Some(id));
        }
        self.quotes_later(&key);
    }

    fn checked(&mut self, key: &str) {
        let Some(c) = self.checkouts.get_mut(key) else { return };
        c.job = None;
        let (o, now) = (c.opened(), self.now_ms / 1_000);
        if c.follow != Follow::None || !follow::stale(&o, now) {
            return;
        }
        c.follow = Follow::Seeking;
        let (asked, at, k) = (c.asked.clone(), c.at, key.to_string());
        let work = move || {
            let w = asked.on.wire();
            follow::after(&o, &w, &asked.listing, at, now)
        };
        let old = self.checkouts[key].opened();
        self.read(work, move |w, said| match said {
            Some(Ok(found)) => w.tries(k, old, found, Vec::new()),
            Some(Err((n, d))) => w.followed(&k, Follow::Unread(format!("{n}\n{d}"))),
            None => w.followed(&k, Follow::Unread("E_CHAIN_UNREAD".into())),
        });
    }

    fn followed(&mut self, key: &str, f: Follow) {
        if let Some(c) = self.checkouts.get_mut(key) {
            c.follow = f;
        }
    }

    fn tries(&mut self, key: String, old: Opened, mut found: Vec<follow::Found>, mut tried: Vec<(Rc<Asked>, Rc<RefCell<Got>>, usize)>) {
        let now = self.secs();
        let pages: Vec<Opened> = tried.iter().map(|(a, g, _)| a.opened(&g.borrow())).collect();
        if found.is_empty() || pages.last().is_some_and(|o| follow::payable(o, now)) {
            let Some(i) = follow::chosen(&old, &pages, now) else { return self.followed(&key, Follow::None) };
            let (asked, got, hops) = tried.swap_remove(i);
            if let Some(c) = self.checkouts.get_mut(&key) {
                (c.asked, c.got, c.follow, c.pick) = (asked, got, Follow::On(hops), None);
            }
            return;
        }
        let f = found.remove(0);
        let Some(base) = self.checkouts.get(&key).map(|c| c.asked.clone()) else { return };
        let Ok(p) = check::listed(&f.link, &f.listing) else { return self.tries(key, old, found, tried) };
        let asked = Rc::new(Asked { on: base.on.clone(), link: f.link, listing: f.listing, p, buyer: base.buyer.clone(), now, orders: base.orders.clone() });
        let got: Rc<RefCell<Got>> = Rc::default();
        let (a, g) = (asked.clone(), got.clone());
        self.read(
            move || {
                a.go(&mut g.borrow_mut());
            },
            move |w, _| {
                tried.push((asked, got, f.followed.hops));
                w.tries(key, old, found, tried);
            },
        );
    }

    pub(crate) fn unpaid_here(&self) -> Option<&crate::book::Order> {
        let c = self.co()?;
        let now = self.secs();
        self.book.iter().find(|o| {
            let r = &o.pack.receipt;
            r.terms_hash.eq_ignore_ascii_case(&c.asked.p.terms_hash) && r.open_by > now && !matches!(self.seen.get(&o.id), Some(s) if s.done)
        })
    }

    fn full_here(&self) -> Option<&crate::book::Order> {
        self.unpaid_here().filter(|o| self.seen.get(&o.id).is_some_and(|s| s.paid))
    }

    fn ready_to_sign(&self) -> Result<(), &'static str> {
        let c = self.co().ok_or("")?;
        let o = c.opened();
        match c.steps_state(&o) {
            "pass" => {}
            _ => return Err("checks"),
        }
        if c.chosen(&o).is_none_or(|x| !x.choosable) {
            return Err("cands");
        }
        if c.payout.accepted.is_none() || c.payout.why.is_some() {
            return Err("payout");
        }
        Ok(())
    }

    pub(crate) fn trading(&self) -> bool {
        self.site.as_ref().is_some_and(|s| s.trading)
    }

    pub(crate) fn pay_state(&self) -> &'static str {
        let Some(c) = self.co() else { return "verifying" };
        let o = c.opened();
        if self.place.persisted == Some(false) && self.place.blocked {
            return "store-blocked";
        }
        match (c.steps_state(&o), &c.follow) {
            (_, Follow::Seeking) => return "seeking",
            ("due", _) => return "verifying",
            ("fail", Follow::Unread(_)) => return "follow-unread",
            ("fail", _) => return "blocked",
            ("unread", _) => return "unread",
            _ => {}
        }
        if self.full_here().is_some() {
            return "here-full";
        }
        if self.unpaid_here().is_some() && !c.fresh() {
            return "again";
        }
        if !self.trading() {
            return "trading-off";
        }
        match self.ready_to_sign() {
            Err("cands") => return "pick-needed",
            Err("payout") => return if c.payout.why.is_some_and(|w| w != "empty") { "payout-bad" } else { "payout-empty" },
            _ => {}
        }
        if matches!(c.follow, Follow::On(_)) {
            "followed"
        } else if c.back_refused {
            "back-refused"
        } else if c.count_bad {
            "count-bad"
        } else if c.over_cap {
            "qty-max"
        } else if c.count > 1 && c.one_only() {
            "qty-one"
        } else if c.orders_now() > 1 {
            "qty"
        } else {
            "ready"
        }
    }

    pub(crate) fn arrive_pay(&self, screen: &str) -> Option<(&'static str, &'static str)> {
        if !matches!(screen, "pay" | "pay-verify" | "pay-cand" | "pay-terms" | "pay-doc" | "pay-lapse" | "pay-history" | "pay-payout" | "pay-confirm" | "pay-sign") {
            return None;
        }
        if self.co().is_none() {
            return Some(match self.entry_state() {
                Some(s) if self.arrival.title().is_some() => ("entry", s),
                _ => ("home", "ready"),
            });
        }
        let bare = self.co().is_some_and(|c| match screen {
            "pay-history" => !matches!(c.inner, Inner::History { .. }),
            "pay-doc" => !matches!(c.inner, Inner::Doc { .. }),
            _ => false,
        });
        if bare {
            return Some(("pay", self.pay_state()));
        }
        let sub = self.pay_sub(screen);
        ["pay", "pay-verify", "pay-cand", "pay-terms", "pay-doc", "pay-lapse", "pay-history", "pay-payout", "pay-confirm", "pay-sign"].into_iter().find(|s| *s == screen).map(|s| (s, sub))
    }

    pub(crate) fn pay_sub(&self, screen: &str) -> &'static str {
        let Some(c) = self.co() else { return "" };
        let o = c.opened();
        match screen {
            "pay" => self.pay_state(),
            "pay-verify" => match c.steps_state(&o) {
                "fail" => "fail",
                x => x,
            },
            "pay-cand" => {
                let on = c.chosen(&o);
                match on {
                    Some(x) if x.kind == "guild" => match &x.covenant {
                        Some(Ok(_)) => "law",
                        Some(Err(_)) => "law-unread",
                        None => "law-loading",
                    },
                    Some(_) if o.cands.len() == 1 => "one",
                    Some(_) => "picked",
                    None if !o.cands.is_empty() && o.cands.iter().all(|x| !x.choosable) => "none",
                    None => "many",
                }
            }
            "pay-terms" => "ok",
            "pay-doc" => self.doc_state(c),
            "pay-lapse" => {
                if o.cands.is_empty() { "loading" } else { "ok" }
            }
            "pay-history" => match &c.inner {
                Inner::History { who, .. } => match c.history.get(who) {
                    Some(Whole::Read(rows, pending)) if rows.is_empty() && !pending => "none",
                    Some(Whole::Read(_, true)) => "pending-key",
                    Some(Whole::Read(..)) => "ok",
                    Some(Whole::Failed(..)) => "error",
                    _ => "loading",
                },
                _ => "none",
            },
            "pay-payout" => match (&c.payout.accepted, c.payout.why) {
                (_, Some("own")) => "own-key",
                (_, Some("bad")) => "bad",
                (Some(_), _) => "ok",
                _ => "empty",
            },
            "pay-confirm" => {
                if c.chosen(&o).is_some_and(|x| x.kind == "guild") {
                    "guild"
                } else if c.orders_now() > 1 {
                    "many"
                } else if c.ship == Some(true) {
                    "ship"
                } else if c.back.is_some() {
                    "back"
                } else if !c.missing(self.lang).is_empty() {
                    "missing-seg"
                } else {
                    "one"
                }
            }
            "pay-sign" => match &c.sign {
                Sign::Done { short: Some(_), .. } => "signed-deposit-short",
                Sign::Done { .. } => "signed",
                Sign::Stopped { stop, .. } => match *stop {
                    "revoked" => "stop-revoked",
                    "stale" => "stop-stale",
                    "taken" => "stop-taken",
                    "series-prev" => "stop-series-prev",
                    "expired" => "stop-expired",
                    "changed" => "stop-changed",
                    "unread" => "stop-unread",
                    "store" => "stop-store",
                    _ => "stop-refused",
                },
                _ => "signing",
            },
            _ => "",
        }
    }

    fn doc_state(&self, c: &Checkout) -> &'static str {
        let Inner::Doc { goods, checked } = &c.inner else { return "missing" };
        match checked.as_ref().map(|(w, _)| *w) {
            Some(w) => w,
            None => match (c.text_of(*goods), c.digest_of(*goods).is_some()) {
                (None, _) => "missing",
                (Some(t), _) if *goods && !images_in(&t).is_empty() => "img",
                (Some(_), true) => "held",
                (Some(_), false) => "on-board",
            },
        }
    }

    pub(crate) fn paying(&mut self, here: &str, name: &str, args: &Raw, with: &Args) -> Option<Go> {
        if !here.starts_with("pay") || self.standing() != Standing::Open {
            return None;
        }
        self.co()?;
        let stay = |w: &mut Web, screen: &'static str| {
            let sub = w.pay_sub(screen);
            Some(Go::Done(w.go(screen, sub, How::Replace, with.carried())))
        };
        let me = ["pay", "pay-verify", "pay-cand", "pay-payout", "pay-doc", "pay-lapse", "pay-history"].into_iter().find(|s| *s == here);
        match (here, name) {
            ("pay" | "pay-verify" | "pay-cand" | "pay-lapse", "refresh") => {
                self.co_mut()?.follow = Follow::None;
                self.checks();
                stay(self, me?)
            }
            ("pay" | "pay-cand" | "pay-lapse", "pl-pick") => {
                let n = usize::try_from(num_of(args, "n")?).ok()?;
                let c = self.co_mut()?;
                if !c.opened().cands.iter().any(|x| x.n == n && x.choosable) {
                    return Some(Go::Done(Reply::stay().failed()));
                }
                c.pick = Some(n);
                if here == "pay-lapse" { Some(Go::Done(Reply::back())) } else { stay(self, me?) }
            }
            ("pay" | "pay-payout", "pl-payout") => {
                let typed = str_of(args, "a").unwrap_or_default().trim().to_string();
                let p = match crate::pay::payout(&typed) {
                    _ if typed.is_empty() => Payout { why: Some("empty"), ..Payout::default() },
                    Ok(a) if self.is_ours(&a) => Payout { value: typed, accepted: None, why: Some("own") },
                    Ok(a) => Payout { value: a.clone(), accepted: Some(a), why: None },
                    Err(_) => Payout { value: typed, accepted: None, why: Some("bad") },
                };
                let ok = p.accepted.is_some();
                self.co_mut()?.payout = p;
                let sub = self.pay_sub(me?);
                let r = self.go(me?, sub, How::Replace, with.carried());
                Some(Go::Done(if ok { r } else { r.failed() }))
            }
            ("pay" | "pay-confirm", "pl-fuel") => {
                let on = crate::say::bool_of(args, "on")?;
                self.co_mut()?.fuel_on = on;
                if here == "pay-confirm" { Some(Go::Done(Reply::stay())) } else { stay(self, "pay") }
            }
            ("pay", "pl-count") => {
                let n = num_of(args, "v")?;
                let c = self.co_mut()?;
                let said = many::takes(n, c.one_only(), c.cap, 0);
                if let Ok(n) = said {
                    (c.count, c.count_bad) = (n, false);
                }
                c.over_cap = said == Err(many::Not::Max);
                if let Some(key) = self.paying_link.clone().filter(|_| said.is_ok()) {
                    self.quotes_later(&key);
                }
                let sub = self.pay_state();
                let r = self.go("pay", sub, How::Replace, with.carried());
                Some(Go::Done(if said.is_ok() { r } else { r.failed() }))
            }
            ("pay", "pl-fresh") => {
                let c = self.co_mut()?;
                (c.sign, c.lot) = (Sign::No, Vec::new());
                c.given.clear();
                stay(self, "pay")
            }
            ("pay", "bo-open") => {
                let id = self.unpaid_here()?.id.clone();
                Some(Go::Done(self.goes_on_with(&id, How::Push)))
            }
            ("pay" | "pay-verify", "home-order") => {
                let at = str_of(args, "instance")?;
                Some(Go::Done(self.opens_order(&at)))
            }
            ("pay", "pd-doc") => {
                self.co_mut()?.inner = Inner::Doc { goods: str_of(args, "k").as_deref() != Some("delivery"), checked: None };
                let sub = self.pay_sub("pay-doc");
                Some(Go::Done(self.go("pay-doc", sub, How::Push, with.carried())))
            }
            ("pay" | "pay-cand" | "pay-history", "lapse-open") => {
                self.co_mut()?.inner = Inner::Lapse(usize::try_from(num_of(args, "n")?).ok()?);
                let sub = self.pay_sub("pay-lapse");
                Some(Go::Done(self.go("pay-lapse", sub, if here == "pay-history" { How::Replace } else { How::Push }, with.carried())))
            }
            ("pay" | "pay-cand" | "pay-lapse", "pl-history") => {
                let who = str_of(args, "a")?.to_ascii_lowercase();
                let c = self.co_mut()?;
                let party = !who.eq_ignore_ascii_case(&c.p().order.seller_key);
                let from = if let Inner::Lapse(n) = c.inner { Some(n) } else { None };
                c.inner = Inner::History { who: who.clone(), party, from };
                self.reads_history(&who);
                let sub = self.pay_sub("pay-history");
                Some(Go::Done(self.go("pay-history", sub, if here == "pay-lapse" { How::Replace } else { How::Push }, with.carried())))
            }
            ("pay-history", "refresh") => {
                let Inner::History { who, .. } = self.co()?.inner.clone() else { return None };
                self.co_mut()?.history.remove(&who);
                self.reads_history(&who);
                stay(self, "pay-history")
            }
            ("pay-doc", "pl-attach" | "pd-image-check") => {
                let (_, bytes) = self.take_file(args).unwrap_or_default();
                let named = str_of(args, "name").unwrap_or_default();
                self.look_at_file(name == "pl-attach", bytes, &named)?;
                stay(self, "pay-doc")
            }
            ("pay-confirm" | "pay-sign", "pl-sign") => self.signs(with),
            ("pay-sign", "pl-signed-next") => {
                let id = self.co()?.lot.first()?.clone();
                self.many.alone = None;
                self.paying_order = Some(id);
                let sub = self.save_state();
                Some(Go::Done(self.go("order-save", sub, How::Clear, Args::default())))
            }
            _ => None,
        }
    }

    fn look_at_file(&mut self, segment: bool, bytes: Vec<u8>, named: &str) -> Option<()> {
        let c = self.co_mut()?;
        let Inner::Doc { goods, .. } = c.inner else { return None };
        let checked = if segment {
            match String::from_utf8(bytes) {
                Ok(t) if !t.is_empty() => {
                    if c.digest_of(goods).is_some_and(|d| eravon_goods::terms::segment_hash(&t).eq_ignore_ascii_case(&d)) {
                        c.texts.insert(if goods { "goods" } else { "delivery" }, t);
                        ("check-ok", String::new())
                    } else {
                        ("check-bad", String::new())
                    }
                }
                _ => ("check-unreadable", String::new()),
            }
        } else {
            let hash = eravon_galeed::hash::hex_encode(&eravon_galeed::hash::sha256(&bytes));
            let hit = c.text_of(true).map(|t| images_in(&t)).unwrap_or_default().into_iter().find(|(_, h)| hash.trim_start_matches("0x").eq_ignore_ascii_case(h));
            hit.map_or(("img-bad", String::new()), |(n, _)| ("img-ok", if named.is_empty() { n } else { named.to_string() }))
        };
        c.inner = Inner::Doc { goods, checked: Some(checked) };
        Some(())
    }

    fn reads_history(&mut self, who: &str) {
        let Some(key) = self.paying_link.clone() else { return };
        let Some(c) = self.checkouts.get_mut(&key) else { return };
        if matches!(c.history.get(who), Some(Whole::Read(..) | Whole::Reading)) {
            return;
        }
        c.history.insert(who.to_string(), Whole::Reading);
        let (on, addr, k) = (c.asked.on.clone(), who.to_string(), who.to_string());
        self.read(move || check::history(&on, &addr), move |w, said| {
            let Some(c) = w.checkouts.get_mut(&key) else { return };
            c.history.insert(k, match said {
                Some(Ok(h)) => Whole::Read(h.rows, h.pending),
                Some(Err((n, d))) => Whole::Failed(n, d),
                None => Whole::Failed("E_CHAIN_UNREAD".into(), String::new()),
            });
        });
    }

    fn signs(&mut self, with: &Args) -> Option<Go> {
        if self.handed.is_none() {
            let sub = self.backup_state();
            return Some(Go::Done(self.go("backup-file", sub, How::Push, Args::default()).failed()));
        }
        if !self.trading() || self.ready_to_sign().is_err() {
            let sub = self.pay_state();
            return Some(Go::Done(self.go("pay", sub, How::Replace, with.carried()).failed()));
        }
        let key = self.paying_link.clone()?;
        let now_ms = self.now_ms;
        let c = self.co_mut()?;
        if matches!(c.sign, Sign::Done { .. }) || c.lot.is_empty() {
            (c.lot, c.lot_name) = (Vec::new(), format!("{}/{now_ms}", c.asked.p.terms_hash));
        }
        self.signs_one(&key)
    }

    fn signs_one(&mut self, key: &str) -> Option<Go> {
        let key = key.to_string();
        let (chain, now) = (self.checkouts.get(&key)?.asked.p.chain_id, self.secs());
        let (orders, on) = (self.held_on(chain), self.on(chain)?);
        let c = self.checkouts.get_mut(&key)?;
        let o = c.opened();
        let n = c.chosen(&o)?.n;
        let (asked, payout) = (c.asked.clone(), c.payout.accepted.clone()?);
        c.sign = Sign::Going(0);
        self.set("pay-sign", "signing");
        let to = payout.clone();
        let slot = self.read_into(move || {
            let a = eravon_buyer::page::sign::Asked { on: &on, listing: &asked.listing, p: &asked.p, buyer: &asked.buyer, payout: &payout, candidate: n, now };
            eravon_buyer::page::sign::ready(&a, &orders)
        });
        Some(Go::Wait(Box::new(move |w| {
            let said = slot.take()?;
            let stop = match said {
                Some(Ok(ready)) => return Some(w.places(&key, n, &to, ready)),
                Some(Err(s)) => s,
                None => Stop::Refused(eravon_buyer::page::sign::Said { name: "E_CHAIN_UNREAD".into(), why: String::new(), gate: String::new() }),
            };
            let s = stop.said().clone();
            let kind = match (&stop, s.name.as_str()) {
                (Stop::Revoked(_), _) | (_, "E_A1_REVOKED") => "revoked",
                (Stop::Stale(_), _) => "stale",
                (_, eravon_buyer::page::sign::E_PINNED) => "taken",
                (_, "E_P3_SERIES_PREV") => "series-prev",
                (_, "E_ORDER_OPENBY" | "E_P3_EXPIRED" | "E_V_STATE") => "expired",
                _ if s.unread() => "unread",
                _ => "refused",
            };
            Some(Go::Done(w.sign_stops(&key, kind, dotted(&s.name, &s.gate, &s.why))))
        })))
    }

    fn sign_stops(&mut self, key: &str, stop: &'static str, raw: String) -> Reply {
        if let Some(c) = self.checkouts.get_mut(key) {
            c.sign = Sign::Stopped { stop, raw };
        }
        let sub = self.pay_sub("pay-sign");
        self.go("pay-sign", sub, How::Replace, Args::default()).failed()
    }

    fn places(&mut self, key: &str, n: usize, payout: &str, r: eravon_buyer::page::sign::Ready) -> Go {
        let Some(c) = self.checkouts.get_mut(key) else { return Go::Done(Reply::stay().failed()) };
        c.sign = Sign::Going(1);
        let wanted = crate::pay::Wanted {
            link: c.asked.link.clone(),
            listing: c.asked.listing.clone(),
            candidate: n as u64,
            seq: r.seq,
            payout: payout.to_string(),
            open_by: r.open_by,
            prev: r.prev.clone(),
            trade: if r.begun { eravon_standard_abi::trade::Trade::Begun } else { eravon_standard_abi::trade::Trade::New },
            attachments: c.attachments(),
        };
        let (left, k) = (c.orders_now(), c.lot.len() as u64);
        let lot = (left > 1).then(|| (c.lot_name.clone(), k));
        let later = c.fuel.as_ref().filter(|_| c.fuel_on && k == 0).map(|o| crate::later::Later::of(c.asked.p.chain_id, o));
        let way = crate::book::Way { ship: c.ship, back: c.back.clone(), lot, ..Default::default() };
        let (key, short, l) = (key.to_string(), r.short, self.lang);
        self.placing(wanted, Some(way), later, move |w, placed| match placed {
            Ok(p) => {
                if let Some(c) = w.checkouts.get_mut(&key) {
                    c.lot.push(p.id.clone());
                    if k + 1 < left {
                        return w.signs_one(&key).unwrap_or_else(|| Go::Done(Reply::stay().failed()));
                    }
                    c.sign = Sign::Done { ids: c.lot.clone(), short: short.map(|s| gap_said(&s.why, l).unwrap_or_else(|| fault::words(&s.name, &s.gate, l).0)) };
                    c.given = key.clone();
                }
                w.paying_order = w.checkouts.get(&key).and_then(|c| c.lot.first().cloned());
                let sub = w.pay_sub("pay-sign");
                Go::Done(w.go("pay-sign", sub, How::Replace, Args::default()))
            }
            Err(Trouble { code, detail }) => {
                let kind = if code == "E_WEB_STORE" { "store" } else { "refused" };
                Go::Done(w.sign_stops(&key, kind, dotted(&code, "", &detail)))
            }
        })
    }
}

fn dotted(name: &str, gate: &str, why: &str) -> String {
    [name, gate, why].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n")
}

impl Checkout {
    fn fresh(&self) -> bool {
        self.given.is_empty()
    }

    fn steps_out(&self, o: &Opened, l: Lang) -> Out {
        list(o.steps.iter().filter(|(n, _)| *n != pp::PL_STEP_BALANCE), |(n, s)| {
            let (why, next) = match s {
                State::Fail(name, d) | State::Unread(name, d) => why_of(n, name, d, l),
                _ => Default::default(),
            };
            let word = match s {
                State::Pass => say(W::PlPass, l),
                State::Fail(..) => say(W::PlFail, l),
                State::Unread(..) => say(W::SetNotRead, l),
                State::Due => "",
            };
            obj(vec![
                ("due", Out::B(*s == State::Due)),
                ("next", text(next)),
                ("nodes", Out::B(matches!(s, State::Unread(..)))),
                ("order", Out::B(*n == pp::PL_STEP_SERIES && matches!(s, State::Fail(..)))),
                ("pass", Out::B(*s == State::Pass)),
                ("title", text(say(title_of(n), l))),
                ("unread", Out::B(matches!(s, State::Unread(..)))),
                ("why", text(why)),
                ("word", text(word)),
            ])
        })
    }
}

impl Web {
    pub(crate) fn pay_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let Some(c) = self.co() else { return Vec::new() };
        let o = c.opened();
        match screen {
            "pay-doc" => vec![("doc", self.doc_out(c))],
            "pay-lapse" => vec![("lapse", self.lapse_out(c, &o))],
            "pay-history" => vec![("history", self.history_out(c))],
            "pay-sign" => vec![("opened", self.opened_out(c, &o)), ("signed", self.signed_out(c))],
            _ => vec![("opened", self.opened_out(c, &o))],
        }
    }

    fn who(&self, x: &Cand) -> String {
        dot(say(if x.kind == "guild" { W::CandsGuild } else { W::PlCands }, self.lang), &x.label())
    }

    fn quote_rows(&self, c: &Checkout, o: &Opened, x: &Cand) -> Vec<(String, String)> {
        let l = self.lang;
        let coin = c.coin(l);
        let s = |w| say(w, l).to_string();
        let at_open = |raw: &str| if x.priced_at_open && raw.is_empty() { s(W::CasePricedAtOpen) } else { coin.shown(raw) };
        let mut out = vec![(s(W::CandsQPremium), coin.shown(&x.premium)), (s(W::OrdersKvLf), at_open(&x.lf)), (s(W::PlSellerDeposit), at_open(&x.deposit)), (s(W::CandsQRuling), lasts(x.ruling_window, l))];
        if let Some(q) = o.quotes.get(x.n).and_then(Option::as_ref) {
            out.push((s(W::CandsQAccept), lasts(q.offer_window, l)));
            out.push((s(W::CandsQLapse), s(lapse_word(q.lapse_default))));
            if !q.amount_cap.is_zero() {
                out.push((s(W::CandsQCap), coin.shown(&q.amount_cap.to_dec())));
            }
        }
        out
    }

    fn cand_out(&self, c: &Checkout, x: &Cand, on: bool) -> Out {
        let l = self.lang;
        let coin = c.coin(l);
        let at_open = |raw: &str| if x.priced_at_open && raw.is_empty() { say(W::CasePricedAtOpen, l).to_string() } else { coin.shown(raw) };
        let mut cells = vec![row(say(W::CandsQRuling, l), lasts(x.ruling_window, l)), row(say(W::CandsQPremium, l), coin.shown(&x.premium)), row(say(W::OrdersKvLf, l), at_open(&x.lf))];
        if !x.priced_at_open {
            cells.push(row(say(W::PlSellerDeposit, l), coin.shown(&x.deposit)));
        }
        obj(vec![
            ("addChains", list(&x.unadded, |id| obj(vec![("label", text(fill(W::LedgerAddChain, l, &[&self.name_on(*id)])))]))),
            ("cells", Out::A(cells)),
            ("choosable", Out::B(x.choosable)),
            ("guild", Out::B(x.kind == "guild")),
            ("label", text(x.label())),
            ("n", Out::N(x.n as u64)),
            ("note", text(note_of(x, l))),
            ("on", Out::B(on)),
        ])
    }

    fn opened_out(&self, c: &Checkout, o: &Opened) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let (p, coin, state) = (c.p(), c.coin(l), c.steps_state(o));
        let cands: Vec<&Cand> = if state == "due" { Vec::new() } else { o.cands.iter().collect() };
        let on = c.chosen(o).filter(|_| state != "due");
        let failed = o.steps.iter().filter(|(_, s)| matches!(s, State::Fail(..))).count();
        let summary = match state {
            "due" => s(W::PlDue),
            "fail" => format!("{} \u{b7} {failed}", s(W::PlFail)),
            "unread" => s(W::SetNotRead),
            _ => s(W::PlAllPass),
        };
        let title = c.title(l);
        let (t1, t2) = (lasts(o.t1, l), lasts(o.t2, l));
        let amount = coin.out(&o.amount);
        let n = c.orders_now();
        let total = p.order.amount;
        let total = crate::many::times(&total, n).to_dec();
        let seg = |goods: bool| match (c.text_of(goods), c.digest_of(goods)) {
            (None, _) => s(W::PlSegMissing),
            (_, Some(_)) => s(W::PlSegHeld),
            _ => s(W::GoodsTextOnBoard),
        };
        let rungs = list(o.rungs.iter().enumerate(), |(i, r)| {
            let bearer = match r.fee_bearer {
                0 => W::PlBearerBuyer,
                1 => W::PlBearerSeller,
                _ => W::PlBearerSplit,
            };
            let share = |bps: u64| if bps % 100 == 0 { format!("{}%", bps / 100) } else { format!("{}.{:02}%", bps / 100, bps % 100) };
            Out::A(vec![text(fill(W::PlRungN, l, &[&(i + 1).to_string()])), text(dot(&dot(&format!("{} {}", s(W::PlToBuyer), share(r.buyer_bps)), &format!("{} {}", s(W::PlToSeller), share(r.seller_bps))), &s(bearer))), text(r.note.clone())])
        });
        let covenant = on.filter(|x| x.kind == "guild").map(|x| {
            let rows = self.quote_rows(c, o, x);
            let (loading, body, unread) = match &x.covenant {
                None => (true, None, None),
                Some(Ok(t)) => (false, Some(t.clone()), None),
                Some(Err(e)) => (false, None, Some(dot(&s(W::PlCovenantUnread), &fault::words(e.split(" \u{b7} ").next().unwrap_or(e), "", l).0))),
            };
            obj(vec![("loading", Out::B(loading)), ("rows", if body.is_some() { Out::A(rows.into_iter().map(|(k, v)| row(k, v)).collect()) } else { Out::Null }), ("text", maybe(body, text)), ("unread", maybe(unread, text))])
        });
        let quote = |x: &Cand| o.quotes.get(x.n).and_then(Option::as_ref);
        let lapses = list(&cands, |x| obj(vec![("n", Out::N(x.n as u64)), ("word", text(quote(x).map(|q| s(lapse_word(q.lapse_default))).unwrap_or_default()))]));
        let payout = {
            let y = &c.payout;
            let why = match y.why {
                Some("bad" | "own") => Some(s(W::PlKeyPayoutBad)),
                Some(_) => Some(s(W::PlKeyNoPayout)),
                None => None,
            };
            obj(vec![("accepted", text(y.accepted.clone().unwrap_or_default())), ("next", if y.why == Some("bad") { text(s(W::ErrEVAULTADDRESSNext)) } else { Out::Null }), ("value", text(y.value.clone())), ("why", maybe(why, text))])
        };
        let signed = matches!(c.sign, Sign::Done { .. });
        let (at, why, above) = match self.ready_to_sign() {
            _ if signed => ("", s(W::PlSignedUnpaid), false),
            Err("checks") => ("checks", if state == "due" { s(W::PlDue) } else if state == "unread" { s(W::SetNotRead) } else { s(W::PlKeyFailed) }, false),
            Err("cands") => ("cands", s(W::PlKeyNoPick), false),
            Err("payout") => ("payout", s(if c.payout.why.is_some_and(|w| w != "empty") { W::PlKeyPayoutBad } else { W::PlKeyNoPayout }), false),
            Err(_) => ("", String::new(), false),
            Ok(()) if !self.trading() => ("", String::new(), true),
            Ok(()) => ("", String::new(), false),
        };
        let enabled = self.ready_to_sign().is_ok() && self.trading() && !signed;
        let mine = self.unpaid_here().filter(|_| !c.fresh());
        let again = mine.map(|x| obj(vec![("head", text(fill(W::PlAgainHead, l, &[&x.number()])))]));
        let full = self.full_here();
        let ship = c.ship;
        let ship_to = ship.filter(|x| *x).and_then(|_| self.ship_book().default_one().map(|k| obj(vec![("label", text(k.address.label.clone())), ("line", text(k.address.town(eravon_web_post::ship::Says::tongue(&l))))])));
        let reads = self.site.as_ref().and_then(|s| s.chain(p.chain_id)).map_or(0, |_| self.nodes_on(p.chain_id).len());
        obj(vec![
            ("again", maybe(again, |x| x)),
            ("amount", amount.clone()),
            ("backRefused", Out::B(c.back_refused)),
            ("cands", list(&cands, |x| self.cand_out(c, x, on.is_some_and(|y| y.n == x.n)))),
            ("fuel", self.offered_out()),
            ("confirm", maybe(on.filter(|x| x.choosable), |x| self.confirm_out(c, o, x, &title))),
            ("count", Out::N(n)),
            ("countBad", Out::B(c.count_bad)),
            ("countMax", Out::N(c.count_top())),
            ("covenant", maybe(covenant, |x| x)),
            ("described", obj(vec![("delivery", text(seg(false))), ("goods", text(seg(true))), ("page", maybe(c.text_of(true).and_then(|t| page_in(&t)), text))])),
            ("followUnread", if let Follow::Unread(_) = &c.follow { obj(vec![("head", text(s(W::ErrEFOLLOWUNREAD))), ("next", text(s(W::ErrEFOLLOWUNREADNext)))]) } else { Out::Null }),
            ("followed", if let Follow::On(n) = &c.follow { text(fill(W::PlFollowed, l, &[&n.to_string()])) } else { Out::Null }),
            ("held", text(match &c.sign {
                Sign::Done { ids, .. } => ids.first().and_then(|id| self.booked(id)).map(|x| x.id.to_ascii_lowercase()).unwrap_or_default(),
                _ => mine.map(|x| x.id.to_ascii_lowercase()).unwrap_or_default(),
            })),
            ("heldUnread", Out::Null),
            ("lapses", lapses),
            ("maxSaid", Out::B(c.over_cap)),
            ("network", text(self.name_on(p.chain_id))),
            ("oldHeld", maybe(full, |x| text(fill(W::PlHerePaidFull, l, &[&x.number()])))),
            ("oldHeldOrder", maybe(full, |x| obj(vec![("instance", text(x.id.to_ascii_lowercase()))]))),
            ("oneOnly", Out::B(c.one_only())),
            ("payKey", obj(vec![("at", text(at)), ("enabled", Out::B(enabled)), ("saidAbove", Out::B(above)), ("why", text(why)), ("word", text(s(if signed { W::PlSignedUnpaid } else { W::PhoneSignOrder })))])),
            ("payout", payout),
            ("reads", obj(vec![("answered", Out::N(reads as u64)), ("asked", Out::N(reads as u64))])),
            ("rungs", rungs),
            ("sameSeries", text(o.series_held.clone().unwrap_or_default().to_ascii_lowercase())),
            ("seeking", Out::B(c.follow == Follow::Seeking)),
            ("seller", text(o.seller_key.to_ascii_lowercase())),
            ("sellerShort", text(short(&o.seller_key))),
            ("ship", maybe(ship, Out::B)),
            ("shipTo", maybe(ship_to, |x| x)),
            ("signedHere", Out::B(signed)),
            ("steps", c.steps_out(o, l)),
            ("stepsState", text(state)),
            ("stepsSummary", text(summary)),
            ("store", Out::B(!self.place.blocked)),
            ("t1", text(t1.clone())),
            ("t2", text(t2.clone())),
            ("terms", obj(vec![("human", text(dot(&format!("{} {t1}", s(W::GoodsT1)), &format!("{} {t2}", s(W::GoodsT2))))), ("text", text(p.terms_text.clone()))])),
            ("title", text(title.clone())),
            ("total", coin.out(&total)),
        ])
    }

    fn confirm_out(&self, c: &Checkout, o: &Opened, x: &Cand, title: &str) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let coin = c.coin(l);
        let lapse = o.quotes.get(x.n).and_then(Option::as_ref).map(|q| s(lapse_word(q.lapse_default))).unwrap_or_default();
        let n = c.orders_now();
        let mut rows = vec![row(s(W::PlTitle), title)];
        if n > 1 {
            rows.extend([row(s(W::PlQuantity), n.to_string()), row(s(W::PlPerOrder), coin.shown(&o.amount)), row(s(W::TrTotal), coin.shown(&crate::many::times(&c.p().order.amount, n).to_dec()))]);
        }
        let per = |w: W| if n > 1 { dot(say(w, l), say(W::PlPerOrder, l)) } else { s(w) };
        rows.extend([
            row(s(W::GoodsT1), dot(&lasts(o.t1, l), &format!("{} {}", s(W::GoodsT2), lasts(o.t2, l)))),
            row(s(W::PlPickedCand), self.who(x)),
            row(s(W::CandsQLapse), lapse),
            row(s(W::SetNetwork), self.name_on(c.p().chain_id)),
            row(per(W::CandsQPremium), fill(W::FeeBySeller, l, &[&coin.shown(&x.premium)])),
        ]);
        if x.priced_at_open {
            rows.push(row(per(W::OrdersKvLf), s(W::PlPricedAtOpen)));
        } else {
            rows.push(row(per(W::OrdersKvLf), fill(W::PlFeeLfNote, l, &[&coin.shown(&x.lf)])));
            rows.push(row(per(W::PlSellerDeposit), fill(W::PlDepositSay, l, &[&coin.shown(&x.deposit)])));
        }
        if c.ship == Some(true) {
            rows.push(row(s(W::ShipOne), self.ship_book().default_one().map(|k| k.address.label.clone()).unwrap_or_default()));
        }
        let mut raw = vec![row(s(W::OrdersAmount), coin.full(&o.amount)), row(s(W::AmtRaw), o.amount.clone()), row(s(W::IdSeatAuthor), o.seller_key.to_ascii_lowercase()), row(s(W::PlPayout), c.payout.accepted.clone().unwrap_or_default())];
        if let Some(b) = &c.back {
            rows.push(row(s(if n > 1 { W::PlBackAll } else { W::PlBackRow }), host_of(b)));
            raw.push(row(s(W::PlBackRow), b.clone()));
        }
        obj(vec![("covenant", Out::B(x.kind == "guild")), ("missing", list(c.missing(l), text)), ("raw", Out::A(raw)), ("rows", Out::A(rows))])
    }

    fn doc_out(&self, c: &Checkout) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let (goods, checked) = match &c.inner {
            Inner::Doc { goods, checked } => (*goods, checked.clone()),
            _ => (true, None),
        };
        let (body, digest) = (c.text_of(goods), c.digest_of(goods));
        let held = match (&body, &digest) {
            (None, _) => W::PlSegMissing,
            (_, Some(_)) => W::PlSegHeld,
            _ => W::GoodsTextOnBoard,
        };
        let images = body.as_deref().filter(|_| goods).map(images_in).unwrap_or_default();
        let said = checked.map(|(w, name)| {
            let (ok, line) = match w {
                "check-ok" => (true, s(W::PlSegSaid)),
                "check-bad" => (false, s(W::ErrEPLSEGMENTHASH)),
                "check-unreadable" => (false, s(W::ErrEPLSEGMENTREAD)),
                "img-ok" => (true, fill(W::GoodsImageSame, l, &[&name])),
                _ => (false, s(W::ErrEGOODSIMAGEDIFFERS)),
            };
            obj(vec![("line", text(line)), ("ok", Out::B(ok))])
        });
        obj(vec![
            ("body", maybe(body.clone(), text)),
            ("checked", maybe(said, |x| x)),
            ("digest", maybe(digest, |d| obj(vec![("k", text(s(if goods { W::CaseGoodsDigest } else { W::CaseDeliveryDigest }))), ("v", text(d))]))),
            ("images", list(images, |(n, h)| obj(vec![("name", text(n)), ("sha256", text(format!("0x{h}")))]))),
            ("missing", if body.is_none() { text(s(W::CaseTermsNotHeld)) } else { Out::Null }),
            ("page", maybe(body.as_deref().filter(|_| goods).and_then(page_in), text)),
            ("pick", Out::B(body.is_none())),
            ("sub", text(dot(&s(if goods { W::PlSegGoods } else { W::GoodsDeliveryNote }), &s(held)))),
            ("title", text(c.title(l))),
        ])
    }

    fn lapse_out(&self, c: &Checkout, o: &Opened) -> Out {
        let n = if let Inner::Lapse(n) = c.inner { n } else { c.chosen(o).map_or(0, |x| x.n) };
        let Some(x) = o.cands.iter().find(|x| x.n == n).or_else(|| o.cands.first()) else { return Out::Null };
        let q = o.quotes.get(x.n).and_then(Option::as_ref);
        let law = (x.kind == "guild").then(|| match &x.covenant {
            Some(Ok(t)) => obj(vec![("text", text(t.clone())), ("unread", Out::Null)]),
            _ => obj(vec![("text", Out::Null), ("unread", Out::B(true))]),
        });
        obj(vec![
            ("c", obj(vec![
                ("address", text(x.address.to_ascii_lowercase())),
                ("choosable", Out::B(x.choosable)),
                ("guild", Out::B(x.kind == "guild")),
                ("n", Out::N(x.n as u64)),
                ("note", text(note_of(x, self.lang))),
                ("on", Out::B(c.chosen(o).is_some_and(|y| y.n == x.n))),
                ("who", text(self.who(x))),
            ])),
            ("law", maybe(law, |x| x)),
            ("quote", Out::A(self.quote_rows(c, o, x).into_iter().map(|(k, v)| row(k, v)).collect())),
            ("rows", q.map_or(Out::A(Vec::new()), |q| lapse_rows(x.kind == "guild", q.offer_window, q.ruling_window, q.lapse_default, self.lang))),
            ("state", text(if q.is_some() { "ok" } else { "unread" })),
        ])
    }

    fn history_out(&self, c: &Checkout) -> Out {
        let l = self.lang;
        let Inner::History { who, party, from } = &c.inner else { return Out::Null };
        self.history_body(c.history.get(who), who, *party, from.map(|n| n as u64), l)
    }

    pub(crate) fn history_body(&self, h: Option<&Whole>, who: &str, party: bool, from: Option<u64>, l: Lang) -> Out {
        let (state, rows, b) = match h {
            Some(Whole::Read(rows, pending)) if rows.is_empty() && !pending => ("none", Vec::new(), Out::Null),
            Some(Whole::Read(rows, _)) => ("ok", rows.iter().map(|(k, v)| row(history_word(k, l), v.clone())).collect(), Out::Null),
            Some(Whole::Failed(n, d)) => ("error", Vec::new(), fault::boxed(n, d, l)),
            _ => ("loading", Vec::new(), Out::Null),
        };
        let b = if matches!(b, Out::Null) { obj(vec![("head", text("")), ("next", text("")), ("raw", text("")), ("rawTitle", text(""))]) } else { b };
        obj(vec![
            ("body", obj(vec![("box", b), ("rows", Out::A(rows)), ("state", text(state))])),
            ("from", maybe(from, Out::N)),
            ("note", if party { text(say(W::PlHistoryParty, l)) } else { Out::Null }),
            ("title", text(dot(say(W::PlHistory, l), &short(who)))),
        ])
    }

    fn signed_out(&self, c: &Checkout) -> Out {
        let one = |id: &str| obj(vec![("number", text(self.booked(id).map(Order::number).unwrap_or_default()))]);
        let had = || c.lot.iter().map(|id| one(id)).collect::<Vec<Out>>();
        let (state, step, stop, raw, next, orders) = match &c.sign {
            Sign::No => ("signing", 0, None, None, None, Vec::new()),
            Sign::Going(n) => ("signing", *n, None, None, None, had()),
            Sign::Done { ids, short: None } => ("signed", 2, None, None, None, ids.iter().map(|id| one(id)).collect()),
            Sign::Done { ids, short: Some(n) } => ("stopped", 2, Some("deposit"), None, Some(n.clone()), ids.iter().map(|id| one(id)).collect()),
            Sign::Stopped { stop, raw } => ("stopped", 1, Some(*stop), Some(raw.clone()), None, had()),
        };
        obj(vec![("next", maybe(next, text)), ("orders", Out::A(orders)), ("raw", maybe(raw, text)), ("state", text(state)), ("step", Out::N(step.into())), ("stop", maybe(stop, text))])
    }
}

pub(crate) fn history_word(k: &str, l: Lang) -> String {
    let w = match k {
        "keys" => W::PlHistoryKeys,
        "pending" => W::IdRotStClaim,
        "docs" => W::PlHistoryDocs,
        "attempts" => W::PlHistoryAttempts,
        _ => W::PlHistoryCases,
    };
    say(w, l).into()
}

pub(crate) fn host_of(url: &str) -> String {
    url.split("://").nth(1).unwrap_or(url).split('/').next().unwrap_or_default().to_string()
}
