use crate::checkout::{history_word, host_of, lapse_rows, lapse_word, Whole};
use crate::fault;
use crate::fmt::{code, dot, lasts, row, short};
use crate::orders::{event, face_of, Entry};
use crate::say::{fill, list, maybe, num_of, obj, say, str_of, text, Word as W};
use crate::web::{Args, Go, How, Standing, Web};
use eravon_buyer::deskops::buyerpage::{budget_acts, past_lacks, read_only, shown_acts, Budget};
use eravon_buyer::deskops::said::Said;
use eravon_buyer::page::check;
use eravon_buyer::page::orders::{self as pages, JudgeCard};
use eravon_literals::json::{Out, Raw};
use eravon_web_post::ship::Marks;

pub enum Read<T> {
    Going,
    Is(T),
    Not(String, String),
}

#[derive(Default)]
pub struct Inside {
    pub judge: std::collections::BTreeMap<String, Read<JudgeCard>>,
    pub history: std::collections::BTreeMap<String, Whole>,
    pub tab: usize,
    pub lapse: std::collections::BTreeMap<String, (u64, u64, u64)>,
}

const PAGES: [&str; 7] = ["order", "order-no", "order-judge", "order-docs", "order-history", "order-lapse", "order-ship"];

struct Seat {
    judge: String,
    guild: Option<String>,
    word: String,
}

fn seat_of(e: &Entry<'_>) -> Option<Seat> {
    let v = e.row.and_then(|r| r.row.chain.as_ref()).filter(|v| v.seats > 0);
    let cand = e.order.and_then(|o| {
        let (p, n) = (&o.pack.listing, usize::try_from(o.pack.receipt.candidate).ok()?);
        Some(match n.checked_sub(p.judges.len()) {
            None => Seat { judge: p.judges[n].judge.to_ascii_lowercase(), guild: None, word: p.judges[n].amanah_hash.clone() },
            Some(g) => {
                let g = p.guilds.get(g)?;
                Seat { judge: String::new(), guild: Some(g.address.to_ascii_lowercase()), word: g.amanah_hash.clone() }
            }
        })
    });
    match (v, cand) {
        (Some(v), Some(c)) => Some(Seat { judge: v.judge.to_ascii_lowercase(), ..c }),
        (Some(v), None) => Some(Seat { judge: v.judge.to_ascii_lowercase(), guild: None, word: String::new() }),
        (None, c) => c,
    }
}

