use crate::acting::{self, At, Card, Fees, Job, Look, What};
use crate::fault;
use crate::fmt::{code, dot, due, lasts, native, row, short, Coin};
use crate::gate::native_name;
use crate::orders::{title_said, Entry};
use crate::own::{own, owned, Own as O};
use crate::say::{fill, list, maybe, obj, say, str_of, text, Lang, Word as W};
use crate::web::{unstored, Args, Go, How, Reply, Standing, Trouble, Web};
use eravon_after::act::{self, Offer};
use eravon_after::fault::Fault;
use eravon_buyer::page::holding;
use eravon_buyer::page::out::{Gone, Went};
use eravon_buyer::page::send::Key;
use eravon_literals::json::{Out, Raw};
use eravon_terms::u256::U256;
use std::collections::BTreeMap;
use std::rc::Rc;

const OFTEN_MS: u64 = 4_000;
const SELDOM_MS: u64 = 15_000;
const LIVELY_MS: u64 = 120_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Ext,
    Usdc,
}

impl Way {
    pub fn word(self) -> &'static str {
        match self {
            Way::Ext => "ext",
            Way::Usdc => "usdc",
        }
    }
}

pub struct Flow {
    pub what: What,
    pub key: String,
    pub from: (&'static str, &'static str),
    pub way: Option<Way>,
    pub paid: Option<Way>,
    pub token: Option<String>,
    pub took: Option<String>,
}

#[derive(Default)]
pub struct Seen {
    pub look: Option<Look>,
    pub job: Option<u64>,
    pub at_ms: u64,
}

pub struct Running {
    pub what: What,
    pub legs: usize,
}

pub struct Over {
    pub said: Result<String, Fault>,
    pub have: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ext {
    #[default]
    Idle,
    Asking,
    Refused,
    WrongChain,
    Account,
    Waiting,
}

pub struct Outside {
    pub state: Ext,
    pub base: Option<U256>,
    pub have: Option<U256>,
    pub asked: U256,
    pub job: Option<u64>,
    pub at_ms: u64,
}

impl Default for Outside {
    fn default() -> Outside {
        Outside { state: Ext::Idle, base: None, have: None, asked: U256::ZERO, job: None, at_ms: 0 }
    }
}

pub struct Offered {
    pub got: Option<Result<Offer, Fault>>,
    pub now: u64,
    pub link: String,
    pub call: bool,
    pub job: Option<u64>,
    pub none: bool,
    pub sig: Option<String>,
}

#[derive(Default)]
pub struct After {
    pub flow: Option<Flow>,
    pub looks: BTreeMap<(What, String), Seen>,
    pub runs: BTreeMap<String, Running>,
    pub over: BTreeMap<(What, String), Over>,
    pub ext: Outside,
    pub offers: BTreeMap<String, Offered>,
    pub lf_open: bool,
    pub handed: Option<(String, String)>,
    pub sent_in_chat: Option<String>,
    pub drew: BTreeMap<String, u64>,
    pub stale: bool,
    pub fuel: crate::fuel::Fuels,
    staging: Vec<(crate::proof::Staging, Run)>,
}

pub(crate) const PAGES: [(&str, What); 11] = [
    ("confirm-hand", What::Confirm),
    ("confirm-send", What::Confirm),
    ("cancel", What::Cancel),
    ("expire", What::Expire),
    ("refund", What::Dispute),
    ("settle", What::Settle),
    ("advance", What::Advance),
    ("sweep", What::Sweep),
    ("outcome", What::Redraw),
    ("fee-gate", What::Open),
    ("tx-run", What::Open),
];

const E_CANCEL_OPENED: &str = eravon_buyer::buyer::E_CANCEL_OPENED;

const PROOFS: [&str; 2] = ["evidence", "chat-evidence"];

fn what_of(screen: &str) -> Option<What> {
    PAGES.iter().find(|(s, _)| *s == screen).map(|(_, w)| *w)
}

pub(crate) fn screen_of(what: What) -> &'static str {
    match what {
        What::Confirm => "confirm-send",
        What::Cancel => "cancel",
        What::Expire => "expire",
        What::Dispute => "refund",
        What::Settle => "settle",
        What::Advance => "advance",
        What::Sweep => "sweep",
        What::Commit => "evidence",
        What::Open | What::Redraw => "tx-run",
    }
}

pub(crate) fn place_of(e: &Entry<'_>) -> String {
    format!("{} {}", e.chain(), e.instance())
}

fn unread(f: &Fault) -> bool {
    let (n, _) = acting::named(f);
    eravon_watch::act::unread(&n)
}

fn zero(raw: &str) -> bool {
    raw.trim_start_matches('0').is_empty()
}

fn copied(k: impl Into<String>, full: &str) -> Out {
    Out::A(vec![text(k), text(short(full)), obj(vec![("copy", text(full)), ("mono", Out::B(true))])])
}

fn whole(k: impl Into<String>, full: &str) -> Out {
    Out::A(vec![text(k), text(full), obj(vec![("mono", Out::B(true))])])
}

fn share(bps: u64) -> String {
    if bps % 100 == 0 { format!("{}%", bps / 100) } else { format!("{}.{:02}%", bps / 100, bps % 100) }
}

struct Head {
    label: String,
    amount: Out,
    keeps: Option<String>,
    lines: Vec<String>,
    split: Option<(Out, Out, u64)>,
}

impl Head {
    fn of(label: impl Into<String>, amount: Out, lines: Vec<String>) -> Head {
        Head { label: label.into(), amount, keeps: None, lines, split: None }
    }

    fn out(self) -> Out {
        obj(vec![
            ("amount", self.amount),
            ("keeps", maybe(self.keeps, text)),
            ("label", text(self.label)),
            ("lines", list(self.lines, text)),
            ("split", maybe(self.split, |(a, b, share)| obj(vec![("a", a), ("b", b), ("share", Out::N(share))]))),
        ])
    }
}

fn cell(label: impl Into<String>, value: impl Into<String>) -> Out {
    obj(vec![("label", text(label)), ("value", text(value))])
}

