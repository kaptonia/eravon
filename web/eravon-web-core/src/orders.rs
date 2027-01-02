use crate::book::Order;
use crate::fault;
use crate::fmt::{dot, short, Coin};
use crate::say::{fill, list, maybe, obj, say, str_of, text, Lang, Word as W};
use crate::web::{unstored, Args, Go, How, Reply, Standing, Trouble, Web};
use eravon_buyer::deskops::buyerpage::{pre_state, BRow, Pre};
use eravon_buyer::deskops::said::Said;
use eravon_buyer::page::orders::{self as pages, Listed};
use eravon_casepost::member::Reading;
use eravon_literals::json::{Out, Raw};
use eravon_web_post::desk::At;
use eravon_orders::status::Word;
use std::collections::BTreeMap;

pub const EVERY_SECS: u64 = eravon_literals::constants::READ_REFRESH_SECS;
pub const EVERY: &str = "net-every";

pub struct ChainRead {
    pub listed: Listed,
    pub block: u64,
    pub cases: Vec<(String, Result<Option<eravon_dispute::view::PostRead>, (String, String)>)>,
    pub keys: Vec<(String, String)>,
    pub stamps: BTreeMap<u64, u64>,
}

#[derive(Default)]
pub struct Synced {
    pub read: Option<ChainRead>,
    pub said: Option<Said>,
    pub at_ms: u64,
    pub job: Option<u64>,
    pub again: bool,
    pub at: Option<At>,
}

#[derive(Clone, Debug, Default)]
pub struct Search {
    pub q: String,
    pub from: String,
    pub to: String,
    pub bad: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Import {
    pub name: Option<String>,
    pub bytes: Vec<u8>,
    pub done: bool,
    pub busy: bool,
    pub said: Option<(&'static str, String)>,
    pub chain: String,
}

#[derive(Default)]
pub struct Lists {
    pub on: BTreeMap<u64, Synced>,
    pub done_tab: bool,
    pub search: Search,
    pub acts: Search,
    pub import: Import,
    pub handled: Vec<String>,
    pub sheet: Option<String>,
}

pub struct Entry<'a> {
    pub n: usize,
    pub order: Option<&'a Order>,
    pub row: Option<&'a BRow>,
}

impl Entry<'_> {
    pub fn instance(&self) -> String {
        self.row.map(|r| r.row.instance.clone()).or_else(|| self.order.map(|o| o.pack.instance.clone())).unwrap_or_default().to_ascii_lowercase()
    }

    pub fn key(&self) -> String {
        let opened = self.row.is_some_and(|r| r.row.chain.as_ref().is_some_and(|v| v.phase != 0));
        self.order.filter(|_| !opened).map_or_else(|| self.instance(), |o| o.id.to_ascii_lowercase())
    }

    pub fn chain(&self) -> u64 {
        self.row.map(|r| r.row.chain_id).or_else(|| self.order.map(|o| o.pack.chain_id)).unwrap_or(0)
    }

    pub fn number(&self) -> String {
        eravon_literals::constants::order_number(self.chain(), &self.instance())
    }

    pub fn read_only(&self) -> bool {
        self.order.is_none()
    }

    pub fn amount(&self) -> String {
        self.row.map(|r| r.row.amount.clone()).filter(|a| !a.is_empty()).or_else(|| self.order.map(|o| o.pack.listing.order.amount.to_dec())).unwrap_or_default()
    }

    pub fn token(&self) -> String {
        self.row.map(|r| r.row.token.clone()).filter(|a| !a.is_empty()).or_else(|| self.order.map(|o| o.pack.listing.token.clone())).unwrap_or_default()
    }

    pub fn seller(&self) -> String {
        self.row.map(|r| r.seller.clone()).filter(|a| !a.is_empty()).or_else(|| self.order.map(|o| o.pack.listing.order.seller_key.clone())).unwrap_or_default().to_ascii_lowercase()
    }

    pub fn buyer(&self) -> String {
        self.order.map(|o| o.pack.receipt.buyer_key.clone()).or_else(|| self.row.map(|r| r.owner.clone())).unwrap_or_default().to_ascii_lowercase()
    }

    pub fn placed(&self) -> u64 {
        self.row.map(|r| r.row.placed).filter(|p| *p > 0).or_else(|| self.order.map(|o| o.at)).unwrap_or(0)
    }

    pub fn done(&self) -> bool {
        self.row.is_some_and(|r| eravon_orders::table::done(&r.row))
    }

    pub fn word(&self) -> Option<Word> {
        self.row.and_then(|r| r.row.status.as_ref().ok()).map(|s| s.word)
    }

    pub fn money<'a>(&self, token: &'a str, lang: Lang) -> Coin<'a> {
        Coin { chain: self.chain(), token, decimals: self.row.and_then(|r| r.row.decimals), lang }
    }
}

pub(crate) fn title_said(t: &str, l: Lang) -> String {
    if t.is_empty() { say(W::BoUntitled, l).into() } else { t.to_string() }
}

pub struct Face {
    pub kind: &'static str,
    pub word: W,
    pub shade: &'static str,
    pub turn: Option<W>,
}

const fn face(kind: &'static str, word: W, shade: &'static str, turn: Option<W>) -> Face {
    Face { kind, word, shade, turn }
}