fn mains(kind: &str, done: bool, hands: bool, acts: &[&'static str]) -> (Vec<&'static str>, Option<&'static str>) {
    let have = |all: &[&'static str]| all.iter().copied().filter(|a| *a == "export" || acts.contains(a)).collect::<Vec<_>>();
    if done {
        let main = have(&["sweep", "export"]);
        let lead = main.first().copied().filter(|a| *a == "sweep");
        return (main, lead);
    }
    let hands = hands && acts.contains(&"confirmHand");
    let main = have(match kind {
        "await-confirm" if hands => &["confirmHand", "dispute"],
        "await-confirm" => &["confirm", "dispute"],
        "confirm-passed" if hands => &["confirmHand", "confirm"],
        "confirm-passed" | "confirm-handed" => &["confirm"],
        "disputed" => &["commit"],
        "judge-overdue" | "delivery-overdue" | "accept-overdue" => &["advance"],
        _ => &[],
    });
    let lead = main.first().copied().filter(|a| ["confirm", "confirmHand", "advance"].contains(a) && kind != "confirm-handed");
    (main, lead)
}

impl Web {
    pub(crate) fn entry_at(&self, with: &Args) -> Option<Entry<'_>> {
        let n = with.n.and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        self.entries().into_iter().find(|e| e.n == n)
    }

    fn entry_here(&self) -> Option<Entry<'_>> {
        self.entries().into_iter().find(|e| e.n == self.order_n)
    }

    pub(crate) fn order_page(&self, screen: &str) -> Option<&'static str> {
        PAGES.into_iter().find(|s| *s == screen)
    }

    pub(crate) fn arrive_order(&self, screen: &str, with: &Args) -> Option<(&'static str, &'static str)> {
        let to = PAGES.into_iter().find(|s| *s == screen)?;
        match self.entry_at(with) {
            None => Some(("orders", self.orders_sub("orders", ""))),
            Some(e) => Some((to, self.order_sub_of(to, &e))),
        }
    }

    pub(crate) fn settle_order(&mut self, screen: &str, with: &Args) {
        if !PAGES.contains(&screen) {
            return;
        }
        self.order_n = with.n.and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        self.inside.tab = 0;
        self.sync(false);
        match screen {
            "order-judge" => {
                self.reads_judge(false);
                drop(self.reads_lapse());
            }
            "order-history" => self.reads_seller(false),
            "order-lapse" => drop(self.reads_lapse()),
            _ => {}
        }
    }

    pub(crate) fn order_sub(&self, screen: &'static str) -> &'static str {
        self.entry_here().map_or("loading", |e| self.order_sub_of(screen, &e))
    }

    fn judge_key(&self, e: &Entry<'_>) -> Option<(String, Seat)> {
        let s = seat_of(e)?;
        Some((format!("{} {} {} {}", e.chain(), s.judge, s.guild.as_deref().unwrap_or("-"), s.word), s))
    }

    fn order_sub_of(&self, screen: &str, e: &Entry<'_>) -> &'static str {
        match screen {
            "order" => {
                let f = face_of(e, self.trading());
                let locked = matches!(f.kind, "pay" | "pay-part") && e.order.is_some_and(|o| !self.door(&o.id).is_empty());
                let (sync, _) = self.sync_state();
                let had = e.row.is_some();
                if !had && sync == "syncing" {
                    "loading"
                } else if e.read_only() {
                    "read-only"
                } else if locked {
                    "pay-locked"
                } else if had && self.lists.on.get(&e.chain()).is_some_and(|s| s.said.is_some()) && f.kind != "not-synced" {
                    "stale"
                } else if e.row.is_some_and(|r| r.offers.until.is_some()) {
                    "offer"
                } else if e.row.is_some_and(|r| r.row.past) && !e.done() && f.kind == "await-confirm" {
                    "past"
                } else {
                    f.kind
                }
            }
            "order-no" => if !self.hides(e) && eravon_literals::constants::explorer_of(e.chain(), &e.instance()).is_some() { "ready" } else { "no-explorer" },
            "order-judge" => match self.judge_key(e).and_then(|(k, _)| self.inside.judge.get(&k)) {
                Some(Read::Is(_)) => "ready",
                Some(Read::Not(..)) => "fail",
                _ => "loading",
            },
            "order-docs" => if e.order.is_some() { "ready" } else { "missing" },
            "order-history" => match self.inside.history.get(&e.seller()) {
                Some(Whole::Read(..)) => "ready",
                Some(Whole::Failed(..)) => "fail",
                _ => "loading",
            },
            "order-lapse" => if e.order.is_some_and(|o| self.inside.lapse.contains_key(&o.id)) { "ready" } else { "none" },
            _ => self.ship_stands(e).map_or("none", |(s, auto)| match s {
                "sent" if auto => "auto-sent",
                "notSent" => "not-sent",
                s => s,
            }),
        }
    }

    fn reads_judge(&mut self, anew: bool) {
        let Some((chain, key, seat)) = self.entry_here().and_then(|e| self.judge_key(&e).map(|(k, s)| (e.chain(), k, s))) else { return };
        if self.inside.judge.get(&key).is_some_and(|x| !anew || matches!(x, Read::Going)) {
            return;
        }
        let Some(on) = self.on(chain) else { return };
        self.inside.judge.insert(key.clone(), Read::Going);
        self.read(move || pages::judge(&on, &seat.judge, seat.guild.as_deref(), &seat.word), move |w, said| {
            w.inside.judge.insert(key, match said {
                Some(Ok(c)) => Read::Is(c),
                Some(Err(s)) => Read::Not(s.name, s.detail),
                None => Read::Not("E_CHAIN_UNREAD".into(), String::new()),
            });
        });
    }

    fn reads_lapse(&mut self) -> Option<crate::reads::Slot<()>> {
        let (id, pack) = self.entry_here()?.order.map(|o| (o.id.clone(), o.pack.clone()))?;
        if self.inside.lapse.contains_key(&id) {
            return None;
        }
        let on = self.on(pack.chain_id)?;
        let n = usize::try_from(pack.receipt.candidate).ok()?;
        let (slot, put) = crate::reads::Slot::pair();
        self.read(move || check::quoted(&on, &pack.listing, n), move |w, said| {
            if let Some(Ok(q)) = said {
                w.inside.lapse.insert(id, (q.offer_window, q.ruling_window, q.lapse_default));
            }
            put.put(());
        });
        Some(slot)
    }

    fn reads_seller(&mut self, anew: bool) {
        let Some((chain, who)) = self.entry_here().map(|e| (e.chain(), e.seller())) else { return };
        if self.inside.history.get(&who).is_some_and(|x| !anew || matches!(x, Whole::Reading)) {
            return;
        }
        let Some(on) = self.on(chain) else { return };
        self.inside.history.insert(who.clone(), Whole::Reading);
        let a = who.clone();
        self.read(move || check::history(&on, &a), move |w, said| {
            w.inside.history.insert(who, match said {
                Some(Ok(h)) => Whole::Read(h.rows, h.pending),
                Some(Err((n, d))) => Whole::Failed(n, d),
                None => Whole::Failed("E_CHAIN_UNREAD".into(), String::new()),
            });
        });
    }

    pub(crate) fn ordering(&mut self, here: &str, name: &str, args: &Raw, with: &Args) -> Option<Go> {
        if self.standing() != Standing::Open || !PAGES.contains(&here) {
            return None;
        }
        self.order_n = with.n.and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        self.entry_here()?;
        let to = |w: &mut Web, screen: &'static str, how: How| {
            let sub = w.order_sub(screen);
            Some(Go::Done(w.go(screen, sub, how, with.carried())))
        };
        match (here, name) {
            ("order", "refresh") => {
                self.fetch_agents();
                self.sync(true);
                to(self, "order", How::Replace)
            }
            ("order", "bo-history") => {
                self.reads_seller(false);
                to(self, "order-history", How::Push)
            }
            ("order", "case-judge") => {
                self.inside.tab = 0;
                self.reads_judge(false);
                to(self, "order-judge", How::Push)
            }
            ("order", "case-docs") => {
                self.inside.tab = 0;
                to(self, "order-docs", How::Push)
            }
            ("order" | "order-judge", "lapse-open") => {
                let slot = self.reads_lapse();
                let Some(slot) = slot else { return to(self, "order-lapse", How::Push) };
                let with = with.carried();
                Some(Go::Wait(Box::new(move |w| {
                    slot.take()?;
                    let sub = w.order_sub("order-lapse");
                    Some(Go::Done(w.go("order-lapse", sub, How::Push, with.clone())))
                })))
            }
            ("order-judge" | "order-docs", "case-judge" | "case-docs") => {
                match num_of(args, "tab").or_else(|| str_of(args, "tab").and_then(|t| t.parse().ok())) {
                    Some(t) => self.inside.tab = usize::try_from(t).unwrap_or(0).min(3),
                    None if here == "order-judge" => self.reads_judge(true),
                    None => {}
                }
                to(self, if here == "order-judge" { "order-judge" } else { "order-docs" }, How::Replace)
            }
            ("order-history", "bo-history") => {
                self.reads_seller(true);
                to(self, "order-history", How::Replace)
            }
            ("order", "bo-open") => {
                let id = self.entry_here()?.order?.id.clone();
                self.many.alone = Some(id.clone());
                Some(Go::Done(self.goes_on_with(&id, How::Push)))
            }
            _ => None,
        }
    }

    pub(crate) fn order_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let Some(e) = self.entry_here() else { return vec![("open", Out::Null)] };
        let inner = |x: Out| vec![("open", obj(vec![("inner", x)]))];
        match screen {
            "order" => vec![("open", self.open_out(&e))],
            "order-no" => vec![("open", obj(vec![
                ("basics", obj(vec![("chain", text(self.name_on(e.chain()))), ("explorer", maybe(eravon_literals::constants::explorer_of(e.chain(), &e.instance()).filter(|_| !self.hides(&e)), text)), ("instance", text(if self.hides(&e) { String::new() } else { e.instance() })), ("number", text(e.number()))])),
                ("budget", Out::Null),
                ("door", text(self.door_of(&e))),
            ]))],
            "order-judge" => inner(self.judge_out(&e)),
            "order-docs" => inner(self.docs_out(&e)),
            "order-history" => inner(self.seller_out(&e)),
            "order-lapse" => inner(self.lapses_out(&e)),
            _ => self.ship_out(&e),
        }
    }

    fn hides(&self, e: &Entry<'_>) -> bool {
        let f = face_of(e, self.trading());
        matches!(f.kind, "pay" | "pay-part" | "short-deposit" | "short-old" | "trading-off" | "ended" | "lapsed-open" | "revoked-open" | "stage-off" | "budget-fail" | "not-synced") && (f.kind != "pay" && f.kind != "pay-part" || e.order.is_none_or(|o| !self.door(&o.id).is_empty()))
    }

    fn door_of(&self, e: &Entry<'_>) -> &'static str {
        let f = face_of(e, self.trading());
        match f.kind {
            "trading-off" => "trading",
            "pay" | "pay-part" => e.order.map_or("", |o| self.door(&o.id)),
            _ => "",
        }
    }

    pub(crate) fn judge_said(&self, e: &Entry<'_>) -> String {
        let Some((k, s)) = self.judge_key(e) else { return say(W::BoJudgeAtOpen, self.lang).into() };
        if e.row.is_none_or(|r| r.row.chain.as_ref().is_none_or(|v| v.phase == 0)) {
            return say(W::BoJudgeAtOpen, self.lang).into();
        }
        let named = match self.inside.judge.get(&k) {
            Some(Read::Is(c)) => c.name.clone(),
            _ => String::new(),
        };
        if named.is_empty() { short(&s.judge) } else { named }
    }

    fn budget_out(&self, e: &Entry<'_>, kind: &'static str) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let token = e.token();
        let coin = e.money(&token, l);
        let Some(r) = e.row else { return Out::Null };
        let base = |form: &'static str, sub: String, have: Out, facts: Vec<Out>, keys: Vec<Out>, cancel: Option<W>, more: Vec<(&'static str, Out)>| {
            let mut m = vec![
                ("cancel", maybe(cancel, |w| obj(vec![("act", text("cancel")), ("enabled", Out::B(true)), ("fee", Out::B(true)), ("label", text(s(w)))]))),
                ("facts", Out::A(facts)),
                ("form", text(form)),
                ("have", have),
                ("keys", Out::A(keys)),
                ("sub", text(sub)),
                ("title", text(s(W::PlTabPay))),
            ];
            let had: Vec<&str> = more.iter().map(|(k, _)| *k).collect();
            for k in ["box", "code", "lead", "scan", "uri"] {
                if !had.contains(&k) {
                    m.push((k, Out::Null));
                }
            }
            m.extend(more);
            obj(m)
        };
        let b: &Budget = match r.budget.as_ref() {
            None => return Out::Null,
            Some(Err(Said { name, detail, .. })) => return base("error", String::new(), Out::Null, Vec::new(), Vec::new(), None, vec![("box", fault::boxed(name, detail, l))]),
            Some(Ok(b)) => b,
        };
        let key = |act: &str, w: W| obj(vec![("act", text(act)), ("enabled", Out::B(true)), ("label", text(s(w)))]);
        let fact = |k: W, v: String, mono: bool| obj(vec![("k", text(s(k))), ("mono", Out::B(mono)), ("v", text(v))]);
        let arrived = fact(W::BoArrived, coin.shown(&b.have), false);
        let refund = fact(W::BoRefundTo, b.payout.clone(), true);
        let until = crate::when::minute(b.until);
        let have = coin.out(&b.have);
        let acts = budget_acts(b);
        let mine = !e.read_only();
        let stage = r.row.series.as_ref().map(|x| (x.stage - 1).to_string()).unwrap_or_default();
        match kind {
            "pay" | "pay-part" => {
                let open = e.order.is_some_and(|o| self.door(&o.id).is_empty()) && !b.pay_uri.is_empty();
                let keys = if open { vec![key("wallet", W::BoOpenInWallet), key("copy", W::IdDoCopy)] } else { Vec::new() };
                let more = if open { vec![("code", code(&b.pay_uri)), ("lead", text("wallet")), ("scan", text(s(W::BoPayScan))), ("uri", text(b.pay_uri.clone()))] } else { Vec::new() };
                base("pay", fill(W::BoWaitArrival, l, &[&coin.shown(&b.have), &coin.shown(&b.need)]), have, vec![arrived], keys, mine.then_some(if b.have == "0" { W::BoActCancel } else { W::BoActCancelRefund }), more)
            }
            "short-deposit" | "short-old" | "trading-off" => {
                let sub = match kind {
                    "short-old" => s(if b.have == "0" { W::BoPastShut } else { W::BoPastShutPart }),
                    "short-deposit" => s(W::OrdersWhyDeposit),
                    _ => String::new(),
                };
                base("short", sub, have, vec![arrived, refund], Vec::new(), mine.then_some(W::BoActCancel), Vec::new())
            }
            "wait-open" => base("wait", fill(W::BoWaitOpenBy, l, &[&until]), have, vec![arrived, refund], if mine && acts.contains(&"openCase") { vec![key("open", W::BoActOpenCase)] } else { Vec::new() }, mine.then_some(W::BoActCancelRefund), Vec::new()),
            "lapsed-open" | "revoked-open" => base("lapsed", if b.revoked { s(W::BoRevokedTake) } else { fill(W::BoNotOpenedBy, l, &[&until]) }, have, vec![arrived, refund], if mine { vec![key("expire", W::BoActExpire)] } else { Vec::new() }, None, vec![("lead", if mine { text("expire") } else { Out::Null })]),
            "stage-off" => {
                let sub = match b.stage_off {
                    Some(10_000) if !stage.is_empty() => fill(W::OrdersWhyStageRefunded, l, &[&stage]),
                    Some(bps) if !stage.is_empty() => fill(W::OrdersWhyStageShare, l, &[&stage, &format!("{}%", bps / 100)]),
                    _ => s(W::OrdersWhyStageOff),
                };
                base("stageOff", sub, have, vec![arrived, refund], Vec::new(), mine.then_some(W::BoActCancelRefund), Vec::new())
            }
            _ => base("ended", s(W::BoNothingLeft), have, vec![arrived, refund], Vec::new(), None, Vec::new()),
        }
    }

    fn open_out(&self, e: &Entry<'_>) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let f = face_of(e, self.trading());
        let token = e.token();
        let coin = e.money(&token, l);
        let (r, o) = (e.row, e.order);
        let v = r.and_then(|r| r.row.chain.as_ref());
        let opened = v.is_some_and(|v| v.phase != 0);
        let budget = if opened { Out::Null } else { self.budget_out(e, f.kind) };
        let now = self.lists.on.get(&e.chain()).map_or(self.secs(), |s| s.read.as_ref().and_then(|r| r.listed.now).map_or(self.secs(), |n| n + self.now_ms.saturating_sub(s.at_ms) / 1_000));
        let until = o.map_or(0, |o| eravon_orders::table::open_until(&o.pack));
        let deadline = r.map_or(0, |r| r.row.deadline).max(if opened { 0 } else { until });
        let at = if deadline == 0 { String::new() } else { crate::when::minute(deadline) };
        let way = o.map(|o| self.way_now(&o.id)).unwrap_or_default();
        let after = match f.kind {
            "short-deposit" => s(W::OrdersWhyDeposit),
            "short-old" => s(W::BoPastShut),
            "revoked-open" => s(W::BoRevokedTake),
            "ended" => s(W::BoNothingLeft),
            "judge-overdue" => s(W::HeadJudgeOverdue),
            "accept-overdue" => s(W::BoHeadAcceptOverdue),
            "delivery-overdue" => fill(W::BoHeadDeliveryOverdue, l, &[&at]),
            "confirm-passed" => fill(W::BoHeadConfirmPassed, l, &[&at]),
            "await-confirm" => fill(W::BoApplyBySay, l, &[&at]),
            "pay" | "pay-part" | "pay-locked" | "wait-open" | "lapsed-open" | "trading-off" => fill(W::BoOpenByLapse, l, &[&at]),
            _ => String::new(),
        };
        let label = if !opened { W::SetOpenWindow } else if f.kind == "await-confirm" { W::BoApplyBy } else { W::OrdersColDeadline };
        let term = (!e.done() && (deadline > 0 || !after.is_empty())).then(|| obj(vec![
            ("after", text(after)),
            ("label", text(if deadline == 0 { String::new() } else { format!("{} {at}", s(label)) })),
            ("left", if deadline == 0 { Out::Null } else { Out::N(deadline.saturating_sub(now)) }),
            ("secs", crate::when::secs(deadline)),
            ("warn", Out::B(f.shade == "warn" && !matches!(f.kind, "wait-open" | "disputed") || matches!(f.kind, "short-deposit" | "short-old"))),
        ]));
        let acts: Vec<&'static str> = r.filter(|_| opened && !e.read_only()).map(|r| shown_acts(r, read_only)).unwrap_or_default();
        let lacks: Vec<&'static str> = r.map(|r| past_lacks(r, read_only)).unwrap_or_default();
        let agent = self.agent_order(e);
        let acts: Vec<&'static str> = acts.into_iter().filter(|a| !agent || *a != "confirmHand").collect();
        let (main, lead) = mains(f.kind, e.done(), !agent && !r.is_some_and(|r| r.row.past || r.row.trial()), &acts);
        let (main, lead) = if !opened || e.read_only() { (Vec::new(), None) } else { (main, lead) };
        let word = |a: &str| match a {
            "advance" => W::BoActAdvance,
            "commit" => W::OrdersEvidenceKey,
            "confirm" => W::BoActConfirm,
            "confirmHand" => W::BoActConfirmHand,
            "dispute" => W::BoActDispute,
            "settle" => W::BoActSettle,
            "sweep" => W::BoActSweep,
            _ => W::IdExportGroup,
        };
        let fee = |a: &str| !matches!(a, "confirmHand" | "settle" | "export");
        let ops: Vec<&str> = ["advance", "commit", "confirm", "confirmHand", "settle"].into_iter().filter(|a| acts.contains(a) && !main.contains(a)).collect();
        let cost = r.map(|r| eravon_orders::detail::fee(&r.row)).unwrap_or_default();
        let events: Vec<(u64, &eravon_dispute::view::Ev)> = v.map(|v| {
            let stamps = self.lists.on.get(&e.chain()).and_then(|s| s.read.as_ref()).map(|r| &r.stamps);
            v.events.iter().map(|x| (stamps.and_then(|s| s.get(&x.block).copied()).unwrap_or(0), x)).collect()
        }).unwrap_or_default();
        let card = opened.then(|| {
            let outcome = v.and_then(|v| eravon_orders::status::ended(v)).map(|x| s(ended_word(x))).or_else(|| cost.split.as_ref().filter(|_| e.done()).map(|(b, se, ..)| fill(W::OrdersOutcome, l, &[&share(b, &e.amount()), &coin.shown(b), &coin.shown(se)])));
            let shares = cost.split.as_ref().filter(|(b, se, ..)| e.done() && b != "0" && se != "0").map(|(b, se, ..)| obj(vec![("mine", text(coin.shown(b))), ("share", Out::N(percent(b, &e.amount()))), ("theirs", text(coin.shown(se)))]));
            obj(vec![
                ("closedAt", maybe(events.last().filter(|_| e.done()), |(t, _)| text(crate::when::minute(*t)))),
                ("closedAtSecs", maybe(events.last().filter(|_| e.done()), |(t, _)| crate::when::secs(*t))),
                ("lead", maybe(lead, text)),
                ("main", list(&main, |a| obj(vec![("act", text(*a)), ("enabled", Out::B(true)), ("label", text(s(word(a))))]))),
                ("outcome", maybe(outcome, text)),
                ("shares", maybe(shares, |x| x)),
            ])
        });
        let unread_order = self.lists.on.get(&e.chain()).and_then(|s| s.said.as_ref()).filter(|_| r.is_some());
        let receipt = o.filter(|o| self.door(&o.id) != "save" && self.door(&o.id) != "backup").map(|o| eravon_link::transport::encode_receipt(&o.pack.receipt.bytes));
        let hides = self.hides(e);
        let seat = seat_of(e);
        let delivered = v.is_some_and(|v| v.events.iter().any(|x| x.name == "DeliveryClaimed"));
        let from_seller = delivered && o.is_some_and(|o| self.seller_wrote(o));
        let dispute = v.filter(|v| v.events.iter().any(|x| x.name == "Disputed")).map(|v| obj(vec![
            ("rows", Out::A(vec![
                row(s(W::BoRuleBy), if v.phase == 3 { crate::when::minute(v.window_end) } else { String::new() }),
                row(s(W::OrdersBuyerLf), coin.shown(&if v.phase == 3 { v.lf_held.to_dec() } else { v.lf.to_dec() })),
                row(s(W::BoEvidence), v.events.iter().filter(|x| x.name == "Committed").count().to_string()),
            ])),
            ("seal", Out::B(v.phase == 3)),
        ]));
        let later = || s(W::OrdersSplitLater);
        let part = |x: Option<&String>| x.map_or_else(later, |v| coin.shown(v));
        let sp = cost.split.as_ref();
        let judge_fee = if cost.judge_fee.is_empty() { String::new() } else { fill(W::FeeBySeller, l, &[&coin.shown(&cost.judge_fee)]) };
        let mut details = vec![row(s(if opened { W::SetContractAddr } else { W::BoPayAddr }), if hides { String::new() } else { e.instance() }), row(s(W::IdAddress), e.buyer()), row(s(W::BoSellerAddr), e.seller())];
        if let Some(j) = seat.as_ref().filter(|j| opened && !j.judge.is_empty()) {
            details.push(row(s(W::OrdersKvJudgeAddr), j.judge.clone()));
        }
        details.extend([row(s(W::PlToken), token.clone()), row(s(W::OrdersAmount), e.amount())]);
        if let Some((n, d)) = r.and_then(|r| r.row.status.as_ref().err()) {
            details.push(row(s(W::OrdersKvStateRaw), dot(n, d)));
        }
        let ship_label = self.ship_book().default_one().map(|k| k.address.label.clone());
        obj(vec![
            ("basics", obj(vec![
                ("chainId", Out::N(e.chain())),
                ("coin", text(crate::fmt::coin(e.chain(), &token, l))),
                ("backHost", text(way.back.as_deref().map(host_of).unwrap_or_default())),
                ("backUrl", text(way.back.clone().unwrap_or_default())),
                ("goodsDoc", text(s(if opened { W::CaseFrozen } else { W::BoTermsSaved }))),
                ("goodsMissing", Out::B(o.is_none())),
                ("judge", text(self.judge_said(e))),
                ("judgeGo", Out::B(opened && seat.is_some())),
                ("lfGap", Out::Null),
                ("number", text(e.number())),
                ("openBy", if opened || until == 0 { Out::Null } else { text(fill(W::BoOpenByLapse, l, &[&crate::when::minute(until)])) }),
                ("openBySecs", if opened { Out::Null } else { crate::when::secs(until) }),
                ("receipt", maybe(receipt.clone(), text)),
                ("receiptCode", receipt.as_deref().map_or(Out::Null, code)),
                ("receiptFetch", Out::B(self.site.as_ref().is_some_and(|s| s.orders.is_some()))),
                ("refundTo", text(o.map(|o| o.pack.receipt.buyer_payout.to_ascii_lowercase()).or_else(|| v.map(|v| v.buyer_payout.to_ascii_lowercase())).unwrap_or_default())),
                ("sellerLabel", text(short(&e.seller()))),
                ("ship", maybe(way.ship, Out::B)),
                ("shipLabel", maybe(ship_label.filter(|_| way.ship == Some(true)), text)),
            ])),
            ("agent", Out::B(agent)),
            ("budget", budget),
            ("canComplain", Out::B(false)),
            ("card", maybe(card, |x| x)),
            ("delivery", obj(vec![("done", Out::B(delivered)), ("inMessages", Out::B(from_seller)), ("state", text(s(if delivered { W::BoDelivered } else { W::BoNotDelivered })))])),
            ("details", Out::A(details)),
            ("dispute", maybe(dispute, |x| x)),
            ("door", text(self.door_of(e))),
            ("fee", obj(vec![
                ("rows", Out::A(vec![row(s(W::ExPrice), coin.shown(&e.amount())), row(s(W::CandsQPremium), judge_fee)])),
                ("split", Out::A(vec![row(s(W::OrdersSplitBuyer), part(sp.map(|x| &x.0))), row(s(W::OrdersSplitSeller), part(sp.map(|x| &x.1))), row(s(W::OrdersSplitJudge), part(sp.map(|x| &x.2))), row(s(W::OrdersSplitBond), part(sp.map(|x| &x.3)))])),
            ])),
            ("head", obj(vec![
                ("amount", coin.out(&e.amount())),
                ("number", text(e.number())),
                ("past", if r.is_some_and(|r| r.row.past) { text(s(W::OrdersPastPill)) } else { Out::Null }),
                ("placed", text(crate::when::minute(e.placed()))),
                ("placedSecs", crate::when::secs(e.placed())),
                ("say", text(s(f.word))),
                ("shade", text(f.shade)),
                ("title", text(self.title_of(e))),
            ])),
            ("instance", text(if hides { String::new() } else { e.instance() })),
            ("kind", text(f.kind)),
            ("n", Out::N(e.n as u64)),
            ("offer", maybe(r.and_then(|r| r.offers.until), |t| obj(vec![("line", text(fill(W::PhoneBhNoteOffer, l, &[&self.title_of(e), &crate::when::minute(t)]))), ("untilSecs", crate::when::secs(t))]))),
            ("ops", list(&ops, |a| obj(vec![("act", text(*a)), ("enabled", Out::B(!lacks.contains(a))), ("fee", Out::B(fee(a))), ("label", text(s(word(a)))), ("why", text(if lacks.contains(a) { s(W::ErrEP6PASTLACKS) } else { String::new() }))]))),
            ("readOnly", Out::B(e.read_only())),
            ("record", obj(vec![
                ("box", Out::Null),
                ("empty", text(s(W::BoRecordNone))),
                ("rows", Out::A(events.iter().rev().map(|(t, x)| Out::A(vec![text(crate::when::day_here(*t)), text(s(event(&x.name).0)), text(x.tx.to_ascii_lowercase()), text(crate::when::minute(*t))])).collect())),
                ("secs", Out::A(events.iter().rev().map(|(t, _)| crate::when::secs(*t)).collect())),
            ])),
            ("said", Out::Null),
            ("stale", maybe(unread_order, |_| obj(vec![("at", text(self.sync_state().1)), ("secs", crate::when::secs(self.synced_at()))]))),
            ("term", maybe(term, |x| x)),
            ("unread", Out::N(self.unread_in(e))),
        ])
    }

    fn unread_in(&self, e: &Entry<'_>) -> u64 {
        let (Some(h), Some(o)) = (self.house(), e.order) else { return 0 };
        let Some(b) = h.bought().into_iter().find(|b| b.at.case.case_id.eq_ignore_ascii_case(&o.id)) else { return 0 };
        crate::chat::unread_of(&h, &b)
    }

    fn seller_wrote(&self, o: &crate::book::Order) -> bool {
        let Some(h) = self.house() else { return false };
        let Some(b) = h.bought().into_iter().find(|b| b.at.case.case_id.eq_ignore_ascii_case(&o.id)) else { return false };
        crate::chat::from_seller(&h, &b)
    }

    fn judge_out(&self, e: &Entry<'_>) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let read = self.judge_key(e).and_then(|(k, _)| self.inside.judge.get(&k));
        let card = match read {
            Some(Read::Is(c)) => Some(c),
            _ => None,
        };
        let c = card.cloned().unwrap_or_default();
        let token = e.token();
        let coin = e.money(&token, l);
        let v = e.row.and_then(|r| r.row.chain.as_ref());
        let accepted = v.is_some_and(|v| v.accepted != 0);
        let q = e.order.and_then(|o| {
            let (p, n) = (&o.pack.listing, usize::try_from(o.pack.receipt.candidate).ok()?);
            p.judges.get(n).map(|j| j.quote_hash.clone()).or_else(|| p.guilds.get(n.checked_sub(p.judges.len())?).map(|g| g.quote_hash.clone()))
        });
        let mut rows = vec![("copy", W::OrdersKvJudgeAddr, c.address.clone())];
        rows.extend(c.home.clone().map(|h| ("link", W::CandsHome, h)));
        rows.extend(c.guild.clone().map(|g| ("text", W::CandsGuild, g)));
        let mut quote = v.map(|v| vec![row(s(W::CandsQPremium), coin.shown(&v.premium.to_dec())), row(s(W::OrdersKvLf), coin.shown(&v.lf.to_dec())), row(s(W::PlSellerDeposit), coin.shown(&v.deposit.to_dec()))]).unwrap_or_default();
        let terms = e.order.and_then(|o| self.inside.lapse.get(&o.id)).copied();
        if let Some((accept, ruling, _)) = terms {
            quote.extend([row(s(W::LapseOfferWindowName), lasts(accept, l)), row(s(W::CandsQRuling), lasts(ruling, l))]);
        }
        obj(vec![
            ("box", match read {
                Some(Read::Not(n, d)) => {
                    let (_, next) = fault::words(n, "", l);
                    obj(vec![("head", text(s(W::CaseJudgeCardUnread))), ("next", text(if next.is_empty() { s(W::SyncTryLater) } else { next })), ("raw", text(format!("{n}\n{d}"))), ("rawTitle", text(s(W::U3RawError)))])
                }
                _ => Out::Null,
            }),
            ("law", obj(vec![
                ("details", Out::A(vec![row(s(W::CaseCovenantWord), c.word.clone()), row(s(W::Version), c.version.map(|v| v.to_string()).unwrap_or_default()), row(s(W::CasePublisher), c.address.clone())])),
                ("head", text(dot(&s(W::CaseJudgeCovenant), &s(W::CaseBound)))),
                ("text", text(c.text.clone().unwrap_or_default())),
            ])),
            ("loading", Out::B(card.is_none() && !matches!(read, Some(Read::Not(..))))),
            ("overview", obj(vec![("note", text(c.note.clone().unwrap_or_default())), ("noteHead", text(s(W::JudgeNote))), ("rows", list(rows, |(kind, k, v)| obj(vec![("k", text(s(k))), ("kind", text(kind)), ("v", text(v))])))])),
            ("pill", text(s(if accepted { W::OrdersJudgeAccepted } else { W::OrdersJudgeNotAccepted }))),
            ("quotes", obj(vec![
                ("details", Out::A(q.map(|q| row(s(W::CaseQuoteHash), q)).into_iter().collect())),
                ("head", text(dot(&s(W::CandsTabQuotes), &s(W::CasePricedAtOpen)))),
                ("lapse", obj(vec![("k", text(s(W::CandsQLapse))), ("v", text(terms.map(|(_, _, code)| s(lapse_word(code))).unwrap_or_default()))])),
                ("rows", Out::A(quote)),
            ])),
            ("shade", text(if accepted { "ok" } else { "grey" })),
            ("tab", Out::N(self.inside.tab as u64)),
            ("tabs", Out::A(vec![text(s(W::CandsTabOverview)), text(s(W::CandsLaw)), text(s(W::CandsTabQuotes))])),
            ("title", text(if c.name.is_empty() { short(&c.address) } else { c.name })),
        ])
    }

    fn docs_out(&self, e: &Entry<'_>) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let token = e.token();
        let coin = e.money(&token, l);
        let none = || obj(vec![("body", Out::Null), ("details", Out::A(Vec::new())), ("missing", Out::Null)]);
        let tabs = Out::A(vec![text(s(W::PlStepTerms)), text(s(W::PlSegGoods)), text(s(W::GoodsDeliveryNote)), text(s(W::CaseDigests))]);
        let Some(o) = e.order else {
            return obj(vec![("box", Out::Null), ("delivery", none()), ("digests", Out::A(Vec::new())), ("goods", none()), ("loading", Out::B(false)), ("missing", text(s(W::BoTermsMissing))), ("tab", Out::N(0)), ("tabs", tabs), ("terms", obj(vec![("head", text("")), ("ladder", Out::A(Vec::new())), ("rows", Out::A(Vec::new())), ("text", text("")), ("textHead", text(""))]))]);
        };
        let p = &o.pack.listing;
        let block = &p.terms.block;
        let seg = |md: &str, hash: &str, k: W| {
            let digest = block.get(hash).and_then(eravon_galeed::Value::as_str).map(str::to_string);
            let held = o.pack.attachments.iter().map(|a| a.text_md.clone()).find(|t| digest.as_deref().is_some_and(|d| eravon_goods::terms::segment_hash(t).eq_ignore_ascii_case(d)));
            let body = block.get(md).and_then(eravon_galeed::Value::as_str).map(str::to_string).or(held);
            obj(vec![("details", Out::A(digest.map(|d| row(s(k), d)).into_iter().collect())), ("missing", if body.is_none() { text(s(W::CaseTermsNotHeld)) } else { Out::Null }), ("body", maybe(body, text))])
        };
        let digests: Vec<Out> = std::iter::once(row(s(W::OrdersTerms), p.terms_hash.clone())).chain([("goodsHash", W::CaseGoodsDigest), ("deliveryHash", W::CaseDeliveryDigest)].into_iter().filter_map(|(k, w)| block.get(k).and_then(eravon_galeed::Value::as_str).map(|d| row(s(w), d)))).collect();
        let n = usize::try_from(o.pack.receipt.candidate).unwrap_or(0);
        let judge = p.judges.get(n).map(|j| j.judge.clone()).or_else(|| p.guilds.get(n.saturating_sub(p.judges.len())).map(|g| g.address.clone())).unwrap_or_default();
        obj(vec![
            ("box", Out::Null),
            ("delivery", seg("delivery_md", "deliveryHash", W::CaseDeliveryDigest)),
            ("digests", Out::A(digests)),
            ("goods", seg("goods_md", "goodsHash", W::CaseGoodsDigest)),
            ("loading", Out::B(false)),
            ("missing", Out::Null),
            ("tab", Out::N(self.inside.tab as u64)),
            ("tabs", tabs),
            ("terms", obj(vec![
                ("head", text(s(W::CaseKeyTerms))),
                ("ladder", list(p.order.ladder.iter().enumerate(), |(i, r)| row(fill(W::PlRungN, l, &[&(i + 1).to_string()]), format!("{} {}%", s(W::PlToBuyer), r.buyer_bps / 100)))),
                ("rows", Out::A(vec![
                    row(s(W::OrdersAmount), coin.shown(&p.order.amount.to_dec())),
                    row(s(W::GoodsT1), lasts(p.order.delivery_window, l)),
                    row(s(W::GoodsT2), lasts(p.order.confirm_window, l)),
                    row(s(W::SetOpenWindow), lasts(p.order.open_window, l)),
                    row(s(W::CaseBuyerMayOpen), s(if p.order.buyer_may_open { W::Yes } else { W::CaseNo })),
                    row(s(W::CandsJudges), judge.to_ascii_lowercase()),
                    row(s(W::IdSeatAuthor), p.order.seller_key.to_ascii_lowercase()),
                    row(s(W::SetPayout), p.order.seller_payout.to_ascii_lowercase()),
                ])),
                ("text", text(p.terms_text.clone())),
                ("textHead", text(s(W::PlTerms))),
            ])),
        ])
    }

    fn seller_out(&self, e: &Entry<'_>) -> Out {
        let l = self.lang;
        let who = e.seller();
        let (state, rows, b) = match self.inside.history.get(&who) {
            Some(Whole::Read(rows, _)) => ("ok", rows.iter().map(|(k, v)| row(history_word(k, l), v.clone())).collect(), Out::Null),
            Some(Whole::Failed(n, d)) => ("error", Vec::new(), fault::boxed(n, d, l)),
            _ => ("loading", Vec::new(), Out::Null),
        };
        obj(vec![("history", obj(vec![
            ("body", obj(vec![("box", b), ("rows", Out::A(rows)), ("state", text(state))])),
            ("full", text(who.clone())),
            ("note", text(say(W::PlHistoryParty, l))),
            ("who", text(short(&who))),
        ]))])
    }

    fn lapses_out(&self, e: &Entry<'_>) -> Out {
        let l = self.lang;
        let q = e.order.and_then(|o| self.inside.lapse.get(&o.id).copied());
        let Some((accept, ruling, code)) = q else { return obj(vec![("lapse", Out::Null)]) };
        let guild = seat_of(e).is_some_and(|s| s.guild.is_some());
        obj(vec![("lapse", obj(vec![
            ("rows", lapse_rows(guild, accept, ruling, code, l)),
            ("terms", Out::A(vec![row(say(W::LapseOfferWindowName, l), lasts(accept, l)), row(say(W::CandsQRuling, l), lasts(ruling, l))])),
            ("title", text(self.judge_said(e))),
        ]))])
    }

    fn ship_stands(&self, e: &Entry<'_>) -> Option<(&'static str, bool)> {
        use eravon_casepost::post;
        let (h, o) = (self.house()?, e.order?);
        let b = h.bought().into_iter().find(|b| b.at.case.case_id.eq_ignore_ascii_case(&o.id))?;
        let marks: Marks = h.ship_marks(&b.at.case).unwrap_or_default();
        if self.way_now(&o.id).ship == Some(false) {
            return None;
        }
        if let Ok(Some((id, _))) = h.ship_last(&b.at) {
            let state = match h.ship_state(&b.at, &id) {
                None => "elsewhere",
                Some(d) if d.done() => "sent",
                Some(d) if d.state == post::SENDING => "sending",
                Some(_) => "failed",
            };
            return Some((state, marks.letter.as_ref() == Some(&id)));
        }
        let accepted = h.case(&b.at.case).is_some_and(|c| c.members.judge_accepted());
        Some((match (accepted, marks.asked && marks.auto) {
            (false, true) => "auto",
            (false, false) => "later",
            (true, true) => "hold",
            (true, false) => "notSent",
        }, false))
    }

    fn ship_out(&self, e: &Entry<'_>) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let token = e.token();
        let coin = e.money(&token, l);
        let stands = self.ship_stands(e);
        let label = self.ship_book().default_one().map(|k| k.address.label.clone()).unwrap_or_default();
        let asked = e.order.is_some_and(|o| self.way_now(&o.id).ship == Some(true));
        let at = self.house().zip(e.order).and_then(|(h, o)| {
            let b = h.bought().into_iter().find(|b| b.at.case.case_id.eq_ignore_ascii_case(&o.id))?;
            h.ship_last_at(&b.at)
        });
        let ship = stands.map(|(state, _)| {
            let (go, words) = match state {
                "later" => ("", say(W::ShipAfterAccept, l).to_string()),
                "auto" => ("book", fill(W::ShipAutoAt, l, &[&label])),
                "hold" => ("send", say(W::ShipAutoHold, l).to_string()),
                "sending" => ("send", say(W::MsgSending, l).to_string()),
                "sent" => ("send", fill(W::ShipSentAt, l, &[&at.map(crate::when::minute).unwrap_or_default()])),
                "elsewhere" => ("send", say(W::ShipElsewhere, l).to_string()),
                "failed" => ("messages", say(W::MsgNotDelivered, l).to_string()),
                _ => ("send", say(W::ShipNotSent, l).to_string()),
            };
            obj(vec![("asked", Out::B(asked)), ("go", text(go)), ("state", text(state)), ("words", text(words))])
        });
        let deadline = e.row.map_or(0, |r| r.row.deadline);
        let opened = e.row.and_then(|r| r.row.chain.as_ref()).is_some_and(|v| v.phase != 0);
        vec![
            ("autoSent", Out::B(stands.is_some_and(|(s, auto)| s == "sent" && auto))),
            ("chat", obj(vec![("case", Out::B(opened)), ("unread", Out::N(self.unread_in(e)))])),
            ("order", obj(vec![
                ("amount", coin.out(&e.amount())),
                ("basics", obj(vec![("number", text(e.number()))])),
                ("due", crate::fmt::due(deadline, self.secs())),
                ("name", text(self.title_of(e))),
                ("seller", text(short(&e.seller()))),
                ("ship", maybe(ship, |x| x)),
            ])),
        ]
    }
}

