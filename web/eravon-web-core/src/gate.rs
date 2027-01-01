use crate::book::{Order, Receipt, Way};
use crate::checkout::{gap_said, host_of, unread_kind};
use crate::fault;
use crate::fmt::{self, due, native, Coin};
use crate::reads::Heard;
use crate::say::{arr_of, bool_of, fill, maybe, obj, say, str_of, text, Word as W};
use crate::shelf::Change;
use crate::web::{unstored, Args, Go, How, Reply, Standing, Web};
use eravon_buyer::page::check;
use eravon_buyer::page::sign::{self, Said, Stands};
use eravon_literals::json::{read_raw, write, Out, Raw};
use eravon_terms::u256::U256;

pub const LIVELY_MS: u64 = 120_000;
pub const OFTEN_MS: u64 = 5_000;
pub const SELDOM_MS: u64 = 15_000;
pub const WHOLE_MS: u64 = 60_000;
const RETRY_MS: u64 = 4_000;
const TRIES: u32 = 5;
const HAND_WITHIN_MS: u64 = 15_000;

#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub paid: bool,
    pub done: bool,
    pub whole: bool,
    pub stands: Option<Result<Stands, Said>>,
    pub now: u64,
    pub at_ms: u64,
    pub whole_ms: u64,
    pub decimals: Option<u64>,
    pub job: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct Handing {
    pub id: String,
    pub tries: u32,
    pub state: &'static str,
    pub raw: Option<String>,
    pub next_ms: Option<u64>,
    pub job: Option<u64>,
    pub kept: bool,
}

#[derive(Clone, Debug)]
pub struct WayIn {
    pub ship: Option<bool>,
    pub back: Option<String>,
    pub back_refused: bool,
    pub count_bad: bool,
    pub count: u64,
    pub cap: Option<u64>,
    pub gas: Option<U256>,
}

impl Default for WayIn {
    fn default() -> WayIn {
        WayIn { ship: None, back: None, back_refused: false, count_bad: false, count: 1, cap: None, gas: None }
    }
}

impl WayIn {
    pub fn read(entry: Option<&Raw>, site: Option<&crate::site::Site>) -> WayIn {
        let Some(e) = entry else { return WayIn::default() };
        if let Some(q) = str_of(e, "query").and_then(|q| launched(&q)) {
            return WayIn::split(&q, site);
        }
        let n = |k| crate::say::num_of(e, k);
        WayIn { ship: bool_of(e, "ship"), back: str_of(e, "back"), back_refused: bool_of(e, "backRefused").unwrap_or(false), count_bad: bool_of(e, "countBad").unwrap_or(false), count: n("count").unwrap_or(1), cap: n("max"), gas: None }
    }

    fn split(q: &str, site: Option<&crate::site::Site>) -> WayIn {
        let s = eravon_buyer::deskops::launch::split(q);
        let back = s.back.map(|b| b.ok().filter(|u| site.is_some_and(|x| x.goes_back_to(u))));
        let bad = matches!(s.count, Some(Err(_))) || matches!(s.max, Some(Err(_)));
        WayIn { ship: s.ship, back_refused: matches!(back, Some(None)), back: back.flatten(), count_bad: bad, count: s.count.and_then(Result::ok).unwrap_or(1), cap: s.max.map(|m| m.unwrap_or(1)), gas: s.gas }
    }
}

fn launched(query: &str) -> Option<String> {
    let parts: Vec<&str> = query.trim_start_matches('?').split('&').collect();
    let at = parts.iter().position(|p| p.starts_with("e="))?;
    let rest: String = parts.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, p)| format!("&{p}")).collect();
    Some(format!("{}{}{rest}", eravon_literals::literals::PREFIX_LAUNCH, &parts[at][2..]))
}

pub const DOORS: [&str; 6] = ["order-save", "receipt-hand", "pay-address", "pay-batch", "pay-arrived", "pay-resume"];

impl Web {
    pub(crate) fn stores(&mut self, changes: Vec<Change>) {
        let id = self.queue(changes.clone());
        self.quiet.insert(id, changes);
    }

    pub(crate) fn way_now(&self, id: &str) -> Way {
        self.ways.get(id).cloned().unwrap_or_else(|| self.way(id))
    }

    pub(crate) fn way_becomes(&mut self, id: &str, change: impl FnOnce(&mut Way)) {
        let mut way = self.way_now(id);
        change(&mut way);
        if let Ok(c) = self.way_change(id, &way) {
            self.stores(vec![c]);
        }
        self.ways.insert(id.to_string(), way);
    }

    pub(crate) fn order_now(&self) -> Option<&Order> {
        if let Some(o) = self.paying_order.as_ref().and_then(|id| self.booked(id)) {
            return Some(o);
        }
        let now = self.secs();
        self.book.iter().filter(|o| o.pack.receipt.open_by > now && !self.seen.get(&o.id).is_some_and(|s| s.paid || s.done)).max_by_key(|o| o.at)
    }