pub fn face_of(e: &Entry<'_>, trading: bool) -> Face {
    let (you, seller, judge, any) = (Some(W::BoTurnYou), Some(W::IdSeatAuthor), Some(W::PlCands), Some(W::BoTurnAnyone));
    let Some(r) = e.row else { return face("not-synced", W::SyncNotYet, "grey", None) };
    let budget = r.budget.as_ref().and_then(|b| b.as_ref().ok());
    if let Some(Err(_)) = &r.budget {
        return face("budget-fail", W::OrdersWordAwaitPay, "blue", None);
    }
    match pre_state(r) {
        Some(Pre::RevokedOpen) => return face("revoked-open", W::BoStateRevokedOpen, "warn", you),
        Some(Pre::LapsedOpen) => return face("lapsed-open", W::BoStateLapsedOpen, "warn", you),
        Some(Pre::StageOff) => return face("stage-off", W::BoStateStageOff, "warn", you),
        Some(Pre::Ended(Word::Revoked)) => return face("ended", W::PlRevoked, "grey", None),
        Some(Pre::Ended(_)) => return face("ended", W::OrdersStateExpired, "grey", None),
        Some(Pre::AwaitOpen) => return face("wait-open", W::OrdersStateReady, "warn", seller),
        Some(Pre::AwaitPay) => {
            let b = budget.filter(|b| b.deposit_short || !b.payable);
            return match b {
                Some(b) if !b.payable => face("short-old", W::OrdersWordAwaitPay, "blue", None),
                Some(_) => face("short-deposit", W::OrdersWordAwaitPay, "blue", seller),
                None if !trading => face("trading-off", W::OrdersWordAwaitPay, "blue", you),
                None if budget.is_some_and(|b| b.have != "0") => face("pay-part", W::OrdersWordAwaitPay, "blue", you),
                None => face("pay", W::OrdersWordAwaitPay, "blue", you),
            };
        }
        None => {}
    }
    match r.row.status.as_ref().map(|s| s.word) {
        Err((n, _)) if eravon_watch::act::unread(n) => face("not-synced", W::SyncNotYet, "grey", None),
        Err(_) => face("unknown", W::OrdersStateUnread, "bad", None),
        Ok(w) => match w {
            Word::AwaitPay | Word::Reading => face("pay", W::OrdersWordAwaitPay, "blue", you),
            Word::Opening | Word::PaidAwaitOpen | Word::AwaitDeploy => face("wait-open", W::OrdersStateReady, "warn", seller),
            Word::AwaitAccept => face("await-accept", W::OrdersWordAwaitAccept, "ok", judge),
            Word::AwaitRedraw => face("await-redraw", W::OrdersFacePendingRedraw, "warn", judge),
            Word::AwaitDelivery => face("await-delivery", W::OrdersWordAwaitDelivery, "ok", seller),
            Word::AwaitConfirm => face("await-confirm", W::OrdersWordAwaitConfirm, "ok", you),
            Word::ConfirmHanded => face("confirm-handed", W::OrdersWordConfirmHanded, "ok", seller),
            Word::ConfirmPassed => face("confirm-passed", W::OrdersWordConfirmPassed, "warn", any),
            Word::Disputed => face("disputed", W::OrdersWordDisputed, "warn", judge),
            Word::JudgeOverdue => face("judge-overdue", W::OrdersWordJudgeOverdue, "warn", any),
            Word::DeliveryOverdue => face("delivery-overdue", W::OrdersWordDeliveryOverdue, "warn", any),
            Word::AcceptOverdue => face("accept-overdue", W::OrdersWordAcceptOverdue, "warn", any),
            Word::Completed => face("completed", W::Done, "grey", None),
            Word::Ruled => face("ruled", W::OrdersWordRuled, "grey", None),
            Word::Settled => face("settled", W::OrdersWordSettled, "grey", None),
            Word::Refunded => face("refunded", W::OrdersWordRefunded, "grey", None),
            Word::Lapsed => face("lapsed", W::OrdersWordLapsed, "grey", None),
            Word::Expired => face("expired", W::OrdersStateExpired, "grey", None),
            Word::Cancelled => face("cancelled", W::OrdersStateCancelled, "grey", None),
            Word::Revoked => face("ended", W::PlRevoked, "grey", None),
        },
    }
}

pub(crate) fn event(name: &str) -> (W, &'static str) {
    match name {
        "Opened" => (W::OrdersEvOpened, "wallet"),
        "Seated" => (W::OrdersEvSeated, "user"),
        "PanelFrozen" => (W::OrdersEvPanelFrozen, "user"),
        "DrawArmed" => (W::OrdersEvDrawArmed, "user"),
        "Priced" => (W::OrdersEvPriced, "scale"),
        "Pulled" => (W::OrdersEvBonded, "wallet"),
        "DeliveryClaimed" => (W::OrdersEvDeliveryClaimed, "box"),
        "Disputed" => (W::OrdersEvDisputed, "alert"),
        "Committed" => (W::OrdersEvCommitted, "attach"),
        "Confirmed" => (W::OrdersEvConfirmed, "check"),
        "Closed" => (W::OrdersEvClosed, "check-circle"),
        "Ruled" => (W::OrdersEvRuled, "scale"),
        "Settled" => (W::OrdersEvSettled, "check"),
        "Lapsed" => (W::OrdersEvLapsed, "clock"),
        "Refunded" => (W::OrdersWordRefunded, "wallet"),
        "Swept" => (W::OrdersEvSwept, "wallet"),
        _ => (W::OrdersEvOther, "clock"),
    }
}

fn day(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}

impl Search {
    fn takes(&mut self, args: &Raw) -> bool {
        if let Some(q) = str_of(args, "q") {
            self.q = q.trim().to_string();
        }
        if args.get("from").is_some() || args.get("to").is_some() {
            let one = |k| str_of(args, k).unwrap_or_default().trim().to_string();
            let (from, to) = (one("from"), one("to"));
            if (!from.is_empty() && !day(&from)) || (!to.is_empty() && !day(&to)) || (!from.is_empty() && !to.is_empty() && from > to) {
                self.bad = true;
                return false;
            }
            (self.from, self.to) = (from, to);
        }
        self.bad = false;
        true
    }

    fn hits(&self, said: &str, on: &str) -> bool {
        (self.q.is_empty() || said.to_lowercase().contains(&self.q.to_lowercase())) && (self.from.is_empty() || *on >= *self.from) && (self.to.is_empty() || *on <= *self.to)
    }