fn percent(part: &str, whole: &str) -> u64 {
    use eravon_terms::u256::U256;
    let (Some(a), Some(b)) = (U256::from_dec(part), U256::from_dec(whole)) else { return 0 };
    if b.is_zero() {
        return 0;
    }
    (0..=100u64).rev().find(|n| a.mul_wide(&U256::from_u64(100)).narrow().is_some_and(|x| b.mul_wide(&U256::from_u64(*n)).narrow().is_some_and(|y| y.cmp_u(&x) != std::cmp::Ordering::Greater))).unwrap_or(0)
}

pub(crate) fn share(part: &str, whole: &str) -> String {
    format!("{}%", percent(part, whole))
}

fn ended_word(e: eravon_orders::status::Ended) -> W {
    use eravon_orders::status::Ended as E;
    match e {
        E::DeliveryLate => W::OrdersEndDeliveryLate,
        E::NotAccepted => W::OrdersEndNotAccepted,
        E::SellerRefund => W::OrdersEndSellerRefund,
        E::Declined => W::OrdersEndDeclined,
        E::Resigned => W::OrdersEndResigned,
        E::NoneDrawn => W::OrdersEndNoneDrawn,
        E::ResignedInDispute => W::OrdersEndResignedInDispute,
        E::DisputedAfterResign => W::OrdersEndDisputedAfterResign,
        E::JudgeLate => W::OrdersEndJudgeLate,
    }
}