    fn unfiled(&self, id: &str) -> bool {
        !self.handed.as_ref().is_some_and(|h| h.orders.iter().any(|o| o == id))
    }

    pub(crate) fn save_state(&self) -> &'static str {
        match self.order_now() {
            Some(o) if self.lot_here(&o.id).iter().any(|id| self.unfiled(id)) => "need",
            _ => "saved",
        }
    }

    pub(crate) fn door(&self, id: &str) -> &'static str {
        let w = self.way_now(id);
        if self.handed.is_none() {
            "backup"
        } else if self.unfiled(id) || !w.kept {
            "save"
        } else if w.receipt == Receipt::No {
            "receipt"
        } else {
            ""
        }
    }

    pub(crate) fn goes_on_with(&mut self, id: &str, how: How) -> Reply {
        self.paying_order = Some(id.to_string());
        let (to, sub) = match self.door(id) {
            "backup" => ("backup-file", self.backup_state()),
            "save" => ("order-save", self.save_state()),
            "receipt" => {
                self.hands(id);
                ("receipt-hand", self.hand_state())
            }
            _ if self.lot_here(id).len() > 1 => return self.batch_from(id, how),
            _ => {
                self.looks(id, true);
                ("pay-address", self.address_state())
            }
        };
        self.go(to, sub, how, Args::default())
    }

    pub(crate) fn arrive_door(&self, screen: &str) -> Option<(&'static str, &'static str)> {
        let to = DOORS.into_iter().find(|s| *s == screen)?;
        if self.order_now().is_none() {
            return Some(if to == "pay-resume" { ("pay-resume", "none") } else { ("home", "ready") });
        }
        Some((to, self.door_sub(to)))
    }

    pub(crate) fn door_sub(&self, screen: &str) -> &'static str {
        match screen {
            "order-save" => match self.save_state() {
                "saved" if ["unticked", "batch"].contains(&self.at("order-save")) => "unticked",
                s if self.at("order-save") == "fail" && s == "need" => "fail",
                s => s,
            },
            "receipt-hand" => self.hand_state(),
            "pay-address" => self.address_state(),
            "pay-batch" => self.batch_state(),
            "pay-arrived" => self.arrived_state(),
            _ => self.resume_state(),
        }
    }

    fn resume_state(&self) -> &'static str {
        let Some(o) = self.order_now() else { return "none" };
        if self.seen.get(&o.id).is_some_and(|s| s.paid) {
            return "paid";
        }
        match self.door(&o.id) {
            "" => "again",
            "receipt" => "need-receipt",
            _ => "need-save",
        }
    }

    pub(crate) fn settle_door(&mut self, screen: &str) {
        let Some(id) = self.order_now().map(|o| o.id.clone()).filter(|_| DOORS.contains(&screen)) else { return };
        self.paying_order = Some(id.clone());
        match screen {
            "receipt-hand" if self.door(&id) == "receipt" && self.handing.id != id => self.hands(&id),
            "pay-batch" => {
                self.many.alone = None;
                self.looks(&id, true);
            }
            "pay-address" | "pay-arrived" if self.door(&id).is_empty() => self.looks(&id, true),
            "pay-resume" => {
                self.many.alone = None;
                self.looks(&id, true);
            }
            _ => {}
        }
    }

    pub(crate) fn hands(&mut self, id: &str) {
        let Some(o) = self.booked(id) else { return };
        let receipt = self.receipts_of(&self.lot_here(&o.id));
        let tries = if self.handing.id == id { self.handing.tries } else { 0 };
        if let Some(j) = self.handing.job {
            self.drop_job(j);
        }
        self.handing = Handing { id: id.to_string(), tries: tries + 1, state: if tries == 0 { "busy" } else { self.handing.state }, raw: None, next_ms: None, job: None, kept: false };
        let Some(url) = self.site.as_ref().and_then(|s| s.receipts.clone()) else {
            self.handing.state = "noshop";
            return;
        };
        let body = write(&obj(vec![("receipt", text(receipt))]));
        let id = id.to_string();
        self.handing.job = Some(self.post(&url, body, HAND_WITHIN_MS, move |w, h| w.handed_over(&id, h)));
    }

    fn handed_over(&mut self, id: &str, h: Heard) {
        if self.handing.id != id {
            return;
        }
        self.handing.job = None;
        let instance = self.booked(id).map(|o| o.pack.instance.to_ascii_lowercase()).unwrap_or_default();
        let (status, v) = match h {
            Heard::Said(status, body) => (status, read_raw(&body).unwrap_or(Raw::Null)),
            _ => (0, Raw::Null),
        };
        let code = v.get("error").and_then(|e| str_of(e, "code")).unwrap_or_default();
        let one = arr_of(&v, "orders").iter().find(|o| str_of(o, "order").is_some_and(|a| a.eq_ignore_ascii_case(&instance)));
        let raw = |s: &str| Some(format!("POST receipts\n{status} {s}"));
        let again = |w: &mut Web, state: &'static str| {
            let over = w.handing.tries >= TRIES;
            w.handing.state = if over { "fail" } else { state };
            w.handing.next_ms = (!over).then(|| w.now_ms + RETRY_MS);
            w.handing.raw = Some(format!("POST receipts\n{status} {code}"));
        };
        let lot = self.lot_here(id);
        if lot.len() > 1 && (200..=299).contains(&status) {
            return match self.lot_handed(&lot, arr_of(&v, "orders")) {
                Ok((state, kept)) => {
                    self.hand_ends(state, None, None);
                    self.handing.kept = kept;
                }
                Err(e) => self.hand_ends("bad", None, raw(&e)),
            };
        }
        match (status, one) {
            (200..=299, Some(o)) => {
                let kept = bool_of(o, "kept").unwrap_or(false);
                match str_of(o, "state").as_deref() {
                    Some("unpaid") if kept => self.hand_ends("held", Some(Receipt::Held), None),
                    Some("unpaid") => {
                        self.hand_ends("noshop", None, None);
                        self.handing.kept = true;
                    }
                    Some(s @ ("told" | "opened")) => {
                        self.hand_ends("told", Some(Receipt::Told), None);
                        if s == "opened" {
                            self.leads_to_order(id);
                        } else {
                            self.looks(id, true);
                        }
                    }
                    Some("lapsed") => self.hand_ends("lapsed", None, None),
                    Some("late" | "refunded") => {
                        self.hand_ends("told", Some(Receipt::Told), None);
                        self.leads_to_order(id);
                    }
                    other => self.hand_ends("bad", None, raw(other.unwrap_or("no state"))),
                }
            }
            (200..=299, None) => self.hand_ends("bad", None, raw("another order")),
            (404, _) => self.hand_ends("noshop", None, None),
            (400, _) => self.hand_ends("bad", None, raw(&code)),
            (0, _) => again(self, "retry"),
            _ => again(self, "unread"),
        }
    }

    fn marks(&mut self, id: &str, m: impl FnOnce(&mut Seen)) {
        m(self.seen.entry(id.to_string()).or_default());
    }

    fn hand_ends(&mut self, state: &'static str, receipt: Option<Receipt>, raw: Option<String>) {
        self.handing.state = state;
        self.handing.raw = raw;
        if let Some(r) = receipt {
            let id = self.handing.id.clone();
            self.way_becomes(&id, |w| w.receipt = r);
        }
    }

    fn leads_to_order(&mut self, id: &str) {
        if self.is_here("receipt-hand") {
            let instance = self.booked(id).map(|o| o.pack.instance.clone()).unwrap_or_default();
            let r = self.opens_order(&instance);
            self.leads(Reply { how: Some(How::Replace), ..r });
        }
    }

    fn hand_state(&self) -> &'static str {
        let Some(o) = self.order_now() else { return "busy" };
        if self.lot_here(&o.id).contains(&self.handing.id) && !self.handing.state.is_empty() {
            return self.handing.state;
        }
        match self.way_now(&o.id).receipt {
            Receipt::Told => "told",
            Receipt::Held | Receipt::Copied => "held",
            Receipt::No => "busy",
        }
    }

    pub(crate) fn looks(&mut self, id: &str, whole: bool) {
        let Some(o) = self.booked(id) else { return };
        let (pack, chain) = (o.pack.clone(), o.pack.chain_id);
        if self.runs(self.seen.get(id).and_then(|s| s.job)) {
            return;
        }
        let Some(on) = self.on(chain) else { return };
        let (orders, ended) = (self.held_on(chain), id.to_string());
        let job = self.read(
            move || {
                let now = check::now(&on).map_err(|(name, why)| Said { name, why, gate: String::new() })?;
                let said = if whole { sign::stands(&on, &pack, now, &orders)? } else { sign::arrived(&on, &pack)? };
                Ok::<(u64, Stands, Option<u64>), Said>((now, said, sign::decimals(&on, &pack)))
            },
            move |w, said| w.looked(&ended, whole, said),
        );
        self.marks(id, |s| s.job = Some(job));
    }

    fn looked(&mut self, id: &str, whole: bool, said: Option<Result<(u64, Stands, Option<u64>), Said>>) {
        let now_ms = self.now_ms;
        let lost = Said { name: "E_CHAIN_UNREAD".into(), why: String::new(), gate: String::new() };
        let (now, said, decimals) = match said.unwrap_or(Err(lost)) {
            Ok((now, s, d)) => (now, Ok(s), d),
            Err(e) => (0, Err(e), None),
        };
        self.marks(id, |s| {
            (s.job, s.at_ms) = (None, now_ms);
            if now > 0 {
                s.now = now;
            }
            s.paid |= matches!(said, Ok(Stands::Paid { .. } | Stands::Opened(_) | Stands::Ended(_)));
            s.done |= matches!(said, Ok(Stands::Ended(_)));
            s.decimals = decimals.or(s.decimals);
            if whole {
                (s.whole, s.whole_ms) = (matches!(said, Ok(Stands::Owes { .. })), now_ms);
            } else if !matches!(said, Ok(Stands::Owes { .. })) {
                s.whole = false;
            }
            s.stands = Some(said.clone());
        });
        if self.is_here("pay-arrived") && matches!(said, Ok(Stands::Owes { .. })) && self.paying_order.as_deref() == Some(id) {
            let r = self.goes_on_with(&id.to_string(), How::Replace);
            return self.leads(r);
        }
        let mine = self.order_now().is_some_and(|o| o.id == id) || self.paying_order.as_deref() == Some(id);
        if mine && self.is_here("pay-batch") {
            return self.batch_looked(id);
        }
        if !mine || !self.is_here("pay-address") {
            return;
        }
        let there = match &said {
            Ok(Stands::Paid { .. } | Stands::Opened(_) | Stands::Ended(_)) => true,
            Ok(Stands::Late { have } | Stands::Stopped { have, .. }) => have != "0" && !matches!(&said, Ok(Stands::Stopped { short: true, .. })),
            _ => false,
        };
        if there {
            self.stores(vec![Web::forgets_ask(id)]);
            self.paying_order = Some(id.to_string());
            if self.site.as_ref().is_some_and(|s| s.receipts.is_some()) && matches!(said, Ok(Stands::Paid { .. })) {
                self.handing = Handing::default();
                self.hands(id);
            }
            let sub = self.arrived_state();
            let r = self.go("pay-arrived", sub, How::Replace, Args::default());
            self.leads(r);
        }
    }

    pub(crate) fn next_look(&self) -> Option<u64> {
        let hand = self.handing.next_ms;
        let watching = self.is_here("pay-address") || (self.is_here("pay-batch") && self.batch_state() == "k-of-n") || (self.is_here("pay-arrived") && matches!(self.arrived_state(), "await-seller" | "over" | "unread"));
        let look = self.order_now().filter(|o| watching && self.door(&o.id).is_empty()).and_then(|o| self.seen.get(&o.id)).filter(|s| s.job.is_none() && s.stands.is_some()).map(|s| {
            let every = if self.now_ms.saturating_sub(self.here_ms) < LIVELY_MS { OFTEN_MS } else { SELDOM_MS };
            s.at_ms + every
        });
        hand.into_iter().chain(look).chain(self.next_sync()).chain(self.after_next()).chain(self.later_next()).chain(self.agents_next()).min()
    }

    pub(crate) fn looks_again(&mut self) {
        self.after_staged();
        self.proof_looks();
        self.quoted();
        self.complaint_looks();
        self.after_looks();
        self.later_looks();
        self.agents_look();
        if self.handing.next_ms.is_some_and(|t| t <= self.now_ms) {
            let id = self.handing.id.clone();
            self.hands(&id);
        }
        if self.next_sync().is_some_and(|t| t <= self.now_ms) {
            self.sync(false);
        }
        if self.next_look().is_some_and(|t| t <= self.now_ms)
            && let Some(id) = self.order_now().map(|o| o.id.clone())
            && self.seen.get(&id).is_some_and(|s| s.job.is_none())
        {
            let whole = !self.seen.get(&id).is_some_and(|s| s.whole && self.now_ms < s.whole_ms + WHOLE_MS);
            self.looks(&id, whole);
        }
    }

    fn look(&self) -> Option<(&Order, Option<&Seen>)> {
        let o = self.order_now()?;
        Some((o, self.seen.get(&o.id)))
    }

    pub(crate) fn shows_address(&self) -> bool {
        self.trading() && self.look().is_some_and(|(o, s)| self.door(&o.id).is_empty() && s.is_some_and(|s| s.whole && self.now_ms < s.whole_ms + 2 * WHOLE_MS && matches!(s.stands, Some(Ok(Stands::Owes { .. })))))
    }

    pub(crate) fn address_state(&self) -> &'static str {
        let Some((o, seen)) = self.look() else { return "reading" };
        if !self.door(&o.id).is_empty() {
            return "locked";
        }
        match seen.and_then(|s| s.stands.as_ref()) {
            None => "reading",
            Some(Err(s)) if unread_kind(&s.name) == "split" => "disagree",
            Some(Err(_)) => "unread",
            Some(Ok(Stands::Owes { .. })) if !self.trading() => "shut",
            Some(Ok(Stands::Owes { .. })) if !self.shows_address() => "reading",
            Some(Ok(Stands::Owes { have, .. })) if have != "0" => "part",
            Some(Ok(Stands::Owes { .. })) => if self.purse_here() { "injected" } else { "wait" },
            Some(Ok(Stands::Stopped { short: true, .. })) => "deposit-short",
            Some(Ok(Stands::Stopped { said, .. })) if said.name == "E_A1_REVOKED" => "revoked-empty",
            Some(Ok(Stands::Stopped { .. })) => "shut",
            Some(Ok(Stands::Late { .. })) => "lapsed-empty",
            Some(Ok(_)) => "reading",
        }
    }

    pub(crate) fn arrived_state(&self) -> &'static str {
        let Some((o, seen)) = self.look() else { return "unread" };
        let way = self.way_now(&o.id);
        match seen.and_then(|s| s.stands.as_ref()) {
            None => "told",
            Some(Ok(Stands::Opened(_) | Stands::Ended(_))) => "opened",
            Some(Ok(Stands::Late { .. })) => "lapsed-paid",
            Some(Ok(Stands::Stopped { said, .. })) if said.name == "E_A1_REVOKED" => "revoked-paid",
            Some(Ok(Stands::Paid { have })) if self.over(o, have).is_some() => "over",
            Some(Err(_)) => "unread",
            _ if self.handing.id == o.id && self.handing.state == "fail" => "not-told",
            _ if way.back.is_none() && self.way_in.back_refused => "back-refused",
            _ if way.back.is_none() => "no-back",
            _ => "await-seller",
        }
    }

    pub(crate) fn decimals_of(&self, o: &Order) -> Option<u64> {
        let row = || self.entries().into_iter().find(|e| e.order.is_some_and(|x| x.id == o.id)).and_then(|e| e.row?.row.decimals);
        let link = || self.checkouts.values().find(|c| c.asked.p.terms_hash.eq_ignore_ascii_case(&o.pack.receipt.terms_hash)).and_then(crate::checkout::Checkout::decimals);
        self.seen.get(&o.id).and_then(|s| s.decimals).or_else(row).or_else(link)
    }

    pub(crate) fn owes(&self, id: &str) -> Option<String> {
        match self.seen.get(id)?.stands.as_ref()? {
            Ok(Stands::Owes { owe, .. }) => Some(owe.clone()),
            _ => None,
        }
    }

    fn over(&self, o: &Order, have: &str) -> Option<String> {
        let (have, need) = (U256::from_dec(have)?, o.pack.listing.order.amount);
        (have.cmp_u(&need) == std::cmp::Ordering::Greater).then(|| have.overflowing_sub(&need).0.to_dec())
    }

    pub(crate) fn doors(&mut self, here: &str, name: &str, args: &Raw) -> Option<Go> {
        if self.standing() != Standing::Open || !DOORS.contains(&here) {
            return None;
        }
        if (here, name) == ("pay-resume", "pl-fresh") || (here, name) == ("receipt-hand", "pl-fresh") {
            self.paying_order = None;
            let to = if self.co().is_some() { Some(self.pay_state()) } else { None };
            return Some(Go::Done(match to {
                Some(sub) => self.go("pay", sub, How::Replace, Args::default()),
                None => self.go("home", "ready", How::Clear, Args::default()),
            }));
        }
        let id = self.order_now()?.id.clone();
        let refresh = |w: &mut Web, to: &'static str| {
            let sub = w.door_sub(to);
            Some(Go::Done(w.go(to, sub, How::Replace, Args::default())))
        };
        match (here, name) {
            ("order-save", "pack-save") => {
                self.set("order-save", "busy");
                Some(Go::Then(Box::new(move |w| {
                    w.hand_file(Box::new(move |w, took| {
                        let r = w.go("order-save", if took.is_ok() { "saved" } else { "fail" }, How::Replace, Args::default());
                        Go::Done(crate::setup::told(r, took))
                    }))
                })))
            }
            ("order-save", "pack-kept") => {
                if self.unfiled(&id) {
                    return Some(Go::Done(self.go("order-save", "need", How::Replace, Args::default()).failed()));
                }
                if bool_of(args, "ticked") != Some(true) {
                    return Some(Go::Done(self.go("order-save", "unticked", How::Replace, Args::default()).failed()));
                }
                let ways: Vec<(String, Way)> = self.lot_here(&id).into_iter().map(|x| (x.clone(), Way { kept: true, ..self.way_now(&x) })).collect();
                let changes = match ways.iter().map(|(x, way)| self.way_change(x, way)).collect::<Result<Vec<_>, _>>() {
                    Ok(c) => c,
                    Err(l) => return Some(Go::Done(Reply::default().trouble(l.into()))),
                };
                Some(Go::Save(changes, Box::new(move |w, took| {
                    if !took {
                        return Go::Done(w.go("order-save", "saved", How::Replace, Args::default()).trouble(unstored()));
                    }
                    w.ways.extend(ways);
                    Go::Done(w.goes_on_with(&id, How::Replace))
                })))
            }
            ("order-save" | "receipt-hand" | "pay-address" | "pay-arrived", "pay-later") => {
                let at = self.booked(&id)?.pack.instance.clone();
                let r = self.opens_order(&at);
                Some(Go::Done(Reply { how: Some(How::Replace), ..r }))
            }
            ("receipt-hand" | "pay-arrived", "receipt-hand") => {
                if self.handing.job.is_none() {
                    self.handing = Handing::default();
                    self.hands(&id);
                }
                refresh(self, if here == "pay-arrived" { "pay-arrived" } else { "receipt-hand" })
            }
            ("receipt-hand", "bo-open") => match self.hand_state() {
                "told" if self.lot_here(&id).len() > 1 => Some(Go::Done(self.goes_on_with(&id, How::Replace))),
                "told" => {
                    self.looks(&id, true);
                    let sub = self.arrived_state();
                    Some(Go::Done(self.go("pay-arrived", sub, How::Replace, Args::default())))
                }
                "fail" | "noshop" => {
                    let ways: Vec<(String, Way)> = self.lot_here(&id).into_iter().map(|x| (x.clone(), self.way_now(&x))).filter(|(_, w)| w.receipt == Receipt::No).map(|(x, w)| (x, Way { receipt: Receipt::Copied, ..w })).collect();
                    let changes = ways.iter().map(|(x, way)| self.way_change(x, way)).collect::<Result<Vec<_>, _>>().ok()?;
                    Some(Go::Save(changes, Box::new(move |w, took| {
                        if !took {
                            let sub = w.hand_state();
                            return Go::Done(w.go("receipt-hand", sub, How::Replace, Args::default()).trouble(unstored()));
                        }
                        w.ways.extend(ways);
                        Go::Done(w.goes_on_with(&id, How::Replace))
                    })))
                }
                "held" => Some(Go::Done(self.goes_on_with(&id, How::Replace))),
                _ => None,
            },
            ("pay-address" | "pay-arrived", "refresh") => {
                self.looks(&id, true);
                refresh(self, if here == "pay-address" { "pay-address" } else { "pay-arrived" })
            }
            ("pay-address", "wallet-injected") => self.pays_from_purse(),
            ("pay-arrived", "pl-back") => {
                let url = self.back_url(&id)?;
                Some(Go::Done(Reply { leave: Some(url), ..Reply::stay() }))
            }
            ("pay-resume", "bo-open") => Some(Go::Done(self.goes_on_with(&id, How::Replace))),
            _ => None,
        }
    }

    fn back_url(&self, id: &str) -> Option<String> {
        use eravon_literals::literals as lit;
        let o = self.booked(id)?;
        let to = self.way_now(id).back?;
        let opened = matches!(self.seen.get(id).and_then(|s| s.stands.as_ref()), Some(Ok(Stands::Opened(_))));
        let q = [
            (lit::BACK_STATUS, if opened { lit::BACK_OPENED.to_string() } else { lit::BACK_PAID.to_string() }),
            (lit::BACK_RECEIPT, eravon_link::transport::encode_receipt(&o.pack.receipt.bytes)),
            (lit::BACK_CHAIN, o.pack.chain_id.to_string()),
            (lit::BACK_ORDER, o.pack.instance.clone()),
        ];
        Some(eravon_buyer::deskops::back::with_query(&to, &q))
    }

    pub(crate) fn door_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let Some((o, seen)) = self.look() else {
            return if screen == "pay-resume" { vec![("again", Out::Null), ("order", Out::Null)] } else { Vec::new() };
        };
        let s = |w| say(w, l).to_string();
        let p = &o.pack;
        let coin = Coin { chain: p.chain_id, token: &p.listing.token, decimals: self.decimals_of(o), lang: l };
        let need = p.listing.order.amount.to_dec();
        let title = crate::orders::title_said(&o.title(), l);
        let chain = self.name_on(p.chain_id);
        let now = seen.map_or(self.secs(), |s| s.now.max(1) + self.now_ms.saturating_sub(s.at_ms) / 1_000).max(if seen.is_some_and(|s| s.now > 0) { 0 } else { self.secs() });
        let until = eravon_orders::table::open_until(p);
        let way = self.way_now(&o.id);
        let lot = self.lot_here(&o.id);
        let all = crate::many::times(&p.listing.order.amount, lot.len() as u64).to_dec();
        let bill = || obj(vec![("amount", coin.out(&all)), ("chain", text(chain.clone())), ("each", text(coin.shown(&need))), ("n", Out::N(lot.len() as u64)), ("title", text(title.clone()))]);
        let receipt = || text(self.receipts_of(&lot));
        let cancel = |w: W| obj(vec![("label", text(s(w))), ("why", text(fill(W::BoCancelNeedsCoin, l, &[&native_name(p.chain_id)])))]);
        match screen {
            "pay-batch" => self.batch_fields(),
            "order-save" => vec![
                ("bill", bill()),
                ("save", obj(vec![("file", text(self.file_name().unwrap_or_default())), ("state", text(match self.at("order-save") {
                    "busy" => "busy",
                    "fail" => "fail",
                    _ => if lot.iter().any(|id| self.unfiled(id)) { "need" } else { "saved" },
                }))])),
            ],
            "receipt-hand" => vec![("bill", bill()), ("receipt", obj(vec![("checked", Out::B(self.handing.kept)), ("of", Out::N(TRIES.into())), ("raw", maybe(self.handing.raw.clone(), text)), ("text", receipt()), ("tries", Out::N(self.handing.tries.into()))]))],
            "pay-address" => {
                let state = self.address_state();
                let shows = self.shows_address();
                let stands = seen.and_then(|s| s.stands.as_ref());
                let (have, owe) = match stands {
                    Some(Ok(Stands::Owes { have, owe })) => (have.clone(), owe.clone()),
                    Some(Ok(Stands::Late { have } | Stands::Stopped { have, .. })) => (have.clone(), "0".into()),
                    _ => ("0".into(), need.clone()),
                };
                let uri = shows.then(|| sign::uri(p, &owe).ok()).flatten();
                let (form, sub) = match state {
                    "deposit-short" => ("short", match stands {
                        Some(Ok(Stands::Stopped { said, .. })) => gap_said(&said.why, l).unwrap_or_else(|| s(W::OrdersWhyDeposit)),
                        _ => s(W::OrdersWhyDeposit),
                    }),
                    "shut" => ("short", match stands {
                        Some(Ok(Stands::Stopped { said, .. })) => fault::words(&said.name, &said.gate, l).0,
                        _ => s(W::BoPastShut),
                    }),
                    "lapsed-empty" => ("ended", fill(W::BoNotOpenedBy, l, &[&crate::when::minute(until)])),
                    "revoked-empty" => ("ended", s(W::PlRevoked)),
                    _ => ("pay", coin.shown(&owe)),
                };
                let keys = if uri.is_some() { vec![("wallet", W::BoOpenInWallet), ("copy", W::IdDoCopy)] } else { Vec::new() };
                let mut keys: Vec<Out> = keys.into_iter().map(|(a, w)| obj(vec![("act", text(a)), ("label", text(s(w))), ("why", Out::Null)])).collect();
                keys.push(obj(vec![("act", text("cancel")), ("label", text(s(W::BoActCancel))), ("why", text(fill(W::BoCancelNeedsCoin, l, &[&native_name(p.chain_id)])))]));
                let watch = match state {
                    "unread" => "unread",
                    "disagree" => "disagree",
                    "reading" => "reading",
                    _ => "ok",
                };
                vec![
                    ("basics", obj(vec![("chain", text(chain)), ("coin", text(fmt::coin(p.chain_id, &p.listing.token, l))), ("openBy", due(until, now)), ("refundTo", text(p.receipt.buyer_payout.to_ascii_lowercase()))])),
                    ("budget", obj(vec![
                        ("code", uri.as_deref().map_or(Out::Null, fmt::code)),
                        ("form", text(form)),
                        ("have", coin.out(&have)),
                        ("keys", Out::A(keys)),
                        ("sub", text(sub)),
                        ("uri", maybe(uri, text)),
                    ])),
                    ("flags", obj(vec![("depositShort", Out::B(state == "deposit-short")), ("lapsed", Out::B(state == "lapsed-empty")), ("revoked", Out::B(state == "revoked-empty")), ("shut", Out::B(state == "shut"))])),
                    ("gate", obj(vec![("address", Out::B(shows)), ("save", obj(vec![("state", text(if ["save", "backup"].contains(&self.door(&o.id)) { "need" } else { "kept" }))]))])),
                    ("head", obj(vec![("amount", text(coin.shown(&need))), ("say", text(s(match state {
                        "lapsed-empty" => W::OrdersStateExpired,
                        "revoked-empty" => W::PlRevoked,
                        _ => W::OrdersWordAwaitPay,
                    }))), ("shade", text(if form == "ended" { "grey" } else { "blue" })), ("title", text(title))])),
                    ("fuel", self.later_out(&o.id)),
                    ("injected", Out::B(self.purse_here())),
                    ("instance", text(if shows { p.instance.to_ascii_lowercase() } else { String::new() })),
                    ("owe", coin.out(&owe)),
                    ("price", coin.out(&need)),
                    ("purse", text(self.asked_word(&o.id))),
                    ("watch", obj(vec![("arrived", text(if state == "part" { "part" } else { "none" })), ("state", text(watch)), ("why", match stands {
                        Some(Err(e)) => text(fault::words(&e.name, &e.gate, l).0),
                        _ => Out::Null,
                    })])),
                ]
            }
            "pay-arrived" => {
                let state = self.arrived_state();
                let have = match seen.and_then(|s| s.stands.as_ref()) {
                    Some(Ok(Stands::Paid { have } | Stands::Late { have } | Stands::Stopped { have, .. })) => have.clone(),
                    _ => need.clone(),
                };
                let (word, tone, stop, form) = match state {
                    "opened" => (W::PlPaidOpened, "ok", "opened", "opened"),
                    "lapsed-paid" => (W::BoStateLapsedOpen, "bad", "lapsed", "lapsed"),
                    "revoked-paid" => (W::BoStateRevokedOpen, "bad", "revoked", "lapsed"),
                    _ => (W::PlPaidAwaitSeller, "ok", "awaitSeller", "wait"),
                };
                let at = crate::when::minute(until);
                let fact = |k: W, v: String, addr: bool, d: Out| obj(vec![("addr", Out::B(addr)), ("due", d), ("k", text(s(k))), ("v", text(v))]);
                let mut facts = vec![fact(W::BoArrived, coin.shown(&have), false, Out::Null)];
                if stop != "opened" {
                    facts.push(fact(W::SetOpenWindow, fill(W::BoOpenByLapse, l, &[&at]), false, due(until, now)));
                }
                facts.push(fact(W::BoRefundTo, p.receipt.buyer_payout.to_ascii_lowercase(), true, Out::Null));
                let sub = match state {
                    "opened" => None,
                    "lapsed-paid" => Some(fill(W::BoNotOpenedBy, l, &[&at])),
                    "revoked-paid" => Some(s(W::BoRevokedTake)),
                    _ => Some(fill(W::BoWaitOpenBy, l, &[&at])),
                };
                let over = matches!(seen.and_then(|s| s.stands.as_ref()), Some(Ok(Stands::Paid { .. }))).then(|| self.over(o, &have)).flatten();
                let told = match (self.handing.id == o.id, self.handing.state) {
                    (true, "busy" | "retry" | "unread") => "busy",
                    (true, "fail" | "bad") => "fail",
                    (true, "told") => "told",
                    _ => if way.receipt == Receipt::Told { "told" } else { "held" },
                };
                let back = way.back.as_deref().filter(|_| matches!(stop, "awaitSeller" | "opened")).map(host_of);
                vec![
                    ("back", maybe(back, |h| obj(vec![("going", Out::Null), ("key", text(fill(W::PlBackKey, l, &[&h])))]))),
                    ("backRefused", Out::B(way.back.is_none() && self.way_in.back_refused)),
                    ("basics", obj(vec![("chain", text(chain)), ("refundTo", text(p.receipt.buyer_payout.to_ascii_lowercase()))])),
                    ("budget", obj(vec![("cancel", if form == "wait" { cancel(W::BoActCancelRefund) } else { Out::Null }), ("facts", Out::A(facts)), ("form", text(form)), ("sub", maybe(sub, text))])),
                    ("gate", obj(vec![("receipt", obj(vec![("state", text(told)), ("text", receipt())]))])),
                    ("head", obj(vec![("amount", text(coin.shown(&need))), ("say", text(s(if form == "wait" { W::OrdersStateReady } else { word }))), ("title", text(title))])),
                    ("fuel", self.later_out(&o.id)),
                    ("injected", Out::B(self.purse_here())),
                    ("long", Out::B(false)),
                    ("paid", obj(vec![("goOrder", obj(vec![("label", text(s(W::HomeGoOrder)))])), ("line", obj(vec![("text", text(s(word))), ("tone", text(tone))])), ("stop", text(stop))])),
                    ("revoked", Out::B(state == "revoked-paid")),
                    ("ship", maybe(way.ship, Out::B)),
                    ("shipLabel", maybe(self.ship_book().default_one().map(|k| k.address.label.clone()).filter(|_| way.ship == Some(true)), text)),
                    ("watch", obj(vec![("arrived", text(if over.is_some() { "over" } else { "paid" })), ("over", maybe(over, |x| coin.out(&x))), ("state", text(if state == "unread" { "unread" } else { "ok" })), ("why", match seen.and_then(|s| s.stands.as_ref()) {
                        Some(Err(e)) => text(fault::words(&e.name, &e.gate, l).0),
                        _ => Out::Null,
                    })])),
                ]
            }
            _ => {
                let paid = self.resume_state() == "paid";
                vec![
                    ("again", if paid { Out::Null } else { obj(vec![("head", text(fill(W::PlAgainHead, l, &[&o.number()])))]) }),
                    ("order", obj(vec![("amount", text(coin.shown(&need))), ("chain", text(chain)), ("number", text(o.number())), ("say", text(s(if paid { W::PlPaidAwaitSeller } else { W::PlSignedUnpaid }))), ("shade", text(if paid { "ok" } else { "blue" })), ("title", text(title))])),
                ]
            }
        }
    }
}

pub(crate) fn native_name(chain: u64) -> String {
    native("0", chain, crate::say::Lang::En).trim_start_matches("0 ").to_string()
}

