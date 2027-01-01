use eravon_chain::book::part;
use eravon_chain::endpoints::Table;
use eravon_chain::transport::Auto;
use eravon_link::listing::Listing;
use eravon_terms::quote::Quote;

use super::{holding, Orders};
use crate::buyer::{self, Gate, Money, Standing};
use crate::deskops::paypage::{self as pp, Balance, Each, Fail, Note, Opened, PayChain, PayHooks, PayWords, State};
use crate::fault::{Fault, R};
use crate::home::Source;
use crate::shared::Wire;

#[derive(Clone)]
pub struct On {
    pub table: Table,
    pub registries: Vec<String>,
}

impl On {
    pub fn wire(&self) -> Wire {
        Wire { t: Auto, table: self.table.clone(), source: Source::Inline, chain_id: self.table.on, logic: eravon_literals::constants::STANDARD_TABLE.logic.to_ascii_lowercase(), registries: self.registries.clone() }
    }

    pub fn cands(&self, now: u64) -> eravon_cands::wire::Wire {
        let registries = eravon_cands::wire::registries(&self.registries).unwrap_or_default();
        eravon_cands::wire::Wire { t: Auto, table: self.table.clone(), registries, now }
    }
}

pub fn sw(w: &Wire) -> eravon_watch::Wire<'_> {
    eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries }
}

pub fn now(on: &On) -> Result<u64, Fail> {
    eravon_chain::clock::now(&Auto, &on.table).map(|(n, _)| n.timestamp).map_err(|f| (f.name().to_string(), f.detail()))
}

pub fn posted(on: &On, link: &[u8]) -> R<(Vec<u8>, u64)> {
    buyer::posted_at(&on.wire(), link)
}

pub fn listed(link: &[u8], listing: &[u8]) -> Result<Listing, Fault> {
    match eravon_link::link::resolve(link, listing)? {
        eravon_link::link::Resolved::Listing(s) => Ok(*s),
        eravon_link::link::Resolved::Settle(_) => Err(Fault::Down { layer: "P3", token: pp::NOT_LISTING.into(), why: String::new() }),
    }
}

pub type Named = Vec<(String, Option<Result<String, String>>)>;

pub type Priced = Vec<(usize, Option<Result<(), Fail>>)>;

#[derive(Default)]
pub struct Got {
    pub standing: Option<Standing>,
    pub series: Option<R<String>>,
    pub read: Option<Each>,
    pub priced: Option<Priced>,
    pub standard: Option<Result<(), Fail>>,
    pub consented: Option<Vec<(usize, bool, String)>>,
    pub named: Option<Named>,
    pub balance: Option<Result<Balance, Fail>>,
    pub gated: Option<Vec<(usize, Option<Gate>)>>,
    pub fees: Option<Vec<(usize, Result<(String, String), Fail>)>>,
    pub held: Option<Option<String>>,
    pub waits: Option<bool>,
}

pub struct Asked {
    pub on: On,
    pub link: Vec<u8>,
    pub listing: Vec<u8>,
    pub p: Listing,
    pub buyer: String,
    pub now: u64,
    pub orders: Orders,
}

fn hooks() -> PayHooks<'static> {
    PayHooks::plain(PayWords::default())
}

fn put<T>(at: &mut Option<T>, work: impl FnOnce() -> T) {
    if at.is_none() {
        *at = part(work);
    }
}

impl Asked {
    fn quotes(&self, g: &Got) -> Vec<Option<Quote>> {
        g.read.as_ref().map_or_else(|| vec![None; self.p.candidate_count()], |r| r.iter().map(|(_, r)| r.as_ref().ok().and_then(|b| eravon_terms::quote::decode(b).ok())).collect())
    }

    fn head(&self) -> Vec<(&'static str, State)> {
        vec![(pp::PL_STEP_PAYLOAD, State::Pass), (pp::PL_STEP_TERMS, State::Pass), (pp::PL_STEP_BOUND, State::Pass), (pp::PL_STEP_EXPIRY, pp::expiry_step(self.p.order.expiry, self.p.order.open_window, self.now))]
    }