    fn range(&self, l: Lang) -> String {
        let word = |d: &str| {
            let month = d.get(5..7).and_then(|m| m.parse::<usize>().ok()).and_then(|m| say(W::MonthsShort, l).split(' ').nth(m.checked_sub(1)?)).unwrap_or_default().to_string();
            fill(W::DayOfMonth, l, &[&month, d.get(8..10).unwrap_or_default().trim_start_matches('0')])
        };
        match (self.from.is_empty(), self.to.is_empty()) {
            (false, false) => fill(W::DateRangeSpan, l, &[&word(&self.from), &word(&self.to)]),
            (false, true) => fill(W::DateRangeFrom, l, &[&word(&self.from)]),
            (true, false) => fill(W::DateRangeTo, l, &[&word(&self.to)]),
            _ => String::new(),
        }
    }

    fn out(&self, l: Lang, mut more: Vec<(&'static str, Out)>) -> Out {
        let said = self.bad.then(|| obj(vec![("bad", Out::B(true)), ("detail", text("")), ("head", text(say(W::DateRangeTitle, l))), ("next", text(""))]));
        let mut m = vec![("from", text(self.from.clone())), ("q", text(self.q.clone())), ("range", text(self.range(l))), ("said", maybe(said, |x| x)), ("to", text(self.to.clone()))];
        m.append(&mut more);
        obj(m)
    }
}

const PAGES: [&str; 6] = ["home", "alerts", "acts", "act-sheet", "orders", "order-import"];

impl Web {
    pub(crate) fn entries(&self) -> Vec<Entry<'_>> {
        let rows: Vec<&BRow> = self.lists.on.values().filter_map(|s| s.read.as_ref()).flat_map(|r| r.listed.rows.iter()).collect();
        let is = |r: &BRow, o: &Order| r.row.chain_id == o.pack.chain_id && r.row.instance.eq_ignore_ascii_case(&o.pack.instance);
        let mut out: Vec<Entry<'_>> = self.book.iter().map(|o| Entry { n: 0, order: Some(o), row: rows.iter().find(|r| is(r, o)).copied() }).collect();
        let mut more: Vec<&BRow> = rows.iter().copied().filter(|r| !self.book.iter().any(|o| is(r, o))).collect();
        more.sort_by_key(|r| r.row.instance.to_ascii_lowercase());
        out.extend(more.into_iter().map(|r| Entry { n: 0, order: None, row: Some(r) }));
        out.iter_mut().enumerate().for_each(|(n, e)| e.n = n);
        out
    }

    pub(crate) fn every_secs(&self) -> u64 {
        self.shelf.get(EVERY).and_then(|b| std::str::from_utf8(b).ok()).and_then(|s| s.trim().parse().ok()).unwrap_or(EVERY_SECS)
    }

    pub(crate) fn sells(&self) -> Vec<u64> {
        self.site.as_ref().map(|s| s.chains.iter().filter(|c| c.sells).map(|c| c.id).collect()).unwrap_or_default()
    }

    pub(crate) fn sync(&mut self, anew: bool) {
        if self.standing() != Standing::Open {
            return;
        }
        for chain in self.sells() {
            let old = self.lists.on.get(&chain);
            let fresh = old.is_some_and(|s| s.at_ms > 0 && self.now_ms.saturating_sub(s.at_ms) < 5_000);
            if self.runs(old.and_then(|s| s.job)) {
                if let Some(s) = self.lists.on.get_mut(&chain).filter(|_| anew) {
                    s.again = true;
                }
                continue;
            }
            if fresh && !anew && !self.not_read_yet(chain) {
                continue;
            }
            self.sync_one(chain);
        }
    }

    pub(crate) fn syncs(&self, chain: u64) -> bool {
        self.lists.on.get(&chain).is_some_and(|s| s.again || self.runs(s.job))
    }

    pub(crate) fn not_read_yet(&self, chain: u64) -> bool {
        let Some(r) = self.lists.on.get(&chain).and_then(|s| s.read.as_ref()) else { return false };
        let mine = self.buys_on(chain);
        self.book.iter().filter(|o| o.pack.chain_id == chain && mine.iter().any(|b| b.eq_ignore_ascii_case(&o.pack.receipt.buyer_key))).any(|o| !r.listed.rows.iter().any(|x| x.row.instance.eq_ignore_ascii_case(&o.pack.instance)))
    }

    fn sync_one(&mut self, chain: u64) {
        let Some(on) = self.on(chain) else { return };
        let (kept, orders) = (self.kept_on(chain), self.held_on(chain));
        let mail = self.mail().is_some_and(|m| m.on);
        let all: Vec<(String, String)> = self.buys_on(chain).into_iter().map(|b| (self.acts_for(chain, &b).unwrap_or_else(|| b.clone()), b)).collect();
        let at = self.house().map(|h| h.begins(self.now_ms));
        let job = self.read(move || read_all(&on, &all, &kept, &orders, mail), move |w, said| w.synced(chain, at, said));
        self.lists.on.entry(chain).or_default().job = Some(job);
    }

    pub(crate) fn sync_asked(&mut self) {
        let Some(h) = self.house() else { return };
        for chain in h.needs() {
            if self.syncs(chain) {
                continue;
            }
            if self.standing() == Standing::Open && self.sells().contains(&chain) {
                self.sync_one(chain);
            }
            if !self.syncs(chain) {
                h.tried(chain, h.begins(self.now_ms));
            }
        }
    }