#[cfg(test)]
mod tests {
    use super::mains;

    const ALL: [&str; 7] = ["advance", "commit", "confirm", "confirmHand", "dispute", "settle", "sweep"];

    #[test]
    fn the_first_key_of_each_state_is_the_one_that_was_approved() {
        for (kind, done, hands, main, lead) in [
            ("await-confirm", false, true, &["confirmHand", "dispute"][..], Some("confirmHand")),
            ("await-confirm", false, false, &["confirm", "dispute"], Some("confirm")),
            ("confirm-passed", false, true, &["confirmHand", "confirm"], Some("confirmHand")),
            ("confirm-passed", false, false, &["confirm"], Some("confirm")),
            ("confirm-handed", false, true, &["confirm"], None),
            ("await-accept", false, true, &[], None),
            ("await-delivery", false, true, &[], None),
            ("await-redraw", false, true, &[], None),
            ("disputed", false, true, &["commit"], None),
            ("judge-overdue", false, true, &["advance"], Some("advance")),
            ("delivery-overdue", false, true, &["advance"], Some("advance")),
            ("accept-overdue", false, true, &["advance"], Some("advance")),
            ("ruled", true, true, &["sweep", "export"], Some("sweep")),
        ] {
            assert_eq!(mains(kind, done, hands, &ALL), (main.to_vec(), lead), "victim: a buyer with no ETH whose first key stops at a fee: {kind}");
        }
        assert_eq!(mains("completed", true, true, &[]), (vec!["export"], None));
        assert_eq!(mains("await-confirm", false, true, &["confirm", "dispute"]), (vec!["confirm", "dispute"], Some("confirm")), "what is not offered is not put first");
    }
}