    fn checked(&self, g: &Got) -> (Vec<(&'static str, State)>, Vec<Note>) {
        pp::checked(&self.p, &self.head(), &hooks(), g.standing.as_ref(), g.series.as_ref(), g.read.as_ref(), g.priced.as_ref(), g.standard.as_ref(), g.consented.as_ref())
    }

    fn all_checked(&self, g: &Got) -> bool {
        g.standing.is_some() && (g.series.is_some() || self.p.terms.series.is_none()) && g.read.is_some() && g.priced.is_some() && g.standard.is_some() && g.consented.is_some()
    }

    pub fn go(&self, g: &mut Got) -> bool {
        holding(&self.orders, || self.goes(g))
    }

    fn goes(&self, g: &mut Got) -> bool {
        let now = self.now;
        let (w, cw, p) = (self.on.wire().listed(&self.p.logic), self.on.cands(now), &self.p);
        let c = &PayChain { w: &w, cw: &cw, registry: Ok(()), buyer: &self.buyer, now, data: "" };
        put(&mut g.standing, || buyer::standing(&sw(&w), &self.listing, p, &self.buyer, &Money::Ask(&|| self.begun(&w, now))));
        if p.terms.series.is_some() {
            put(&mut g.series, || buyer::series_prev("", &self.buyer, &self.buyer, p, &buyer::live_on(&w, now)));
        }
        put(&mut g.read, || pp::candidates(c, p));
        if let Some(read) = &g.read {
            let quotes: Vec<(usize, Option<Quote>)> = read.iter().map(|(n, r)| (*n, r.as_ref().ok().and_then(|b| eravon_terms::quote::decode(b).ok()))).collect();
            put(&mut g.priced, || quotes.iter().map(|(n, q)| (*n, q.as_ref().map(|q| pp::price(c, q)))).collect());
        }
        put(&mut g.standard, || pp::standing_on(c, p, pp::standard(c, p), |_, _| false).or_else(|e| if e.0 == eravon_standard::fault::PAST_LISTING && self.begun(&w, now) { pp::standing_on(c, p, Err(e), |_, _| true) } else { Err(e) }));
        put(&mut g.consented, || pp::consent(c, p));
        put(&mut g.named, || pp::names(c, p));
        put(&mut g.balance, || pp::balance(c, &p.token));
        if !self.all_checked(g) {
            return false;
        }
        let (_, notes) = self.checked(g);
        let open: Vec<usize> = (0..p.candidate_count()).filter(|n| !notes.iter().any(|(m, ..)| m == n)).collect();
        put(&mut g.gated, || {
            let gate = |n: usize| crate::shared::order_of(p.terms_text.as_bytes(), n as u64, &self.buyer, &self.buyer, 0, eravon_standard::order::NO_PREV).ok().map(|o| buyer::act_gate(&sw(&w), &o).0);
            open.iter().map(|n| (*n, gate(*n))).collect()
        });
        if g.gated.is_none() {
            return false;
        }
        let o = self.opened(g);
        if o.steps.iter().any(|(n, s)| *n == pp::PL_STEP_SERIES && matches!(s, State::Fail(..))) {
            put(&mut g.held, || buyer::series_held_order("", &self.buyer, p, &buyer::live_on(&w, now)));
        } else {
            g.held = Some(None);
        }
        let late: Vec<usize> = o.cands.iter().filter(|x| x.priced_at_open && x.choosable).map(|x| x.n).collect();
        put(&mut g.fees, || {
            let spelled = |n: usize| g.read.as_ref().and_then(|r| r.get(n)).and_then(|(_, r)| r.as_ref().ok()).cloned().unwrap_or_default();
            late.iter().map(|n| (*n, pp::fees(c, p, *n, &spelled(*n)).map(|f| (f.lf.to_dec(), f.deposit.to_dec())))).collect()
        });
        if p.terms.series.as_ref().is_some_and(|s| s.stage > 1) {
            let prev = g.series.as_ref().and_then(|r| r.as_ref().ok()).cloned();
            put(&mut g.waits, || {
                prev.zip(o.cands.iter().find(|x| x.choosable)).is_some_and(|(prev, x)| {
                    crate::shared::order_of(p.terms_text.as_bytes(), x.n as u64, &self.buyer, &self.buyer, 0, &prev).ok().and_then(|o| pp::act(c, &o).err()).is_some_and(|r| buyer::stage_gate(&r))
                })
            });
        } else {
            g.waits = Some(false);
        }
        g.held.is_some() && g.fees.is_some() && g.waits.is_some() && g.named.is_some() && g.balance.is_some()
    }

    fn begun(&self, w: &Wire, now: u64) -> bool {
        use eravon_watch::poll::Budget;
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        self.orders.iter().filter_map(|h| eravon_link::pack::pack(&h.pack).ok()).any(|pk| {
            let mine = same(&pk.receipt.terms_hash, &self.p.terms_hash) && pk.listing.chain_id == self.p.chain_id && same(&pk.listing.order.seller_key, &self.p.order.seller_key) && same(&pk.receipt.buyer_key, &self.buyer) && pk.receipt.open_by > now;
            mine && buyer::budget_at(&sw(w), &pk.instance, &pk.listing.token, eravon_standard::chain::CaseOf::Text(&pk.case_id), &self.p.order.amount).is_ok_and(|b| matches!(b, Budget::Holds(_)))
        })
    }

    pub fn opened(&self, g: &Got) -> Opened {
        let h = hooks();
        let (mut steps, mut notes) = self.checked(g);
        let (link, buyer, p) = (&self.link, &self.buyer, &self.p);
        let mut short: Vec<(usize, String, String)> = Vec::new();
        let mut unread: Vec<(usize, Vec<u64>)> = Vec::new();
        if let Some(gated) = &g.gated {
            let open: Vec<usize> = gated.iter().map(|(n, _)| *n).collect();
            let mut acted: Vec<Note> = Vec::new();
            for (n, gate) in gated {
                let Some(gate) = gate else { continue };
                if !gate.unadded().is_empty() {
                    unread.push((*n, gate.unadded().to_vec()));
                }
                match pp::act_note(*n, gate) {
                    Some((note, true)) => {
                        short.push((*n, note.1.clone(), note.2.split_once(':').map_or(String::new(), |(_, w)| w.to_string())));
                        notes.push(note);
                    }
                    Some((note, false)) => acted.push(note),
                    None => {}
                }
            }
            steps.push(pp::deposit_step(&open, &notes, &h));
            let rest: Vec<usize> = open.iter().copied().filter(|n| !short.iter().any(|(m, ..)| m == n)).collect();
            notes.extend(acted);
            steps.push(pp::act_step(&rest, &notes, &h));
        }
        let quotes = self.quotes(g);
        let steps = if g.gated.is_some() { steps } else { pp::ordered(p.terms.series.is_some(), &steps) };
        let mut o = pp::page(p, link, steps, buyer, g.gated.is_some().then_some((notes.as_slice(), quotes.as_slice())), &h);
        o.deposit_short = short;
        for (n, chains) in unread {
            if let Some(x) = o.cands.iter_mut().find(|x| x.n == n) {
                x.unadded = chains;
            }
        }
        o.series_held = g.held.clone().flatten();
        for (n, f) in g.fees.iter().flatten() {
            let Some(x) = o.cands.iter_mut().find(|x| x.n == *n) else { continue };
            match f {
                Ok((lf, deposit)) => (x.lf, x.deposit) = (lf.clone(), deposit.clone()),
                Err(f) => x.priced_why = f.clone(),
            }
        }
        for (x, (name, covenant)) in o.cands.iter_mut().zip(g.named.iter().flatten()) {
            x.name = name.clone();
            x.covenant = covenant.clone();
        }
        o.stage_waits = g.waits.unwrap_or(false);
        match &g.balance {
            Some(Ok(b)) => pp::put_balance(&mut o, Ok(Balance { have: b.have, decimals: b.decimals }), pp::gap, p),
            Some(Err(f)) => pp::balance_unread(&mut o, f.clone()),
            None => {}
        }
        o
    }
}

pub fn quoted(on: &On, p: &Listing, n: usize) -> Result<Quote, Fail> {
    let (w, cw) = (on.wire().listed(&p.logic), on.cands(0));
    let c = &PayChain { w: &w, cw: &cw, registry: Ok(()), buyer: "", now: 0, data: "" };
    let read = pp::candidates(c, p).into_iter().find(|(i, _)| *i == n).map(|(_, r)| r).unwrap_or_else(|| Err(("E_P3_NO_CANDIDATE".into(), n.to_string())))?;
    eravon_terms::quote::decode(&read).map_err(|f| (f.token.name().to_string(), String::new()))
}

#[derive(Clone, Debug)]
pub struct History {
    pub rows: Vec<(String, String)>,
    pub pending: bool,
}

pub fn history(on: &On, who: &str) -> Result<History, Fail> {
    let w = on.wire();
    let rs = eravon_scan::records::for_record(&w.t, &w.table, w.chain_id, &w.logic, who).map_err(|e| (e.name().to_string(), e.detail()))?;
    let x = eravon_link::identity::history(&rs, who);
    let waits = x.keys.last().and_then(|last| rs.book.declarations.iter().rev().find(|d| d.emitter.eq_ignore_ascii_case(last))).map(|d| d.to.to_ascii_lowercase()).filter(|to| !rs.book.accessions.iter().any(|a| a.emitter.eq_ignore_ascii_case(to)));
    let cases = x.cases.len() + x.documents.iter().map(|d| d.opened.len()).sum::<usize>();
    let mut rows = vec![("keys".to_string(), x.keys.join(" \u{2192} "))];
    rows.extend(waits.clone().map(|to| ("pending".to_string(), to)));
    rows.extend([("docs".to_string(), x.documents.len().to_string()), ("attempts".to_string(), x.attempts().count().to_string()), ("cases".to_string(), cases.to_string())]);
    Ok(History { rows, pending: waits.is_some() })
}