impl Web {
    fn after_entry(&self, screen: &str) -> Option<Entry<'_>> {
        let key = self.after.flow.as_ref().filter(|f| ["fee-gate", "tx-run"].contains(&screen) || what_of(screen) == Some(f.what)).map(|f| f.key.clone());
        let mut all = self.entries();
        let at = key.and_then(|k| all.iter().position(|e| place_of(e) == k)).or_else(|| all.iter().position(|e| e.n == self.order_n))?;
        Some(all.swap_remove(at))
    }

    fn after_what(&self, screen: &str) -> Option<What> {
        match screen {
            "fee-gate" | "tx-run" => self.after.flow.as_ref().map(|f| f.what),
            s => what_of(s),
        }
    }

    pub(crate) fn after_me(&self) -> Option<String> {
        let key = self.after.flow.as_ref().map(|f| f.key.clone());
        match key.and_then(|k| self.entry_by(&k)) {
            Some(e) => self.acts_for(e.chain(), &e.buyer()),
            None => self.address(),
        }
    }

    pub(crate) fn at_of(&self, e: &Entry<'_>) -> Option<At> {
        Some(At { on: self.on(e.chain())?, me: self.acts_for(e.chain(), &e.buyer())?, case: e.row?.case(), orders: self.held_on(e.chain()) })
    }

    pub(crate) fn arrive_after(&self, screen: &str, with: &Args) -> Option<(&'static str, &'static str)> {
        let to = PAGES.iter().find(|(s, _)| *s == screen)?.0;
        if ["fee-gate", "tx-run"].contains(&to) {
            return match self.after.flow {
                Some(_) => Some((to, self.after_sub(to))),
                None => Some(("orders", self.orders_sub("orders", ""))),
            };
        }
        let n = with.n.and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        if !self.entries().iter().any(|e| e.n == n) {
            return Some(("orders", self.orders_sub("orders", "")));
        }
        let to = if to == "confirm-hand" && self.entries().iter().any(|e| e.n == n && self.agent_order(e)) { "confirm-send" } else { to };
        Some((to, if n == self.order_n { self.after_sub(to) } else { self.first_sub(to) }))
    }

    fn first_sub(&self, screen: &str) -> &'static str {
        match screen {
            "confirm-hand" | "expire" | "advance" => "review",
            "settle" => "read",
            "sweep" => "reading",
            "outcome" => "split-later",
            _ => "loading",
        }
    }

    pub(crate) fn settle_after(&mut self, screen: &str, with: &Args) {
        let Some(what) = what_of(screen) else { return };
        if ["fee-gate", "tx-run"].contains(&screen) {
            return;
        }
        self.order_n = with.n.and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        self.sync(false);
        let Some(key) = self.entries().iter().find(|e| e.n == self.order_n).map(place_of) else { return };
        if screen == "outcome" {
            return;
        }
        if !self.after.runs.contains_key(&key) {
            self.after.over.remove(&(what, key.clone()));
        }
        (self.after.lf_open, self.after.fuel.going) = (false, false);
        let sub = self.first_sub(screen);
        self.after.flow = Some(Flow { what, key: key.clone(), from: (PAGES.iter().find(|(s, _)| *s == screen).map_or("order", |(s, _)| *s), sub), way: None, paid: None, token: None, took: None });
        match screen {
            "confirm-hand" => self.hands_again(&key),
            "settle" => {
                if !self.after.offers.contains_key(&key) {
                    self.scans_offers(&key);
                }
            }
            _ => self.weighs_up(what, &key),
        }
    }

    pub(crate) fn weighs_again(&mut self, chain: u64) {
        let Some((what, key, screen)) = self.after.flow.as_ref().map(|f| (f.what, f.key.clone(), f.from.0)) else { return };
        let here = self.is_here(screen) && what != What::Commit && key.starts_with(&format!("{chain} "));
        if here && !self.after.runs.contains_key(&key) && !self.after.over.contains_key(&(what, key.clone())) {
            self.weighs_up(what, &key);
        }
    }

    pub(crate) fn entry_place(&self, key: &str) -> Option<Entry<'_>> {
        self.entry_by(key)
    }

    pub(crate) fn goes_after_fuel(&mut self, what: What) -> Option<Reply> {
        match self.presses(what, Some(Way::Usdc))? {
            Go::Done(r) => Some(r),
            _ => None,
        }
    }

    fn entry_by(&self, key: &str) -> Option<Entry<'_>> {
        self.entries().into_iter().find(|e| place_of(e) == key)
    }

    fn job_of(&self, what: What, key: &str) -> Option<Job> {
        Some(match what {
            What::Confirm => Job::Confirm,
            What::Cancel => Job::Cancel,
            What::Expire => Job::Expire,
            What::Dispute => Job::Dispute,
            What::Advance => Job::Advance,
            What::Open => Job::Open,
            What::Redraw => Job::Redraw,
            What::Settle => Job::Settle(Box::new(self.after.offers.get(key)?.got.as_ref()?.as_ref().ok()?.clone())),
            What::Sweep => Job::Sweep(self.after.flow.as_ref().filter(|f| f.key == key).and_then(|f| f.token.clone())),
            What::Commit => Job::Commit(self.proof_manifest(key)?),
        })
    }

    pub(crate) fn weighs_up(&mut self, what: What, key: &str) {
        let at = (what, key.to_string());
        if self.after.looks.get(&at).is_some_and(|s| self.runs(s.job)) {
            return;
        }
        let Some(ground) = self.entry_by(key).and_then(|e| self.at_of(&e)) else { return };
        let job = if what == What::Sweep { None } else { self.job_of(what, key) };
        if job.is_none() && what != What::Sweep {
            return;
        }
        let slot = at.clone();
        let id = self.read(move || acting::look(&ground, job.as_ref(), what), move |w, said| {
            let now_ms = w.now_ms;
            let s = w.after.looks.entry(slot).or_default();
            (s.job, s.at_ms) = (None, now_ms);
            s.look = Some(said.unwrap_or_else(|| Look { card: Err(Fault::new("E_CHAIN_UNREAD", "")), gate: Err(Fault::new("E_CHAIN_UNREAD", "")), fees: None, now: None }));
        });
        self.after.looks.entry(at).or_default().job = Some(id);
    }

    pub(crate) fn look_at(&self, what: What, key: &str) -> Option<&Look> {
        self.after.looks.get(&(what, key.to_string())).and_then(|s| s.look.as_ref())
    }

    fn here_look(&self, screen: &str) -> Option<&Look> {
        self.look_at(self.after_what(screen)?, &place_of(&self.after_entry(screen)?))
    }

    pub(crate) fn begins(&mut self, key: &str, job: Job) -> bool {
        if self.after.runs.contains_key(key) {
            return false;
        }
        let Some((at, have)) = self.entry_by(key).and_then(|e| Some((self.at_of(&e)?, e.row.and_then(|r| r.budget.as_ref()).and_then(|b| b.as_ref().ok()).map(|b| b.have.clone()).unwrap_or_else(|| e.amount())))) else { return false };
        let Some(k) = self.key_of(&at.me) else { return false };
        let what = job.what();
        self.after.over.remove(&(what, key.to_string()));
        self.after.runs.insert(key.to_string(), Running { what, legs: 0 });
        let run = Run { key: key.to_string(), at, job, signer: Rc::new(k), gone: Vec::new(), have };
        if what != What::Commit {
            self.runs_on(run, Default::default());
            return true;
        }
        match self.stages_proof() {
            Some(slot) => self.after.staging.push((slot, run)),
            None => self.ends(run, Err(Fault::new("E_VAULT_LOCKED", ""))),
        }
        true
    }

    pub(crate) fn after_staged(&mut self) {
        while let Some(i) = self.after.staging.iter().position(|(s, _)| s.borrow().is_some()) {
            let (slot, run) = self.after.staging.remove(i);
            let said = slot.borrow_mut().take();
            match said {
                Some(Err((n, d))) => self.ends(run, Err(Fault::new(n, d))),
                _ => self.runs_on(run, Default::default()),
            }
        }
    }

    pub(crate) fn proof_runs(&self, key: &str) -> Option<bool> {
        self.after.runs.get(key).filter(|r| r.what == What::Commit).map(|_| self.after.staging.iter().any(|(_, r)| r.key == key))
    }

    pub(crate) fn commits_from(&mut self, key: &str, screen: &'static str, sub: &'static str) {
        self.after.over.remove(&(What::Commit, key.to_string()));
        self.after.looks.remove(&(What::Commit, key.to_string()));
        self.after.fuel.going = false;
        self.after.flow = Some(Flow { what: What::Commit, key: key.to_string(), from: (screen, sub), way: None, paid: None, token: None, took: None });
        self.weighs_up(What::Commit, key);
    }

    fn runs_on(&mut self, r: Run, book: eravon_chain_page::book::Book) {
        let (at, job, gone, signer) = (r.at.clone(), r.job.clone(), r.gone.clone(), r.signer.clone());
        self.read_on(book, move || acting::goes(&at, &job, &gone, Some(signer.bytes())), move |w, said, book| match said {
            Some((_, Some(leg))) => {
                let (on, call) = (r.at.on.clone(), leg.call.clone());
                let (act, case) = (r.job.what().word(), r.at.case.case_id.clone());
                w.sends_leg(on, leg, act, &case, move |w, ended| {
                    let mut r = r;
                    if let Some(x) = w.after.runs.get_mut(&r.key).filter(|_| matches!(ended.went, Went::Mined(_))) {
                        x.legs += 1;
                    }
                    r.gone.push(Gone { call, went: ended.went });
                    w.runs_on(r, book);
                });
            }
            Some((said, None)) => w.ends(r, said),
            None => w.ends(r, Err(Fault::new("E_CHAIN_UNREAD", ""))),
        });
    }

    fn ends(&mut self, r: Run, said: Result<Option<String>, Fault>) {
        let what = r.job.what();
        self.after.fuel.going = false;
        self.after.runs.remove(&r.key);
        let at = (what, r.key.clone());
        self.after.looks.remove(&at);
        let went = said.map(Option::unwrap_or_default);
        let ok = went.is_ok();
        self.after.over.insert(at, Over { said: went, have: r.have });
        self.sync(true);
        if let Job::Commit(m) = &r.job {
            self.proof_lodged(&r.key, m, ok);
        }
        if what == What::Redraw || !self.after.flow.as_ref().is_some_and(|f| f.key == r.key && f.what == what) {
            return;
        }
        let proof = what == What::Commit && ["evidence", "chat-evidence"].iter().any(|s| self.is_here(s));
        if self.is_here("tx-run") || (self.is_here("refund") && what == What::Dispute) || self.is_here("fee-gate") || proof {
            let (screen, sub) = if ok && what == What::Commit { ("evidence", self.proof_done()) } else if ok && what != What::Open { (screen_of(what), "done") } else { ("tx-run", self.after_sub("tx-run")) };
            let opened_first = |w: &Web| w.over_here("cancel").and_then(|o| o.said.as_ref().err()).is_some_and(|f| acting::named(f).0 == E_CANCEL_OPENED);
            let (screen, sub) = if what == What::Cancel && opened_first(self) { ("cancel", "barred-opened") } else { (screen, sub) };
            let (screen, sub) = if !ok && what == What::Dispute && ["down", "reverted"].contains(&sub) { ("refund", "revert") } else { (screen, sub) };
            let args = self.after_args();
            let r = self.go(screen, sub, How::Replace, args);
            self.leads(r);
        }
    }

    pub(crate) fn after_live(&self, screen: &str) -> Option<&'static str> {
        if screen == "fee-usdc" {
            return Some(self.fee_usdc_sub());
        }
        what_of(screen).map(|_| self.after_sub(screen))
    }

    pub(crate) fn after_args(&self) -> Args {
        let n = self.after.flow.as_ref().and_then(|f| self.entry_by(&f.key)).map_or(self.order_n, |e| e.n);
        Args { n: Some(n as u64), ..Args::default() }
    }

    pub(crate) fn draws(&mut self) {
        let due: Vec<String> = self.entries().iter().filter(|e| !e.read_only() && e.word() == Some(eravon_orders::status::Word::AwaitRedraw)).map(place_of).collect();
        for key in due {
            if self.after.drew.get(&key).is_some_and(|t| self.now_ms < t + LIVELY_MS) {
                continue;
            }
            self.after.drew.insert(key.clone(), self.now_ms);
            self.begins(&key, Job::Redraw);
        }
    }

    fn over_here(&self, screen: &str) -> Option<&Over> {
        self.after.over.get(&(self.after_what(screen)?, place_of(&self.after_entry(screen)?)))
    }

    pub(crate) fn after_sub(&self, screen: &str) -> &'static str {
        let Some(e) = self.after_entry(screen) else { return self.first_sub(screen) };
        let key = place_of(&e);
        let running = self.after.runs.get(&key);
        let look = self.here_look(screen);
        let over = self.over_here(screen);
        let done = over.is_some_and(|o| o.said.is_ok());
        let gate = look.and_then(|l| l.gate.as_ref().err());
        let card_bad = look.and_then(|l| l.card.as_ref().err());
        match screen {
            "tx-run" => match (running, over) {
                (Some(_), _) | (None, None) => "sending",
                (_, Some(Over { said: Ok(_), .. })) => "done",
                (_, Some(Over { said: Err(f), .. })) => run_word(f),
            },
            "fee-gate" => self.gate_sub(look),
            "confirm-hand" => match &self.after.handed {
                _ if e.word().is_some_and(|w| w.ended()) => "submitted",
                Some((k, _)) if *k == key => if self.after.sent_in_chat.as_ref() == Some(&key) { "sent-in-chat" } else if e.row.is_some_and(|r| r.row.handed) { "seen-again" } else { "signed" },
                _ if self.waits() => "signing",
                _ if self.after.stale => "fail-stale",
                _ if e.word() == Some(eravon_orders::status::Word::ConfirmPassed) => "late",
                _ => "review",
            },
            "confirm-send" => if done { "done" } else if card_bad.is_some() { "read-fail" } else if look.is_none() { "loading" } else { "review" },
            "cancel" => {
                let paid = e.row.and_then(|r| r.budget.as_ref()).and_then(|b| b.as_ref().ok()).is_some_and(|b| !zero(&b.have));
                if done {
                    return "done";
                }
                if e.order.is_none() {
                    return "no-pack";
                }
                match gate.or_else(|| over.and_then(|o| o.said.as_ref().err()).filter(|f| acting::named(f).0 == E_CANCEL_OPENED)) {
                    Some(f) if acting::named(f).0 == E_CANCEL_OPENED => "barred-opened",
                    Some(f) if acting::gate_of(f) == Some("stage") => "barred-held",
                    Some(f) if !unread(f) => "barred-precheck",
                    _ if look.is_none() => "loading",
                    _ if paid => "review-paid",
                    _ => "review",
                }
            }
            "expire" => {
                if done {
                    return "done";
                }
                if e.order.is_none() {
                    return "no-pack";
                }
                match gate.map(|f| acting::named(f).0) {
                    Some(n) if n == "E_P6_OPENED" || n == eravon_buyer::seller::E_OPEN_OPENED => "fail-opened",
                    Some(n) if n == act::E_P6_NOTHING => "emptied",
                    Some(_) => "budget-unread",
                    None if e.row.and_then(|r| r.budget.as_ref()).is_some_and(|b| b.as_ref().is_ok_and(|b| b.revoked)) => "review-revoked",
                    None => "review",
                }
            }
            "refund" => {
                if done {
                    return "done";
                }
                if e.row.is_some_and(|r| r.row.handed) {
                    return "handed";
                }
                if let Some(r) = running.filter(|r| r.what == What::Dispute) {
                    return if r.legs == 0 && self.lf_owed(look) { "sending-fee" } else { "sending-apply" };
                }
                match gate.map(|f| acting::named(f).0) {
                    Some(n) if n == "E_DISPUTE_WINDOW" => return "window-passed",
                    Some(n) if n == "E_P6_HANDED" => return "handed",
                    Some(n) if n != acting::LF_SHORT => return "read-fail",
                    _ => {}
                }
                match look.map(|l| &l.card) {
                    None => "loading",
                    Some(Ok(Card::Refund { view, mine, .. })) => {
                        if over.is_some_and(|o| o.said.is_err()) {
                            return "revert";
                        }
                        let need = U256::from_dec(&view.need).unwrap_or(U256::ZERO);
                        if need.is_zero() {
                            if zero(&view.lf) { "review" } else { "lf-arrived" }
                        } else if self.after.lf_open {
                            if zero(&view.stray) { "lf-pay" } else { "lf-waiting" }
                        } else if need.cmp_u(mine) != std::cmp::Ordering::Greater {
                            "lf-from-key"
                        } else {
                            "lf-short"
                        }
                    }
                    _ => "read-fail",
                }
            }
            "settle" => self.settle_sub(&key, done, e.word() == Some(eravon_orders::status::Word::Disputed)),
            "advance" => match e.word() {
                _ if done => "done",
                Some(eravon_orders::status::Word::DeliveryOverdue) => "delivery-overdue",
                Some(eravon_orders::status::Word::AcceptOverdue) => "accept-overdue",
                Some(eravon_orders::status::Word::ConfirmPassed) => "confirm-passed",
                Some(eravon_orders::status::Word::JudgeOverdue) => "judge-overdue",
                _ => "review",
            },
            "sweep" => match look.map(|l| &l.card) {
                _ if done => "done",
                None => "reading",
                Some(Ok(Card::Sweep(all, read))) => {
                    let (ok, bad) = (all.iter().any(|o| o.got.is_ok()), all.iter().any(|o| o.got.is_err()));
                    match (ok, bad) {
                        (_, false) if !ok => "nothing",
                        (true, false) => "rows",
                        (true, true) => "unread-some",
                        _ if *read => "unread-some",
                        _ => "read-fail",
                    }
                }
                _ => "read-fail",
            },
            _ => match e.word() {
                Some(eravon_orders::status::Word::Completed) => "completed",
                Some(eravon_orders::status::Word::Refunded) => "refunded",
                Some(eravon_orders::status::Word::Settled) => "settled",
                Some(eravon_orders::status::Word::Ruled) => "ruled",
                Some(eravon_orders::status::Word::Lapsed) => "lapsed",
                _ => "split-later",
            },
        }
    }

    fn lf_owed(&self, look: Option<&Look>) -> bool {
        matches!(look.map(|l| &l.card), Some(Ok(Card::Refund { view, .. })) if !zero(&view.need))
    }

    fn settle_sub(&self, key: &str, done: bool, disputed: bool) -> &'static str {
        if done {
            return "done";
        }
        let Some(o) = self.after.offers.get(key) else { return "read" };
        if self.runs(o.job) {
            return if o.link.is_empty() { "scanning" } else { "entry-offer" };
        }
        match &o.got {
            None if o.none => "scan-none",
            None => "read",
            Some(Err(f)) => match acting::named(f).0.as_str() {
                "E_P6_SETTLE_UNPOSTED" | "E_LINK_UNPOSTED" => "unposted",
                "E_P3_OFFER_RETIRED" => "retired",
                "E_P6_SETTLE_EXPIRED" => "lapsed",
                _ => "link-bad",
            },
            Some(Ok(_)) if o.sig.is_some() => "signed",
            Some(Ok(_)) if self.waits() => "signing",
            Some(Ok(x)) if x.st.expiry < o.now => "lapsed",
            Some(Ok(_)) if o.call => "call",
            Some(Ok(_)) => if disputed { "review-disputed" } else { "review" },
        }
    }

    fn gate_sub(&self, look: Option<&Look>) -> &'static str {
        let way = self.after.flow.as_ref().and_then(|f| f.way);
        let fees = look.and_then(|l| l.fees.as_ref());
        if let Some(Way::Usdc) = way {
            return self.usdc_sub();
        }
        if let (Some(Way::Ext), Some(Ok(f))) = (way, fees) {
            let x = &self.after.ext;
            return match x.state {
                _ if f.reaches(&x.have.unwrap_or(f.have)) => "ext-arrived",
                Ext::Idle => "ext",
                Ext::Asking => "ext-asking",
                Ext::Refused => "ext-refused",
                Ext::WrongChain => "ext-wrong-chain",
                Ext::Account => "ext-account",
                Ext::Waiting => "ext-waiting",
            };
        }
        match (look, fees) {
            (None, _) => "reading",
            (_, Some(Ok(f))) if f.short() => if self.fuel_ways().contains(&Way::Usdc) { "short" } else { "usdc-none-on-chain" },
            (_, Some(Ok(_))) => "enough",
            _ => "unread",
        }
    }

    fn fuel_ways(&self) -> Vec<Way> {
        let chain = self.after_entry("fee-gate").map_or(0, |e| e.chain());
        let usdc = eravon_wallet::gasless::usdc_on(chain).is_some();
        if usdc { vec![Way::Ext, Way::Usdc] } else { vec![Way::Ext] }
    }

    pub(crate) fn presses(&mut self, what: What, paid: Option<Way>) -> Option<Go> {
        let key = self.after.flow.as_ref().filter(|f| f.what == what)?.key.clone();
        let args = self.after_args();
        if self.after.runs.contains_key(&key) {
            return Some(Go::Done(self.go("tx-run", "sending", How::Replace, args)));
        }
        let job = self.job_of(what, &key)?;
        if !self.begins(&key, job) {
            return Some(Go::Done(Reply::stay().failed()));
        }
        if let Some(f) = self.after.flow.as_mut() {
            f.paid = paid;
        }
        let (screen, sub) = if what == What::Dispute { ("refund", self.after_sub("refund")) } else if what == What::Commit { ("evidence", "sealing") } else { ("tx-run", "sending") };
        Some(Go::Done(self.go(screen, sub, How::Replace, args)))
    }

    pub(crate) fn aftering(&mut self, here: &str, name: &str, args: &Raw, with: &Args) -> Option<Go> {
        if self.standing() != Standing::Open {
            return None;
        }
        if here == "order" && name == What::Open.step() || here == "order" && name == "bo-open-case" {
            self.order_n = with.n.and_then(|n| usize::try_from(n).ok()).unwrap_or(self.order_n);
            let e = self.entries().into_iter().find(|e| e.n == self.order_n)?;
            let key = place_of(&e);
            self.after.fuel.going = false;
            self.after.flow = Some(Flow { what: What::Open, key: key.clone(), from: ("order", ""), way: None, paid: None, token: None, took: None });
            self.after.over.remove(&(What::Open, key.clone()));
            self.weighs_up(What::Open, &key);
            let args = self.after_args();
            let sub = self.after_sub("fee-gate");
            return Some(Go::Done(self.go("fee-gate", sub, How::Push, args)));
        }
        let what = self.after_what(here).or_else(|| (PROOFS.contains(&here)).then_some(What::Commit))?;
        if !PROOFS.contains(&here) && !PAGES.iter().any(|(s, _)| *s == here) {
            return None;
        }
        let e = if PROOFS.contains(&here) { self.proof_place()? } else { place_of(&self.after_entry(here)?) };
        let stay = |w: &mut Web| {
            let to = PAGES.iter().find(|(s, _)| *s == here).map(|(s, _)| *s)?;
            let sub = w.after_sub(to);
            let args = w.after_args();
            Some(Go::Done(w.go(to, sub, How::Replace, args)))
        };
        if name == what.step() && !name.is_empty() {
            if PROOFS.contains(&here) {
                return None;
            }
            if what == What::Sweep {
                let token = str_of(args, "token");
                let own = self.entry_by(&e).map(|e| (e.token(), e.chain()));
                let of = token.and_then(|t| own.as_ref().and_then(|(mine, chain)| sweep_token(&t, mine, *chain)));
                let of_what = of.clone().or_else(|| own.as_ref().map(|o| o.0.clone())).unwrap_or_default();
                let took = match self.look_at(what, &e).map(|k| &k.card) {
                    Some(Ok(Card::Sweep(all, _))) => all.iter().filter(|o| o.token.eq_ignore_ascii_case(&of_what)).find_map(|o| o.got.as_ref().ok()).map(|o| Coin { chain: own.as_ref().map_or(0, |x| x.1), token: &o.token, decimals: None, lang: self.lang }.shown(&o.amount)),
                    _ => None,
                };
                if let Some(f) = self.after.flow.as_mut() {
                    (f.token, f.took) = (of, took);
                }
            }
            let paid = if here == "fee-gate" { self.after.flow.as_ref().and_then(|f| f.way) } else { None };
            return self.presses(what, paid);
        }
        match (here, name) {
            (_, "tg-gas") if here != "fee-gate" || str_of(args, "way").is_some() => {
                let way = if str_of(args, "way").as_deref() == Some("usdc") { Way::Usdc } else { Way::Ext };
                let from = if here == "fee-gate" { self.after.flow.as_ref().map(|f| f.from)? } else { (PAGES.iter().find(|(s, _)| *s == here).map(|(s, _)| *s).unwrap_or("evidence"), "") };
                let f = self.after.flow.as_mut()?;
                (f.way, f.from) = (Some(way), from);
                match way {
                    Way::Ext => self.looks_out(true),
                    Way::Usdc => self.fuels_up(&e, None),
                }
                let args = self.after_args();
                let sub = self.after_sub("fee-gate");
                Some(Go::Done(self.go("fee-gate", sub, How::Replace, args)))
            }
            ("fee-gate", "tg-close") => {
                let f = self.after.flow.as_mut()?;
                let (screen, _) = f.from;
                let left = f.way == Some(Way::Ext) && matches!(self.after.ext.state, Ext::Asking | Ext::Waiting);
                f.way = None;
                (self.after.ext, self.after.fuel.going) = (Outside::default(), false);
                let args = self.after_args();
                if screen == "order" {
                    return Some(Go::Done(Reply::back()));
                }
                let sub = match screen {
                    "evidence" => "review",
                    "chat-evidence" => self.chat_evidence_sub(),
                    s => self.after_sub(s),
                };
                let _ = left;
                Some(Go::Done(self.go(screen, sub, How::Replace, args)))
            }
            ("fee-gate", "fee-read") if self.after.flow.as_ref().is_some_and(|f| f.way == Some(Way::Ext)) => {
                if matches!(self.after.ext.state, Ext::Idle | Ext::Refused | Ext::Account) {
                    self.after.ext.state = Ext::Waiting;
                }
                self.looks_out(false);
                stay(self)
            }
            ("fee-gate", "fee-ext-ask") => self.asks_wallet(),
            ("fee-gate" | "fee-usdc", "fee-usdc-quote" | "tg-gas" | "tg-go") => self.fuelling(name, args, &e),
            ("settle", "fee-read") if self.settle_sub(&e, false, false).starts_with("review") => {
                if let Some(o) = self.after.offers.get_mut(&e) {
                    o.call = true;
                }
                self.weighs_up(What::Settle, &e);
                stay(self)
            }
            ("settle", "bo-offers-scan") => {
                self.scans_offers(&e);
                stay(self)
            }
            ("settle", "bo-offer") => {
                self.reads_offer(&e, str_of(args, "link").unwrap_or_default().trim().to_string());
                stay(self)
            }
            ("settle", "bo-settle-hand") => self.signs_offer(&e),
            ("confirm-hand", "bo-confirm-hand") => self.hands_out(&e),
            ("confirm-hand", "bo-confirm-open") => {
                self.after.over.remove(&(What::Confirm, e.clone()));
                self.weighs_up(What::Confirm, &e);
                let args = self.after_args();
                let sub = self.after_sub("confirm-send");
                Some(Go::Done(self.go("confirm-send", sub, How::Replace, args)))
            }
            ("confirm-hand" | "settle", "msg-send") => self.sends_signature(here, &e),
            ("refund", "lf-read") => {
                self.after.lf_open = true;
                self.weighs_up(What::Dispute, &e);
                stay(self)
            }
            ("tx-run", "refresh") => {
                if self.after.runs.contains_key(&e) {
                    return stay(self);
                }
                let job = self.job_of(what, &e)?;
                self.begins(&e, job);
                stay(self)
            }
            (_, "fee-read" | "bo-confirm-open" | "bo-refund-open" | "bo-owed" | "refresh") => {
                self.sync(true);
                if here == "confirm-hand" {
                    self.hands_again(&e);
                } else {
                    self.weighs_up(what, &e);
                }
                stay(self)
            }
            _ => None,
        }
    }

    pub(crate) fn after_next(&self) -> Option<u64> {
        let every = if self.now_ms.saturating_sub(self.here_ms) < LIVELY_MS { OFTEN_MS } else { SELDOM_MS };
        let ext = (self.is_here("fee-gate") && self.after.flow.as_ref().is_some_and(|f| f.way == Some(Way::Ext)) && self.after.ext.job.is_none()).then(|| self.after.ext.at_ms + every);
        let lf = (self.is_here("refund") && self.after.lf_open).then(|| self.after.flow.as_ref()).flatten().and_then(|f| self.after.looks.get(&(f.what, f.key.clone()))).filter(|s| s.job.is_none() && self.lf_owed(s.look.as_ref())).map(|s| s.at_ms + every);
        ext.into_iter().chain(lf).chain(self.fuel_next()).min()
    }

    pub(crate) fn after_looks(&mut self) {
        if !self.after_next().is_some_and(|t| t <= self.now_ms) {
            return;
        }
        if self.is_here("fee-gate") && self.after.flow.as_ref().is_some_and(|f| f.way == Some(Way::Ext)) && self.after.ext.job.is_none() {
            self.looks_out(false);
        }
        if self.is_here("refund") && self.after.lf_open
            && let Some(key) = self.after.flow.as_ref().map(|f| f.key.clone())
        {
            self.weighs_up(What::Dispute, &key);
        }
        self.fuel_looks();
    }

    fn looks_out(&mut self, first: bool) {
        let Some(me) = self.after_me() else { return };
        let Some((what, key)) = self.after.flow.as_ref().map(|f| (f.what, f.key.clone())) else { return };
        let Some(on) = self.entry_by(&key).and_then(|e| self.on(e.chain())) else { return };
        if first {
            self.after.ext = Outside::default();
            if let Some(Ok(f)) = self.look_at(what, &key).and_then(|l| l.fees.as_ref()) {
                (self.after.ext.base, self.after.ext.asked) = (Some(f.have), f.wanted);
            }
        }
        if self.runs(self.after.ext.job) {
            return;
        }
        let id = self.read(move || eravon_buyer::page::orders::native(&on, &me), move |w, said| {
            let now_ms = w.now_ms;
            let x = &mut w.after.ext;
            (x.job, x.at_ms) = (None, now_ms);
            let Some(Ok(raw)) = said else { return };
            x.have = U256::from_dec(&raw);
            if x.base.is_none() {
                x.base = x.have;
            }
            w.goes_on_when_filled();
        });
        self.after.ext.job = Some(id);
    }

    fn goes_on_when_filled(&mut self) {
        let Some((what, key, way)) = self.after.flow.as_ref().map(|f| (f.what, f.key.clone(), f.way)) else { return };
        if !self.is_here("fee-gate") || way != Some(Way::Ext) {
            return;
        }
        let Some(Ok(f)) = self.look_at(what, &key).and_then(|l| l.fees.as_ref()) else { return };
        let (x, had) = (&self.after.ext, f.have);
        if !x.have.is_some_and(|h| f.reaches(&h) && h != had) {
            return;
        }
        if let Some(Go::Done(r)) = self.presses(what, Some(Way::Ext)) {
            self.after.ext = Outside::default();
            self.leads(r);
        }
    }

    fn asks_wallet(&mut self) -> Option<Go> {
        let (what, key) = self.after.flow.as_ref().map(|f| (f.what, f.key.clone()))?;
        let chain = self.entry_by(&key)?.chain();
        let fees = self.look_at(what, &key)?.fees.as_ref()?.as_ref().ok()?;
        let (to, wei) = (self.after_me()?, fees.wanted.to_dec());
        if !matches!(self.after.ext.state, Ext::Idle | Ext::Refused | Ext::WrongChain | Ext::Account) {
            return Some(Go::Done(Reply::stay().failed()));
        }
        self.after.ext.state = Ext::Asking;
        self.asks_purse(chain, vec![crate::purse::Move { to, value: wei, data: String::new() }], move |w, said| {
            use crate::purse::Said as P;
            w.after.ext.state = match said {
                P::Sent(_) | P::Silent => Ext::Waiting,
                P::WrongChain => Ext::WrongChain,
                P::Account => Ext::Account,
                _ => Ext::Refused,
            };
            if w.is_here("fee-gate") {
                let args = w.after_args();
                let sub = w.after_sub("fee-gate");
                let r = w.go("fee-gate", sub, How::Replace, args);
                w.leads(r);
            }
        });
        let args = self.after_args();
        let sub = self.after_sub("fee-gate");
        Some(Go::Done(self.go("fee-gate", sub, How::Replace, args)))
    }

    fn scans_offers(&mut self, key: &str) {
        let Some(at) = self.entry_by(key).and_then(|e| self.at_of(&e)) else { return };
        let slot = key.to_string();
        let id = self.read(move || holding(&at.orders, || {
            let (w, c) = (at.wire(), &at.case);
            let now = eravon_standard::precheck::chain_now(&w.t, &w.table)?;
            let mut last: Option<Fault> = None;
            for (_, st, _) in act::offers(&w, c)?.into_iter().rev() {
                match act::offer_of(&w, c, st) {
                    Ok(o) => return Ok((Some(o), now)),
                    Err(f) => last = last.or(Some(f)),
                }
            }
            last.map_or(Ok((None, now)), Err)
        }), move |w, said: Option<Result<(Option<Offer>, u64), Fault>>| {
            let o = w.after.offers.entry(slot).or_insert_with(Offered::none);
            o.job = None;
            match said.unwrap_or_else(|| Err(Fault::new("E_CHAIN_UNREAD", ""))) {
                Ok((Some(x), now)) => (o.got, o.now, o.none) = (Some(Ok(x)), now, false),
                Ok((None, _)) => (o.got, o.none) = (None, true),
                Err(f) => (o.got, o.none) = (Some(Err(f)), false),
            }
        });
        self.after.offers.insert(key.to_string(), Offered { job: Some(id), ..Offered::none() });
    }

    fn reads_offer(&mut self, key: &str, link: String) {
        let Some(at) = self.entry_by(key).and_then(|e| self.at_of(&e)) else { return };
        let (slot, l) = (key.to_string(), link.clone());
        let id = self.read(move || holding(&at.orders, || {
            let w = at.wire();
            let now = eravon_standard::precheck::chain_now(&w.t, &w.table)?;
            act::offer(&w, &at.case, &l).map(|o| (o, now))
        }), move |w, said: Option<Result<(Offer, u64), Fault>>| {
            let o = w.after.offers.entry(slot).or_insert_with(Offered::none);
            o.job = None;
            match said.unwrap_or_else(|| Err(Fault::new("E_CHAIN_UNREAD", ""))) {
                Ok((x, now)) => (o.got, o.now) = (Some(Ok(x)), now),
                Err(f) => o.got = Some(Err(f)),
            }
        });
        self.after.offers.insert(key.to_string(), Offered { job: Some(id), link, ..Offered::none() });
    }

    fn signs_offer(&mut self, key: &str) -> Option<Go> {
        let o = self.after.offers.get(key)?;
        let x = o.got.as_ref()?.as_ref().ok()?;
        let digest = x.digest;
        let k = self.key_of(&self.after_me()?)?;
        let sig = eravon_buyer::shared::sign(&k.bytes(), &digest);
        let o = self.after.offers.get_mut(key)?;
        match sig {
            Ok(s) => o.sig = Some(s),
            Err(f) => return Some(Go::Done(Reply::default().trouble(Trouble::new(f.name(), f.detail())))),
        }
        let args = self.after_args();
        Some(Go::Done(self.go("settle", "signed", How::Replace, args)))
    }

    pub(crate) fn hands_again(&mut self, key: &str) {
        let Some(e) = self.entry_by(key) else { return };
        let sig = self.hand_marks().into_iter().find(|m| m.case.eq_ignore_ascii_case(&e.row.map(|r| r.row.case_id.clone()).unwrap_or_default()) && m.chain == e.chain()).map(|m| m.sig);
        self.after.handed = sig.filter(|_| e.row.is_some_and(|r| r.row.handed)).map(|s| (key.to_string(), s));
        self.after.stale = false;
    }

    fn hands_out(&mut self, key: &str) -> Option<Go> {
        if self.entry_by(key).is_some_and(|e| self.agent_order(&e)) {
            return Some(Go::Done(Reply::stay().failed()));
        }
        let at = self.entry_by(key).and_then(|e| self.at_of(&e))?;
        let slot = self.read_into(move || holding(&at.orders, || crate::hand::digest(&at)));
        let (key, me) = (key.to_string(), self.entry_by(key).and_then(|e| self.acts_for(e.chain(), &e.buyer()))?);
        self.set("confirm-hand", "signing");
        Some(Go::Wait(Box::new(move |w| {
            let got = slot.take()?;
            let args = w.after_args();
            let bad = |w: &mut Web, f: Fault| {
                w.after.stale = f.token == "E_P6_STALE";
                let sub = if w.after.stale { "fail-stale" } else { "review" };
                let r = w.go("confirm-hand", sub, How::Replace, w.after_args());
                Go::Done(r.trouble(Trouble::new(f.token, f.detail)))
            };
            let (case, digest) = match got.unwrap_or_else(|| Err(Fault::new("E_CHAIN_UNREAD", ""))) {
                Ok(x) => x,
                Err(f) => return Some(bad(w, f)),
            };
            let Some(k) = w.key_of(&me) else { return Some(bad(w, Fault::new("E_VAULT_LOCKED", ""))) };
            let sig = match eravon_buyer::shared::sign(&k.bytes(), &digest) {
                Ok(s) => s,
                Err(f) => return Some(bad(w, f.into())),
            };
            let chain = key.split(' ').next().and_then(|c| c.parse().ok()).unwrap_or(0);
            let m = crate::hand::Mark { case, chain, instance: key.split(' ').nth(1).unwrap_or_default().to_string(), by: me.to_ascii_lowercase(), at: w.secs(), sig: sig.clone() };
            let change = match w.hand_change(&m) {
                Ok(c) => c,
                Err(l) => return Some(Go::Done(Reply::default().trouble(l.into()))),
            };
            let key = key.clone();
            Some(Go::Save(vec![change], Box::new(move |w, took| {
                if !took {
                    let args = w.after_args();
                    return Go::Done(w.go("confirm-hand", "review", How::Replace, args).trouble(unstored()));
                }
                w.after.handed = Some((key, sig));
                w.sync(true);
                Go::Done(w.go("confirm-hand", "signed", How::Replace, args))
            })))
        })))
    }

    fn sends_signature(&mut self, here: &str, key: &str) -> Option<Go> {
        let sig = match here {
            "settle" => self.after.offers.get(key)?.sig.clone()?,
            _ => self.after.handed.as_ref().filter(|(k, _)| k == key)?.1.clone(),
        };
        let e = self.entry_by(key)?;
        let id = e.order?.id.clone();
        let (key, settle) = (key.to_string(), here == "settle");
        self.says_in_case(&id, sig, move |w, r| {
            let args = w.after_args();
            let (screen, sub) = if settle { ("settle", "signed") } else { ("confirm-hand", "sent-in-chat") };
            if r.is_ok() && !settle {
                w.after.sent_in_chat = Some(key);
            }
            let sub = if r.is_err() && !settle { w.after_sub("confirm-hand") } else { sub };
            let to = w.go(screen, sub, How::Replace, args);
            Go::Done(match r {
                Ok(()) => to,
                Err((n, d)) => to.trouble(Trouble::new(n, d)),
            })
        })
    }

    pub(crate) fn act_out(&self, what: What, e: &Entry<'_>, look: Option<&Look>) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let token = e.token();
        let coin = e.money(&token, l);
        let name = self.title_of(e);
        let over = self.after.over.get(&(what, place_of(e)));
        let have = e.row.and_then(|r| r.budget.as_ref()).and_then(|b| b.as_ref().ok()).map(|b| b.have.clone()).filter(|h| !zero(h)).or_else(|| over.map(|o| o.have.clone()).filter(|h| !zero(h)));
        let payout = e.order.map(|o| o.pack.receipt.buyer_payout.to_ascii_lowercase()).or_else(|| e.row.and_then(|r| r.row.chain.as_ref()).map(|v| v.buyer_payout.to_ascii_lowercase())).unwrap_or_default();
        let back = || copied(s(W::BoRefundTo), &payout);
        let card = look.and_then(|l| l.card.as_ref().ok());
        let (title, send, doing, said, head, rows) = match what {
            What::Confirm => {
                let c = if let Some(Card::Confirm(c)) = card { Some(c) } else { None };
                let to = c.and_then(|c| c.to_seller.clone()).unwrap_or_else(|| e.amount());
                let fee = c.and_then(|c| c.judge_fee.clone()).map(|f| coin.shown(&f)).unwrap_or_default();
                (W::BoActConfirm, W::BoConfirmSend, W::DoingConfirm, vec![own(O::AfterDoneConfirm, l).into(), own(O::AfterDoneConfirmSub, l).into()], Head::of(s(W::BoToSeller), coin.out(&to), vec![name]), vec![row(s(W::IdSeatAuthor), short(&e.seller())), row(s(W::CandsQPremium), fee)])
            }
            What::Cancel => {
                let paid = have.is_some();
                let title = if paid { W::BoActCancelRefund } else { W::BoActCancel };
                let word = s(if paid { W::PlPaidAwaitSeller } else { W::OrdersWordAwaitPay });
                (title, title, W::DoingCancel, vec![own(O::AfterDoneCancel, l).into(), own(O::AfterDoneCancelSub, l).into()], Head::of(if paid { own(O::AfterToYou, l).to_string() } else { s(W::OrdersAmount) }, coin.out(have.as_deref().unwrap_or(&e.amount())), vec![dot(&name, &word)]), if paid { vec![back()] } else { Vec::new() })
            }
            What::Expire => {
                let amount = have.clone().unwrap_or_else(|| e.amount());
                let b = e.row.and_then(|r| r.budget.as_ref()).and_then(|b| b.as_ref().ok());
                let why = if b.is_some_and(|b| b.revoked) { s(W::BoRevokedTake) } else { fill(W::BoNotOpenedBy, l, &[&crate::when::minute(b.map_or(0, |b| b.until))]) };
                (W::BoActExpire, W::BoActExpire, W::DoingRefund, vec![owned(O::AfterReturned, l, &[&coin.shown(&amount)])], Head::of(own(O::AfterToYou, l), coin.out(&amount), vec![name, why]), vec![back()])
            }
            What::Dispute => {
                let at = e.row.map_or(0, |r| r.row.deadline);
                let line = dot(&format!("{} {}", s(W::BoApplyBy), crate::when::minute(at)), &lasts(at.saturating_sub(self.chain_secs(e.chain())), l));
                (W::BoActDispute, W::BoActDispute, W::DoingDispute, vec![own(O::AfterDoneDispute, l).into(), own(O::AfterDoneDisputeSub, l).into()], Head::of(own(O::AfterAskBack, l), coin.out(&e.amount()), vec![name, line]), vec![row(s(W::PlCands), self.judge_said(e))])
            }
            What::Settle => {
                let offer = self.after.offers.get(&place_of(e)).and_then(|o| o.got.as_ref()).and_then(|o| o.as_ref().ok());
                (W::BoActSettle, W::BoSettleCall, W::DoingSettle, vec![s(W::BoSettleSaid)], self.offer_head(offer, e, &coin, l), vec![row(s(W::PlTitle), name)])
            }
            What::Advance => (W::BoActAdvance, W::BoActAdvance, W::DoingAdvance, vec![s(W::BoAdvanceSaid)], self.advance_head(e, card, &coin, l), Vec::new()),
            What::Sweep => {
                let all = if let Some(Card::Sweep(all, _)) = card { all.as_slice() } else { &[] };
                let one = all.iter().filter_map(|o| o.got.as_ref().ok()).next();
                let chosen = self.after.flow.as_ref().filter(|f| f.what == what).and_then(|f| f.took.clone());
                let took = chosen.or_else(|| one.map(|o| Coin { chain: e.chain(), token: &o.token, decimals: None, lang: l }.shown(&o.amount))).unwrap_or_default();
                (W::BoActSweep, W::BoActSweep, W::DoingWithdraw, vec![owned(O::AfterTook, l, &[&took])], Head::of(own(O::AfterMayTake, l), obj(vec![("shown", text(took))]), vec![own(O::AfterLeftOver, l).into()]), vec![back()])
            }
            What::Commit => (W::OrdersEvidenceKey, W::OrdersEvidenceKey, W::DoingSealEvidence, vec![s(W::OrdersSentCommit)], Head::of(s(W::OrdersEvidence), text(fill(W::BoFilesN, l, &[&self.hold.proof.files.len().to_string()])), vec![s(W::MsgEvChainOne), s(W::MsgEvToJudge)]), Vec::new()),
            What::Open | What::Redraw => (W::BoActOpenCase, W::BoActOpenCase, W::OrdersWordOpening, vec![s(W::OrdersSentDeploy)], Head::of(own(O::AfterIntoCase, l), coin.out(&e.amount()), vec![name]), Vec::new()),
        };
        let tx = over.and_then(|o| o.said.as_ref().ok()).cloned().filter(|t| t.len() == 66).unwrap_or_else(|| format!("0x{}", "0".repeat(64)));
        let paid = self.after.flow.as_ref().filter(|f| f.what == what).and_then(|f| f.paid);
        obj(vec![
            ("doing", text(s(doing))),
            ("head", head.out()),
            ("kind", text(what.word())),
            ("paid", maybe(paid, |p| text(p.word()))),
            ("rows", Out::A(rows)),
            ("said", list(said, |x: String| text(x))),
            ("send", text(s(send))),
            ("step", text(what.step())),
            ("title", text(s(title))),
            ("tx", text(tx)),
        ])
    }

    pub(crate) fn chain_secs(&self, chain: u64) -> u64 {
        self.lists.on.get(&chain).map_or(self.secs(), |s| s.read.as_ref().and_then(|r| r.listed.now).map_or(self.secs(), |n| n + self.now_ms.saturating_sub(s.at_ms) / 1_000))
    }

    fn offer_head(&self, o: Option<&Offer>, e: &Entry<'_>, coin: &Coin<'_>, l: Lang) -> Head {
        let Some(o) = o else { return Head::of(say(W::OrdersAmount, l), coin.out(&e.amount()), vec![self.title_of(e)]) };
        let whole = U256::from_dec(&e.amount()).unwrap_or(U256::ZERO);
        let mine = whole.mul_div_small(o.st.buyer_bps, 10_000).unwrap_or(U256::ZERO);
        let theirs = whole.overflowing_sub(&mine).0;
        let bps = o.st.buyer_bps.min(10_000);
        Head {
            label: own(O::AfterYouGet, l).into(),
            amount: coin.out(&mine.to_dec()),
            keeps: Some(owned(O::AfterSellerKeeps, l, &[&coin.shown(&theirs.to_dec())])),
            lines: Vec::new(),
            split: Some((cell(say(W::PlToBuyer, l), share(bps)), cell(say(W::BoToSeller, l), share(10_000 - bps)), bps / 100)),
        }
    }

    fn advance_head(&self, e: &Entry<'_>, card: Option<&Card>, coin: &Coin<'_>, l: Lang) -> Head {
        let name = self.title_of(e);
        let at = crate::when::minute(e.row.map_or(0, |r| r.row.deadline));
        let word = match self.after_sub("advance") {
            "delivery-overdue" => fill(W::BoHeadDeliveryOverdue, l, &[&at]),
            "accept-overdue" => say(W::BoHeadAcceptOverdue, l).into(),
            "confirm-passed" => fill(W::BoHeadConfirmPassed, l, &[&at]),
            "judge-overdue" => say(W::PhoneNoteJudgeOverdue, l).into(),
            _ => String::new(),
        };
        let got = if let Some(Card::Advance(a)) = card { a.received.as_ref() } else { None };
        let (b, s) = got.map_or((U256::ZERO, U256::ZERO), |r| (r.buyer, r.seller));
        let lines = if word.is_empty() { vec![name] } else { vec![name, word] };
        let amount = if got.is_none() { coin.out(&e.amount()) } else { coin.out(&if b.is_zero() { s } else { b }.to_dec()) };
        let label = if got.is_some() && b.is_zero() { say(W::BoToSeller, l).to_string() } else { own(O::AfterToYou, l).to_string() };
        let both = !b.is_zero() && !s.is_zero();
        let pct = || {
            let all = b.overflowing_add(&s).0;
            (0..=100u64).rev().find(|n| all.mul_div_small(*n, 100).is_some_and(|x| x.cmp_u(&b) != std::cmp::Ordering::Greater)).unwrap_or(0)
        };
        Head { label, amount, keeps: None, lines, split: both.then(|| (cell(say(W::OrdersSplitBuyer, l), coin.shown(&b.to_dec())), cell(say(W::OrdersSplitSeller, l), coin.shown(&s.to_dec())), pct())) }
    }

    pub(crate) fn gate_out(&self, e: &Entry<'_>, look: Option<&Look>) -> Out {
        let l = self.lang;
        let chain = e.chain();
        let eth = |x: &U256| obj(vec![("shown", text(native(&x.to_dec(), chain, l)))]);
        let zero = U256::ZERO;
        let blocked = look.is_some_and(|l| l.fees.is_none() && l.gate.as_ref().is_err_and(|f| !unread(f)));
        let fees: Option<&Fees> = look.and_then(|l| l.fees.as_ref()).and_then(|f| f.as_ref().ok());
        let state = match (look, fees) {
            (None, _) => "reading",
            _ if blocked => "enough",
            (_, None) => "unread",
            (_, Some(f)) if f.short() => "short",
            _ => "enough",
        };
        let gap = fees.map(Fees::gap).filter(|g| !g.is_zero());
        let way = self.after.flow.as_ref().and_then(|f| f.way);
        let x = &self.after.ext;
        let me = self.after_me().unwrap_or_default();
        let asked = if x.asked.is_zero() { fees.map_or(zero, |f| f.wanted) } else { x.asked };
        let have = x.have.or(fees.map(|f| f.have)).unwrap_or(zero);
        let base = x.base.or(fees.map(|f| f.have)).unwrap_or(zero);
        let arrived = if have.cmp_u(&base) == std::cmp::Ordering::Greater { have.overflowing_sub(&base).0 } else { zero };
        let left = if asked.cmp_u(&arrived) == std::cmp::Ordering::Greater { asked.overflowing_sub(&arrived).0 } else { zero };
        let uri = format!("ethereum:{me}@{chain}?value={}", if arrived.is_zero() { asked } else { left }.to_dec());
        let ext = match x.state {
            _ if fees.is_some_and(|f| x.have.is_some_and(|h| f.reaches(&h)) && f.short()) => "arrived",
            Ext::Idle => "idle",
            Ext::Asking => "asking",
            Ext::Refused => "refused",
            Ext::WrongChain => "wrong-chain",
            Ext::Account => "account",
            Ext::Waiting => "waiting",
        };
        let usdc = eravon_wallet::gasless::usdc_on(chain).is_some();
        obj(vec![
            ("chain", obj(vec![("name", text(self.name_on(chain)))])),
            ("coin", text(native_name(chain))),
            ("ext", obj(vec![("address", text(me)), ("amount", eth(&asked)), ("arrived", eth(&arrived)), ("code", code(&uri)), ("have", eth(&have)), ("injected", Out::B(self.purse_here())), ("left", eth(&left)), ("state", text(ext)), ("uri", text(uri))])),
            ("gap", maybe(gap, |g| eth(&g))),
            ("have", eth(&fees.map_or(zero, |f| f.have))),
            ("need", maybe(fees, |f| eth(&f.need)).or_blank()),
            ("state", text(state)),
            ("txs", Out::N(fees.map_or(1, |f| f.txs))),
            ("usdc", self.usdc_out(e, fees)),
            ("way", maybe(way, |w| text(w.word()))),
            ("ways", list(if usdc { vec!["ext", "usdc"] } else { vec!["ext"] }, text)),
        ])
    }

    fn said_out(&self, f: &Fault) -> Out {
        let (n, d) = acting::named(f);
        let (head, next) = if unread(f) { (say(W::SyncReadFail, self.lang).to_string(), say(W::SyncTryLater, self.lang).to_string()) } else { fault::words(&n, acting::gate_of(f).unwrap_or(""), self.lang) };
        obj(vec![("detail", text(raw(&n, &d))), ("head", text(head)), ("next", text(next))])
    }

    pub(crate) fn after_fields(&self, screen: &str) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let Some(e) = self.after_entry(screen) else { return Vec::new() };
        let key = place_of(&e);
        let what = self.after_what(screen).unwrap_or(What::Open);
        let look = self.look_at(what, &key);
        let token = e.token();
        let coin = e.money(&token, l);
        let name = self.title_of(&e);
        let act = || self.act_out(what, &e, look);
        let order = || obj(vec![("amount", coin.out(&e.amount())), ("name", text(name.clone()))]);
        let gate = || self.gate_out(&e, look);
        let now = self.chain_secs(e.chain());
        let deadline = || due(e.row.map_or(0, |r| r.row.deadline), now);
        let bad = self.over_here(screen).and_then(|o| o.said.as_ref().err()).or_else(|| look.and_then(|l| l.gate.as_ref().err()));
        let raw_said = || text(bad.map(|f| { let (n, d) = acting::named(f); raw(&n, &d) }).unwrap_or_default());
        let word = crate::orders::face_of(&e, self.trading()).word;
        let budget = e.row.and_then(|r| r.budget.as_ref()).and_then(|b| b.as_ref().ok());
        let rows4 = || {
            let have = budget.map(|b| b.have.clone()).unwrap_or_else(|| "0".into());
            let payout = e.order.map(|o| o.pack.receipt.buyer_payout.to_ascii_lowercase()).unwrap_or_default();
            vec![row(s(W::PlTitle), name.clone()), row(s(W::SetZkState), s(word)), row(s(W::BoArrived), coin.shown(&have)), whole(s(W::BoRefundTo), &payout)]
        };
        let timeout = |rows: Vec<Out>, send: String| obj(vec![("rows", Out::A(rows)), ("send", text(send))]);
        match screen {
            "fee-gate" => vec![("act", act()), ("feeGate", gate()), ("order", obj(vec![("name", text(name.clone()))]))],
            "tx-run" => vec![("act", act()), ("raw", raw_said())],
            "confirm-hand" => vec![
                ("act", act()),
                ("deadline", deadline()),
                ("handed", maybe(self.after.handed.as_ref().filter(|(k, _)| *k == key), |(_, sig)| obj(vec![("how", text(s(W::BoHandedHow))), ("sig", text(sig.clone()))]))),
                ("order", obj(vec![("amount", coin.out(&e.amount())), ("name", text(name.clone())), ("sellerLabel", text(short(&e.seller())))])),
                ("timeout", timeout(vec![row(s(W::PlTitle), name.clone()), row(s(W::SetZkState), s(word))], own(O::AfterSign, l).into())),
            ],
            "confirm-send" => {
                let c = look.map(|l| match &l.card {
                    Ok(Card::Confirm(c)) => {
                        let (to, fee) = (c.to_seller.clone().unwrap_or_default(), c.judge_fee.clone().unwrap_or_default());
                        obj(vec![("raw", Out::A(vec![row(s(W::BoToSeller), dot(&coin.shown(&to), &to)), row(s(W::CandsQPremium), dot(&coin.shown(&fee), &fee))])), ("rows", Out::A(vec![row(s(W::BoToSeller), coin.shown(&to)), row(s(W::CandsQPremium), coin.shown(&fee))])), ("said", Out::Null), ("send", text(s(W::BoConfirmSend)))])
                    }
                    Ok(_) => Out::Null,
                    Err(f) => obj(vec![("raw", Out::A(Vec::new())), ("rows", Out::A(Vec::new())), ("said", self.said_out(f)), ("send", text(s(W::BoConfirmSend)))]),
                });
                vec![("act", act()), ("confirm", c.unwrap_or(Out::Null)), ("feeGate", gate()), ("order", order())]
            }
            "cancel" => {
                let paid = budget.is_some_and(|b| !zero(&b.have));
                vec![("act", act()), ("feeGate", gate()), ("keep", text("")), ("raw", raw_said()), ("timeout", timeout(rows4(), s(if paid { W::BoActCancelRefund } else { W::BoActCancel })))]
            }
            "expire" => {
                let b = look.and_then(|l| l.gate.as_ref().err()).filter(|_| self.after_sub("expire") == "budget-unread").map(|f| {
                    let (n, d) = acting::named(f);
                    obj(vec![("head", text(s(W::SyncReadFail))), ("next", text(s(W::SyncTryLater))), ("raw", text(raw(&n, &d)))])
                });
                vec![("act", act()), ("budget", obj(vec![("box", b.unwrap_or(Out::Null))])), ("feeGate", gate()), ("keep", text("")), ("timeout", timeout(rows4(), s(W::BoActExpire)))]
            }
            "refund" => vec![("act", act()), ("deadline", deadline()), ("feeGate", gate()), ("raw", raw_said()), ("refund", self.refund_out(&e, look, &coin))],
            "settle" => self.settle_out(&e, &key, &coin, act(), gate(), order()),
            "advance" => {
                let got = match look.map(|l| &l.card) {
                    Some(Ok(Card::Advance(a))) => a.received.as_ref(),
                    _ => None,
                };
                let part = |x: Option<&U256>| x.map_or_else(|| s(W::OrdersSplitLater), |v| coin.shown(&v.to_dec()));
                let rows = vec![row(s(W::PlTitle), name.clone()), row(s(W::SetZkState), s(word)), row(s(W::OrdersSplitBuyer), part(got.map(|r| &r.buyer))), row(s(W::OrdersSplitSeller), part(got.map(|r| &r.seller))), row(s(W::OrdersSplitJudge), part(got.map(|r| &r.judge)))];
                vec![("act", act()), ("feeGate", gate()), ("order", obj(vec![("amount", coin.out(&e.amount()))])), ("timeout", timeout(rows, s(W::BoActAdvance)))]
            }
            "sweep" => vec![("act", act()), ("feeGate", gate()), ("order", obj(vec![("payout", text(e.order.map(|o| o.pack.receipt.buyer_payout.to_ascii_lowercase()).or_else(|| e.row.and_then(|r| r.row.chain.as_ref()).map(|v| v.buyer_payout.to_ascii_lowercase())).unwrap_or_default()))])), ("sweep", self.sweep_out(&e, look))],
            _ => self.outcome_out(&e, &coin),
        }
    }

    fn refund_out(&self, e: &Entry<'_>, look: Option<&Look>, coin: &Coin<'_>) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let Some(look) = look else { return Out::Null };
        let (view, token) = match &look.card {
            Ok(Card::Refund { view, token, .. }) => (Some(view), token.clone()),
            _ => (None, e.token()),
        };
        let sub = self.after_sub("refund");
        let said = match (&look.card, &look.gate) {
            (Err(f), _) => Some(self.said_out(f)),
            (_, Err(f)) if sub == "read-fail" => Some(self.said_out(f)),
            _ => None,
        };
        let none = || "0".to_string();
        let (lf, stray, need) = view.map_or((none(), none(), none()), |v| (v.lf.clone(), v.stray.clone(), v.need.clone()));
        let uri = eravon_standard::call::erc20_transfer(&token, &e.instance(), &U256::from_dec(&need).unwrap_or(U256::ZERO).to_be()).map(|c| eravon_buyer::deskops::buyerpage::wallet_uri(e.chain(), &c.to, &c.data, "0")).unwrap_or_default();
        let state = match sub {
            "lf-from-key" | "sending-fee" => "from-key",
            "lf-pay" => "pay",
            "lf-waiting" => "waiting",
            "lf-short" => "short",
            _ => "arrived",
        };
        let rungs = view.map(|v| v.rungs.iter().map(|(b, ..)| share(*b)).collect::<Vec<_>>().join(" \u{b7} ")).unwrap_or_default();
        let lapse = match view.map(|v| &v.lapse) {
            Some(Ok((b, ..))) => fill(W::BoLapseSay, l, &[&format!("{} {}", s(W::PlToBuyer), share(*b))]),
            _ => s(W::OrdersSplitLater),
        };
        let pair = |k: W, v: &str| row(s(k), dot(&coin.shown(v), v));
        obj(vec![
            ("lf", obj(vec![
                ("code", code(&uri)),
                ("contract", text(e.instance())),
                ("lf", coin.out(&lf)),
                ("need", coin.out(&need)),
                ("open", if self.after.lf_open && !zero(&need) { Out::B(true) } else { Out::Null }),
                ("state", text(state)),
                ("stray", coin.out(&stray)),
                ("uri", text(uri)),
            ])),
            ("raw", Out::A(vec![pair(W::BoLf, &lf), pair(W::BoStray, &stray), pair(W::BoNeed, &need)])),
            ("rows", Out::A(vec![row(s(W::PlCands), self.judge_said(e)), row(s(W::BoRulingRange), format!("{} {rungs}", s(W::PlToBuyer))), row(s(W::BoLapse), lapse)])),
            ("said", said.unwrap_or(Out::Null)),
            ("send", text(s(if state == "from-key" { W::BoPrepayApply } else { W::BoActDispute }))),
        ])
    }

    fn settle_out(&self, e: &Entry<'_>, key: &str, coin: &Coin<'_>, act: Out, gate: Out, order: Out) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let o = self.after.offers.get(key);
        let offer = o.and_then(|o| o.got.as_ref()).and_then(|g| g.as_ref().ok());
        let sub = self.after_sub("settle");
        let disputed = e.word() == Some(eravon_orders::status::Word::Disputed);
        let lapsed = sub == "lapsed";
        let settle = offer.map(|x| {
            let mut after = vec![(s(W::BoTakeFinal), "grey")];
            let mut rows = vec![row(s(W::BoBuyerBps), share(x.st.buyer_bps))];
            if disputed {
                after.push((s(W::BoTakeEnds), "warn"));
                let lf = e.row.and_then(|r| r.row.chain.as_ref()).map(|v| v.lf_held.to_dec()).unwrap_or_default();
                rows.push(row(s(W::BoTakeFee), coin.shown(&lf)));
            }
            rows.push(row(s(W::BoExpiry), crate::when::minute(x.st.expiry)));
            rows.push(row(s(W::BoOfferSeller), s(if x.seller_by_call { W::BoOfferSellerByCall } else { W::BoOfferSellerSigned })));
            (if lapsed { Vec::new() } else { after }, rows)
        });
        let words = lapsed.then(|| dot(&s(W::ErrEP6SETTLEEXPIRED), &s(W::ErrEP6SETTLEEXPIREDNext)));
        vec![
            ("act", act),
            ("call", if o.is_some_and(|o| o.call) { Out::B(true) } else { Out::Null }),
            ("feeGate", gate),
            ("hand", maybe(o.and_then(|o| o.sig.clone()), |sig| obj(vec![("how", text(own(O::AfterSettleHandHow, l))), ("sig", text(sig))]))),
            ("order", order),
            ("settle", obj(vec![
                ("after", maybe(settle.as_ref().map(|x| x.0.clone()), |a| list(a, |(w, shade)| obj(vec![("say", text(w)), ("shade", text(shade))])))),
                ("lapsed", maybe(words, text)),
                ("rows", if lapsed && settle.is_none() { Out::A(Vec::new()) } else { maybe(settle.map(|x| x.1), Out::A) }),
            ])),
        ]
    }

    fn sweep_out(&self, e: &Entry<'_>, look: Option<&Look>) -> Out {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let all = match look.map(|l| &l.card) {
            Some(Ok(Card::Sweep(all, _))) => all.as_slice(),
            _ => &[],
        };
        let sub = self.after_sub("sweep");
        let rows: Vec<Out> = all.iter().filter_map(|o| o.got.as_ref().ok()).map(|o| obj(vec![("amount", text(Coin { chain: e.chain(), token: &o.token, decimals: None, lang: l }.shown(&o.amount))), ("token", text(crate::fmt::coin(e.chain(), &o.token, l)))])).collect();
        let bad: Vec<String> = all.iter().filter(|o| o.got.is_err()).map(|o| crate::fmt::coin(e.chain(), &o.token, l)).collect();
        let said = match look.map(|l| &l.card) {
            Some(Err(f)) => Some(self.said_out(f)),
            Some(Ok(_)) if sub == "read-fail" => all.iter().find_map(|o| o.got.as_ref().err()).map(|f| self.said_out(f)),
            _ => None,
        };
        obj(vec![
            ("nothing", if sub == "nothing" { text(dot(&s(W::ErrEP6NOTHING), &s(W::ErrEP6NOTHINGNext))) } else { Out::Null }),
            ("reading", text(if sub == "reading" { s(W::BoSweepReading) } else { String::new() })),
            ("reread", text(s(W::LeftRefresh))),
            ("rereads", Out::B(!bad.is_empty() && sub == "unread-some")),
            ("rows", Out::A(rows)),
            ("said", said.unwrap_or(Out::Null)),
            ("unread", if sub == "unread-some" { text(format!("{} {}", s(W::WlUnread), bad.join(" \u{b7} "))) } else { Out::Null }),
        ])
    }

    fn outcome_out(&self, e: &Entry<'_>, coin: &Coin<'_>) -> Vec<(&'static str, Out)> {
        let l = self.lang;
        let s = |w| say(w, l).to_string();
        let f = crate::orders::face_of(e, self.trading());
        let cost = e.row.map(|r| eravon_orders::detail::fee(&r.row)).unwrap_or_default();
        let sp = cost.split.as_ref();
        let done = e.done() && sp.is_some();
        let part = |x: Option<&String>| x.map_or_else(|| s(W::OrdersSplitLater), |v| coin.shown(v));
        let fee = if cost.judge_fee.is_empty() { String::new() } else { fill(W::FeeBySeller, l, &[&coin.shown(&cost.judge_fee)]) };
        vec![
            ("card", obj(vec![("done", Out::B(done)), ("say", text(s(f.word))), ("shade", text(f.shade)), ("share", text(sp.map(|(b, ..)| crate::order::share(b, &e.amount())).unwrap_or_default()))])),
            ("fee", obj(vec![
                ("rows", Out::A(vec![row(s(W::ExPrice), coin.shown(&e.amount())), row(s(W::CandsQPremium), fee)])),
                ("split", Out::A(vec![row(s(W::OrdersSplitBuyer), part(sp.map(|x| &x.0))), row(s(W::OrdersSplitSeller), part(sp.map(|x| &x.1))), row(s(W::OrdersSplitJudge), part(sp.map(|x| &x.2))), row(s(W::OrdersSplitBond), part(sp.map(|x| &x.3)))])),
            ])),
            ("order", obj(vec![("amount", coin.out(&e.amount())), ("name", text(title_said(&self.title_of(e), l))), ("number", text(e.number()))])),
        ]
    }
}