    fn synced(&mut self, chain: u64, at: Option<At>, said: Option<Result<ChainRead, Said>>) {
        let now_ms = self.now_ms;
        let s = self.lists.on.entry(chain).or_default();
        (s.job, s.at_ms) = (None, now_ms);
        match said.unwrap_or_else(|| Err(Said::bad("E_CHAIN_UNREAD", ""))) {
            Ok(r) => {
                s.said = r.listed.unscanned.clone();
                (s.read, s.at) = (Some(r), at);
            }
            Err(e) => s.said = Some(e),
        }
        if std::mem::take(&mut s.again) {
            self.sync_one(chain);
        }
        self.told_house(chain);
        if let Some((h, at)) = self.house().zip(at) {
            h.tried(chain, at);
        }
        self.draws();
        self.weighs_again(chain);
        self.proofs_read(chain);
        self.clears_sent(chain);
        let marks: Vec<(String, bool, bool)> = self.entries().iter().filter_map(|e| {
            let (o, r) = (e.order?, e.row?);
            let paid = r.budget.as_ref().is_some_and(|b| b.as_ref().is_ok_and(|b| b.paid())) || r.row.chain.as_ref().is_some_and(|v| v.phase != 0);
            Some((o.id.clone(), paid, eravon_orders::table::done(&r.row)))
        }).collect();
        for (id, paid, done) in marks {
            let seen = self.seen.entry(id).or_default();
            (seen.paid, seen.done) = (paid, done);
        }
        self.stop_lists();
    }

    fn told_house(&self, chain: u64) {
        let Some((h, (r, at))) = self.house().zip(self.lists.on.get(&chain).and_then(|s| s.read.as_ref().zip(s.at))) else { return };
        for (owner, k) in &r.keys {
            h.key_read(owner, chain, k, r.block, at);
        }
        for o in self.book.iter().filter(|o| o.pack.chain_id == chain) {
            let Some((_, Ok(Some(p)))) = r.cases.iter().find(|(i, _)| i.eq_ignore_ascii_case(&o.pack.instance)) else { continue };
            let Some(case) = eravon_casepost::letter::Case::new(chain, &o.pack.instance, &o.pack.case_id) else { continue };
            let reading = Reading { case: case.clone(), roles: p.roles.clone(), parties: p.parties.clone(), seats: p.seats.clone(), current: p.current.clone() };
            let Ok(members) = reading.members() else { continue };
            let row = r.listed.rows.iter().find(|x| x.row.instance.eq_ignore_ascii_case(&o.pack.instance));
            let opened = row.and_then(|x| x.row.block).and_then(|b| r.stamps.get(&b).copied());
            let judge = p.seats.last().map(|s| s.judge.clone()).unwrap_or_default();
            h.case_read(&case, eravon_web_post::desk::Case { title: title_said(&o.title(), self.lang), members, phase: p.phase, judge, block: r.block, opened }, at);
        }
    }

    pub(crate) fn next_sync(&self) -> Option<u64> {
        if self.standing() != Standing::Open || self.sells().is_empty() {
            return None;
        }
        let every = self.every_secs() * 1_000;
        let seen = PAGES.iter().chain(&["order", "msg-inbox", "chat"]).any(|p| self.is_here(p));
        let last = self.lists.on.values().map(|s| s.at_ms).max().filter(|t| *t > 0);
        (every > 0 && seen).then_some(()).and(last).filter(|_| !self.lists.on.values().any(|s| self.runs(s.job))).map(|t| t + every)
    }

    pub(crate) fn synced_at(&self) -> u64 {
        self.lists.on.values().map(|s| s.at_ms).max().unwrap_or(0) / 1_000
    }

    pub(crate) fn sync_state(&self) -> (&'static str, String) {
        let running = self.lists.on.values().any(|s| self.runs(s.job));
        let last = self.lists.on.values().map(|s| s.at_ms).max().unwrap_or(0);
        let any = self.lists.on.values().any(|s| s.read.is_some());
        let failed = self.lists.on.values().any(|s| s.said.is_some());
        let state = if running { "syncing" } else if failed { "failed" } else if any { "done" } else { "never" };
        (state, if last == 0 { String::new() } else { crate::when::minute(last / 1_000) })
    }

    pub(crate) fn nodes_out(&self) -> Out {
        let one = |c: &crate::site::Chain| {
            let s = self.lists.on.get(&c.id);
            let name = s.and_then(|s| s.said.as_ref()).map(|x| x.name.as_str());
            let state = match name {
                None => "ok",
                Some("E_CHAIN_DISAGREE") => "disagree",
                Some("E_CHAIN_UNREAD") => "partial",
                Some(_) => "down",
            };
            obj(vec![("name", text(c.name.clone())), ("state", text(state))])
        };
        self.site.as_ref().map_or(Out::A(Vec::new()), |s| list(s.chains.iter().filter(|c| self.lists.on.contains_key(&c.id)), one))
    }

    pub(crate) fn arrive_orders(&self, screen: &str, asked: &str) -> Option<(&'static str, &'static str)> {
        let to = PAGES.into_iter().find(|s| *s == screen)?;
        if to == "act-sheet" && self.act_rows(&Search::default()).is_empty() {
            return Some(("acts", self.orders_sub("acts", "")));
        }
        Some((to, self.orders_sub(to, asked)))
    }

    pub(crate) fn settle_orders(&mut self, screen: &str, with: &Args) {
        if screen == "orders" && self.at("orders") == "done" {
            self.lists.done_tab = true;
        }
        if screen == "acts" {
            self.lists.acts = Search { from: with.from.clone().filter(|d| day(d)).unwrap_or_default(), ..Search::default() };
        }
        if screen == "act-sheet" {
            self.lists.sheet = with.p.clone();
        }
        if screen == "order-import" {
            self.lists.import = Import::default();
        }
        if PAGES.contains(&screen) || ["order", "msg-inbox", "chat"].contains(&screen) {
            self.sync(false);
        }
    }