impl Offered {
    fn none() -> Offered {
        Offered { got: None, now: 0, link: String::new(), call: false, job: None, none: false, sig: None }
    }
}

struct Run {
    key: String,
    at: At,
    job: Job,
    signer: Rc<Key>,
    gone: Vec<Gone>,
    have: String,
}

trait Blank {
    fn or_blank(self) -> Out;
}

impl Blank for Out {
    fn or_blank(self) -> Out {
        if matches!(self, Out::Null) { obj(vec![("shown", text(""))]) } else { self }
    }
}

pub(crate) fn raw(name: &str, detail: &str) -> String {
    if detail.is_empty() { name.to_string() } else { format!("{name}\n{detail}") }
}

fn sweep_token(said: &str, own: &str, chain: u64) -> Option<String> {
    let rows = eravon_standard::tokens::current();
    let hit = eravon_literals::constants::network_of(chain).map_or(&[][..], |n| n.tokens).iter().map(|t| t.address.to_ascii_lowercase()).chain([own.to_ascii_lowercase()]).find(|a| a.eq_ignore_ascii_case(said) || eravon_standard::tokens::find(&rows, chain, a).is_some_and(|t| t.label == said))?;
    (!hit.eq_ignore_ascii_case(own)).then_some(hit)
}

fn run_word(f: &Fault) -> &'static str {
    let (n, _) = acting::named(f);
    match n.as_str() {
        "E_V_UNCONFIRMED" | "E_UNREACHABLE" | "E_TX_NOT_YET" => "unknown",
        "E_SEND_BUSY" => "busy",
        "E_V_REVERTED" => "reverted",
        "E_NONCE_GAP" => "gap",
        "E_V_PRECHECK" | "E_A1_PRECHECK" => "precheck",
        "E_P6_STALE" | "E_V_SENT_VOID" => "stale",
        "E_WEB_NO_NODE" => "no-node",
        n if eravon_watch::act::unread(n) => "unsynced",
        _ => "down",
    }
}