    pub(crate) fn orders_sub(&self, screen: &str, asked: &str) -> &'static str {
        let (sync, _) = self.sync_state();
        let any = self.lists.on.values().any(|s| s.read.is_some());
        let bad = self.lists.on.values().filter_map(|s| s.said.as_ref()).next();
        match screen {
            "home" => match sync {
                _ if self.handed.is_none() => "backup-due",
                _ if self.orders_unfiled() > 0 => "backup-stale",
                "syncing" if !any => "loading",
                "never" => "never",
                "failed" if bad.is_some_and(|x| x.name == "E_CHAIN_DISAGREE") => "disagree",
                "failed" if self.lists.on.values().any(|s| s.said.is_none() && s.read.is_some()) => "chain-short",
                "failed" => "sync-fail",
                "syncing" => "syncing",
                _ if self.entries().is_empty() => "empty",
                _ => "ready",
            },
            "alerts" => match sync {
                "syncing" if !any => "loading",
                "never" => "unread",
                "failed" if !any => "fail",
                _ if self.notes().is_empty() => "empty",
                _ => "ready",
            },
            "acts" => {
                if self.lists.acts.bad {
                    "bad-range"
                } else if self.act_rows(&self.lists.acts).is_empty() {
                    "empty"
                } else if !self.lists.acts.q.is_empty() {
                    "query"
                } else if !self.lists.acts.from.is_empty() || !self.lists.acts.to.is_empty() {
                    "ranged"
                } else {
                    "ready"
                }
            }
            "act-sheet" => "ready",
            "order-import" => {
                let i = &self.lists.import;
                match (&i.said, i.busy, i.done, &i.name) {
                    (Some((k, _)), ..) => k,
                    (_, true, ..) => "busy",
                    (_, _, true, _) => "done",
                    (.., Some(_)) => "picked",
                    _ => "idle",
                }
            }
            _ => {
                let s = &self.lists.search;
                let none = self.entries().is_empty();
                let running = self.lists.on.values().any(|s| self.runs(s.job));
                if s.bad {
                    "search-bad"
                } else if running && none && !any {
                    "loading"
                } else if none && bad.is_some() && !any {
                    "fail"
                } else if none {
                    "empty"
                } else if !s.q.is_empty() {
                    if self.shown_entries().iter().any(|e| e.done() == self.lists.done_tab) { "query" } else { "query-none" }
                } else if !s.from.is_empty() || !s.to.is_empty() {
                    "ranged"
                } else if bad.is_some() {
                    "scan-fail"
                } else if self.lists.done_tab || asked == "orders.done" {
                    "done"
                } else {
                    "active"
                }
            }
        }
    }

    fn shown_entries(&self) -> Vec<Entry<'_>> {
        let s = &self.lists.search;
        let mut all: Vec<Entry<'_>> = self.entries().into_iter().filter(|e| s.hits(&format!("{} {} {}", self.title_of(e), e.number(), e.seller()), &crate::when::day_here(e.placed()))).collect();
        all.sort_by_key(|e| std::cmp::Reverse(e.placed()));
        all
    }

    pub(crate) fn title_of(&self, e: &Entry<'_>) -> String {
        let t = e.order.map(Order::title).filter(|t| !t.is_empty()).unwrap_or_default();
        let t = if t.is_empty() && e.order.is_some_and(|o| o.pack.listing.terms.block.get("goodsHash").is_some()) { say(W::PlGoodsPrivate, self.lang).to_string() } else { title_said(&t, self.lang) };
        match e.row.and_then(|r| r.row.series.as_ref()) {
            Some(s) => fill(W::OrdersSeriesStage, self.lang, &[&t, &s.stage.to_string(), &s.stages.to_string()]),
            None => t,
        }
    }

    pub(crate) fn opens_order(&mut self, instance: &str) -> Reply {
        let Some(n) = self.entries().iter().find(|e| e.instance().eq_ignore_ascii_case(instance) || e.key().eq_ignore_ascii_case(instance)).map(|e| e.n) else {
            let sub = self.orders_sub("orders", "");
            return self.go("orders", sub, How::Push, Args::default()).failed();
        };
        let with = Args { n: (n > 0).then_some(n as u64), ..Args::default() };
        self.order_n = n;
        let sub = self.order_sub("order");
        self.sync(false);
        self.go("order", sub, How::Push, with)
    }

    pub(crate) fn listing(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        if self.standing() != Standing::Open {
            return None;
        }
        let again = |w: &mut Web, to: &'static str| {
            let sub = w.orders_sub(to, "");
            Some(Go::Done(w.go(to, sub, How::Replace, Args::default())))
        };
        match (here, name) {
            ("home" | "alerts" | "orders", "refresh") | ("orders", "web-scan") => {
                self.fetch_agents();
                self.sync(true);
                again(self, PAGES.into_iter().find(|p| *p == here)?)
            }
            ("home" | "alerts", "home-order") | ("orders", "bo-open") => {
                let at = str_of(args, "instance")?;
                Some(Go::Done(self.opens_order(&at)))
            }
            ("alerts", "note-handle") => {
                self.lists.handled.push(str_of(args, "key")?);
                again(self, "alerts")
            }
            ("acts", "home-acts") => {
                let ok = self.lists.acts.takes(args);
                let sub = self.orders_sub("acts", "");
                let r = self.go("acts", sub, How::Replace, Args::default());
                Some(Go::Done(if ok { r } else { r.failed() }))
            }
            ("orders", "bo-list-tab") => {
                self.lists.done_tab = str_of(args, "v").as_deref() == Some("done");
                if let Some(q) = str_of(args, "q") {
                    self.lists.search.q = q;
                }
                again(self, "orders")
            }
            ("orders", "bo-search") => {
                let ok = self.lists.search.takes(args);
                let sub = self.orders_sub("orders", "");
                let r = self.go("orders", sub, How::Replace, Args::default());
                Some(Go::Done(if ok { r } else { r.failed() }))
            }
            ("order-import", "pl-file") => {
                let (named, bytes) = self.take_file(args)?;
                self.lists.import = Import { name: Some(str_of(args, "name").unwrap_or(named)), bytes, ..Import::default() };
                again(self, "order-import")
            }
            ("order-import", "pl-import") => self.imports(),
            _ => None,
        }
    }

    fn imports(&mut self) -> Option<Go> {
        let bytes = self.lists.import.bytes.clone();
        let refuse = |w: &mut Web, kind: &'static str, raw: String| {
            w.lists.import.said = Some((kind, raw));
            Some(Go::Done(w.go("order-import", kind, How::Replace, Args::default()).failed()))
        };
        let pack = match std::str::from_utf8(&bytes).map_err(|_| "E_CANON_UTF8".to_string()).and_then(|t| eravon_link::pack::pack(t.as_bytes()).map_err(|f| f.token.name().to_string())) {
            Ok(p) => p,
            Err(e) => return refuse(self, "fail-file", e),
        };
        if !self.site.as_ref().is_some_and(|s| s.chain(pack.chain_id).is_some()) {
            self.lists.import.chain = crate::site::chain_name(pack.chain_id);
            return refuse(self, "fail-chain", format!("E_CHAIN_NOT_ADDED\nchainId {}", pack.chain_id));
        }
        if !self.buyers().iter().any(|a| a.eq_ignore_ascii_case(&pack.receipt.buyer_key)) {
            return refuse(self, "fail-foreign", "E_P4_FOREIGN_KEY".into());
        }
        self.lists.import.busy = true;
        self.set("order-import", "busy");
        Some(self.bringing(bytes, move |w, took| {
            w.lists.import.busy = false;
            Go::Done(match took {
                Ok(()) => {
                    w.lists.import.done = true;
                    w.sync(true);
                    w.go("order-import", "done", How::Replace, Args::default())
                }
                Err(Trouble { code, .. }) if code == "E_WEB_STORE" => {
                    w.go("order-import", "picked", How::Replace, Args::default()).trouble(unstored())
                }
                Err(t) => {
                    w.lists.import.said = Some(("fail-file", format!("{}\n{}", t.code, t.detail)));
                    w.go("order-import", "fail-file", How::Replace, Args::default()).failed()
                }
            })
        }))
    }

    fn row_out(&self, e: &Entry<'_>, whole: bool) -> Out {
        let l = self.lang;
        let f = face_of(e, self.trading());
        let token = e.token();
        let coin = e.money(&token, l);
        let deadline = e.row.map_or_else(|| e.order.map_or(0, |o| eravon_orders::table::open_until(&o.pack)), |r| r.row.deadline);
        let mut m = vec![
            ("amount", coin.out(&e.amount())),
            ("deadline", text(if deadline == 0 || e.done() { String::new() } else { crate::when::minute(deadline) })),
            ("deadlineSecs", if e.done() { Out::Null } else { crate::when::secs(deadline) }),
            ("instance", text(e.key())),
            ("name", text(self.title_of(e))),
            ("past", if e.row.is_some_and(|r| r.row.past) { text(say(W::OrdersPastPill, l)) } else { Out::Null }),
            ("readOnly", Out::B(e.read_only())),
            ("say", text(say(f.word, l))),
            ("shade", text(f.shade)),
        ];
        if whole {
            let offer = e.row.and_then(|r| r.offers.until);
            m.extend([("day", text(crate::when::day_here(e.placed()))), ("daySecs", crate::when::secs(e.placed())), ("done", Out::B(e.done())), ("number", text(e.number())), ("offer", if offer.is_some() { text(say(W::BoOfferHere, l)) } else { Out::Null }), ("seller", text(short(&e.seller())))]);
        } else {
            m.push(("turn", text(f.turn.map(|w| say(w, l)).unwrap_or_default())));
        }
        obj(m)
    }

    fn notes(&self) -> Vec<Note> {
        let l = self.lang;
        self.entries().iter().filter(|e| !e.read_only()).filter_map(|e| {
            let f = face_of(e, self.trading());
            let r = e.row?;
            let at = |t: u64| crate::when::minute(t);
            let token = e.token();
            let coin = e.money(&token, l);
            let b = r.budget.as_ref().and_then(|b| b.as_ref().ok());
            let (kind, words, arg, keeps) = match f.kind {
                "pay" | "pay-part" => ("pay", [W::PhoneBhNotePay, W::BhNotePay], coin.shown(&b.map(|b| b.owe.clone()).unwrap_or_default()), false),
                "wait-open" => ("deploy", [W::PhoneBhNotePaid, W::BhNotePaid], String::new(), true),
                "lapsed-open" | "revoked-open" => ("expire", [W::BhNoteExpired, W::BhNoteExpired], String::new(), false),
                "await-redraw" => ("redraw", [W::PhoneBhNoteRedraw, W::BhNoteRedraw], at(r.row.deadline), false),
                "await-confirm" => ("confirm", [W::PhoneBhNoteConfirm, W::BhNoteConfirm], at(r.row.deadline), false),
                "confirm-passed" => ("overdue", [W::PhoneBhNoteConfirmPassed, W::BhNoteConfirmPassed], at(r.row.deadline), false),
                "delivery-overdue" => ("overdue", [W::PhoneBhNoteDeliveryOverdue, W::BhNoteDeliveryOverdue], at(r.row.deadline), false),
                "accept-overdue" => ("overdue", [W::PhoneBhNoteAcceptOverdue, W::BhNoteAcceptOverdue], at(r.row.deadline), false),
                "disputed" => ("disputed", [W::PhoneBhNoteDisputed, W::BhNoteDisputed], at(r.row.deadline), false),
                _ => return None,
            };
            let name = self.title_of(e);
            let arg_is_time = !matches!(kind, "pay" | "deploy" | "expire");
            let key = format!("{kind}:{}", e.key());
            (!self.lists.handled.contains(&key)).then(|| Note { key, kind, name, arg, words, instance: e.key(), keeps, until: if arg_is_time { r.row.deadline } else { 0 } })
        }).collect()
    }

    fn act_rows(&self, s: &Search) -> Vec<Act> {
        let l = self.lang;
        let mut all: Vec<Act> = Vec::new();
        for read in self.lists.on.values().filter_map(|s| s.read.as_ref()) {
            for e in self.entries().iter().filter(|e| e.row.is_some_and(|r| read.listed.rows.iter().any(|x| std::ptr::eq(x, r)))) {
                let Some(v) = e.row.and_then(|r| r.row.chain.as_ref()) else { continue };
                let name = self.title_of(e);
                for ev in &v.events {
                    let (w, icon) = event(&ev.name);
                    let at = read.stamps.get(&ev.block).copied().unwrap_or(0);
                    let line = dot(&name, say(w, l));
                    if !s.hits(&format!("{line} {}", e.number()), &crate::when::day_here(at)) {
                        continue;
                    }
                    all.push(Act { at, event: say(w, l).to_string(), icon, line, link: eravon_literals::constants::explorer_tx(e.chain(), &ev.tx).unwrap_or_default(), name: name.clone(), order: e.number(), tx: ev.tx.to_ascii_lowercase() });
                }
            }
        }
        all.sort_by_key(|a| std::cmp::Reverse(a.at));
        all
    }

    pub(crate) fn orders_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let entries = self.entries();
        let (sync, _) = self.sync_state();
        let never = sync == "never";
        let going = entries.iter().filter(|e| !e.done()).count();
        let bad = self.lists.on.values().filter_map(|s| s.said.as_ref()).next();
        let trouble = |head: W| maybe(bad, |x| {
            let (h, n) = fault::words(&x.name, fault::gate_in(&x.detail).0, l);
            obj(vec![("head", text(dot(&s(head), &h))), ("next", text(n)), ("raw", text(format!("{}\n{}", x.name, x.detail))), ("rawTitle", text(s(W::U3RawError)))])
        });
        let any = self.lists.on.values().any(|s| s.read.is_some());
        let rows_of = |notes: Vec<Note>, whole: bool| {
            list(notes, |n| {
                let mut m = vec![("args", Out::A(vec![text(n.name.clone()), text(n.arg)])), ("go", obj(vec![("instance", text(n.instance))])), ("kind", text(n.kind)), ("sub", text(n.name)), ("untilSecs", crate::when::secs(n.until)), ("words", Out::A(n.words.iter().map(|w| text(format!("{w:?}"))).collect()))];
                if whole {
                    m.extend([("keeps", Out::B(n.keeps)), ("key", text(n.key))]);
                }
                obj(m)
            })
        };
        match screen {
            "home" => {
                let acts = self.act_rows(&Search::default());
                let failed: Vec<Out> = self.lists.on.iter().filter(|(_, s)| s.said.is_some()).map(|(c, _)| text(self.name_on(*c))).collect();
                let figure = |n: usize| if never { s(W::SyncNever) } else { n.to_string() };
                let notes = self.notes();
                let state = match self.orders_sub("home", "") {
                    "disagree" => "disagree",
                    "chain-short" => "short",
                    _ => sync,
                };
                let past = entries.iter().filter(|e| !e.done() && e.row.is_some_and(|r| r.row.past)).count();
                let section = |unread: bool| obj(vec![("state", text(if unread { "unread" } else { "ok" }))]);
                vec![
                    ("active", obj(vec![("figure", text(figure(going))), ("short", Out::B(never))])),
                    ("activity", obj(vec![("more", Out::B(!acts.is_empty())), ("rows", list(acts.into_iter().take(10), |a| a.out(&["at", "bad", "event", "icon", "line", "name", "order", "secs", "short", "tx"]))), ("section", section(!any))])),
                    ("away", obj(vec![("notify", text(self.notify_word()))])),
                    ("backup", obj(vec![("missing", Out::N(self.orders_unfiled() as u64)), ("state", text(if self.handed.is_none() { "never" } else if self.orders_unfiled() > 0 { "stale" } else { "ok" }))])),
                    ("done", obj(vec![("figure", text(figure(entries.len() - going)))])),
                    ("former", if past > 0 { text(fill(W::HomeMovedN, l, &[&past.to_string()])) } else { Out::Null }),
                    ("funds", Out::Null),
                    ("notes", obj(vec![("rows", rows_of(notes, false)), ("section", section(!any))])),
                    ("orders", list(entries.iter().filter(|e| !e.done()), |e| self.row_out(e, false))),
                    ("stateSay", Out::Null),
                    ("sync", obj(vec![("chains", Out::A(failed)), ("state", text(state))])),
                ]
            }
            "alerts" => {
                let state = match self.orders_sub("alerts", "") {
                    "loading" => "loading",
                    "unread" => "unread",
                    "fail" => "error",
                    _ => "ok",
                };
                vec![("handleFail", Out::B(false)), ("notes", obj(vec![("rows", rows_of(self.notes(), true)), ("section", obj(vec![("box", if state == "error" { trouble(W::PhoneBhNoteUnread) } else { Out::Null }), ("state", text(state))]))]))]
            }
            "acts" => {
                let rows = list(self.act_rows(&self.lists.acts), |a| a.out(&["at", "bad", "event", "icon", "line", "minute", "order", "secs", "short", "tx"]));
                vec![("acts", self.lists.acts.out(l, vec![("all", rows), ("hint", text(s(W::HomeActsHint)))]))]
            }
            "act-sheet" => {
                let all = self.act_rows(&Search::default());
                let one = all.iter().find(|a| self.lists.sheet.as_ref().is_none_or(|p| a.tx.eq_ignore_ascii_case(p))).or(all.first());
                vec![("act", maybe(one, |a| a.out(&["event", "link", "minute", "order", "secs", "tx"])))]
            }
            "order-import" => {
                let i = &self.lists.import;
                let said = i.said.as_ref().map(|(k, raw)| {
                    let (h, n) = match *k {
                        "fail-chain" => (fill(W::PhonePlChainNotAdded, l, &[&i.chain]), String::new()),
                        "fail-foreign" => (s(W::BoImportOtherIdentity), String::new()),
                        _ => (s(W::PlNotOrderFile), s(W::ErrFormPackNext)),
                    };
                    obj(vec![("bad", Out::B(true)), ("detail", text(raw.clone())), ("head", text(h)), ("next", text(n))])
                });
                vec![("import", obj(vec![("busy", Out::B(i.busy)), ("done", Out::B(i.done)), ("file", maybe(i.name.clone(), |n| obj(vec![("name", text(n))]))), ("said", maybe(said, |x| x))]))]
            }
            _ => {
                let running = self.lists.on.values().any(|s| self.runs(s.job));
                let state = match self.orders_sub("orders", "") {
                    "loading" => "loading",
                    "fail" => "error",
                    _ => "ok",
                };
                vec![
                    ("all", list(self.shown_entries(), |e| self.row_out(&e, true))),
                    ("done", Out::N((entries.len() - going) as u64)),
                    ("doneTab", Out::B(self.lists.done_tab)),
                    ("going", Out::N(going as u64)),
                    ("list", obj(vec![("box", if state == "error" { trouble(W::BoListFailed) } else { Out::Null }), ("state", text(state))])),
                    ("queue", Out::A(Vec::new())),
                    ("queued", Out::Null),
                    ("scan", obj(vec![("state", text(if running { "scanning" } else if bad.is_some() { "failed" } else { "idle" }))])),
                    ("search", self.lists.search.out(l, Vec::new())),
                    ("stateSay", Out::Null),
                    ("unscanned", if any { trouble(W::BoListFailed) } else { Out::Null }),
                ]
            }
        }
    }
}

struct Act {
    at: u64,
    event: String,
    icon: &'static str,
    line: String,
    link: String,
    name: String,
    order: String,
    tx: String,
}

impl Act {
    fn out(&self, cells: &[&'static str]) -> Out {
        let cell = |k: &str| match k {
            "at" | "minute" => text(crate::when::minute(self.at)),
            "secs" => crate::when::secs(self.at),
            "bad" => Out::B(false),
            "event" => text(self.event.clone()),
            "icon" => text(self.icon),
            "line" => text(self.line.clone()),
            "link" => text(self.link.clone()),
            "name" => text(self.name.clone()),
            "order" => text(self.order.clone()),
            "short" => text(self.name.chars().take(20).collect::<String>()),
            _ => text(self.tx.clone()),
        };
        obj(cells.iter().map(|k| (*k, cell(k))).collect())
    }
}

struct Note {
    key: String,
    kind: &'static str,
    name: String,
    arg: String,
    words: [W; 2],
    instance: String,
    keeps: bool,
    until: u64,
}

fn read_all(on: &eravon_buyer::page::check::On, all: &[(String, String)], kept: &[pages::Kept], orders: &eravon_buyer::page::Orders, mail: bool) -> Result<ChainRead, Said> {
    let mut whole: Option<ChainRead> = None;
    for (acts, buyer) in all {
        let own: Vec<pages::Kept> = kept.iter().filter(|k| k.pack.receipt.buyer_key.eq_ignore_ascii_case(buyer)).cloned().collect();
        let r = read_chain(on, buyer, acts, &own, orders, mail)?;
        match &mut whole {
            None => whole = Some(r),
            Some(w) => {
                w.listed.rows.extend(r.listed.rows);
                w.listed.unscanned = w.listed.unscanned.take().or(r.listed.unscanned);
                w.listed.now = w.listed.now.or(r.listed.now);
                w.cases.extend(r.cases);
                w.keys.extend(r.keys);
                w.stamps.extend(r.stamps);
            }
        }
    }
    whole.ok_or_else(|| Said::bad("E_CHAIN_UNREAD", ""))
}

fn read_chain(on: &eravon_buyer::page::check::On, me: &str, acts: &str, kept: &[pages::Kept], orders: &eravon_buyer::page::Orders, mail: bool) -> Result<ChainRead, Said> {
    let listed = pages::rows(on, me, kept, orders, None)?;
    let w = on.wire();
    let sw = eravon_buyer::page::check::sw(&w);
    let named = |f: eravon_chain_page::fault::Fault| Said::bad(f.name(), f.detail());
    let block = eravon_chain_page::clock::now(&w.t, &w.table).map(|(n, _)| n.block).map_err(named)?;
    let open = |r: &&BRow| r.row.chain.as_ref().is_some_and(|v| v.phase != 0);
    let cases = if mail { listed.rows.iter().filter(open).map(|r| (r.row.instance.clone(), eravon_dispute::view::post_read(&sw, &r.row.instance, &r.row.case_id))).collect() } else { Vec::new() };
    let keys = if mail { eravon_standard::chain::current(&w.t, &w.table, acts).ok().map(|r| (acts.to_string(), r.value)).into_iter().collect() } else { Vec::new() };
    let mut blocks: Vec<u64> = listed.rows.iter().filter_map(|r| r.row.chain.as_ref()).flat_map(|v| v.events.iter().map(|e| e.block)).chain(listed.rows.iter().filter_map(|r| r.row.block)).filter(|b| *b > 0).collect();
    blocks.sort_unstable();
    blocks.dedup();
    eravon_scan::scan::ahead_stamps(&w.t, &w.table, &blocks);
    let stamps = blocks.into_iter().filter_map(|b| Some((b, eravon_scan::scan::block_stamp(&w.t, &w.table, b).ok()?))).collect();
    Ok(ChainRead { listed, block, cases, keys, stamps })
}
