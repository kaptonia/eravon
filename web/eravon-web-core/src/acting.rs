use eravon_after::act::{self, By};
use eravon_after::fault::{Fault, R};
use eravon_buyer::deskops::buyerpage::Case;
use eravon_buyer::fault as buyer_fault;
use eravon_buyer::page::check::On;
use eravon_buyer::page::out::{self, Gone, Leg};
use eravon_buyer::page::{holding, Orders};
use eravon_buyer::send::{self as cost, Opts};
use eravon_buyer::session::Session;
use eravon_buyer::shared::{self, Wire};
use eravon_buyer::tx::{Kind, Tag};
use eravon_literals::constants as k7;
use eravon_standard as a1;
use eravon_standard::call::Call;
use eravon_terms::u256::U256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    Confirm,
    Cancel,
    Expire,
    Dispute,
    Settle,
    Advance,
    Sweep,
    Commit,
    Open,
    Redraw,
}

impl What {
    pub const PAGES: [What; 8] = [What::Confirm, What::Cancel, What::Expire, What::Dispute, What::Settle, What::Advance, What::Sweep, What::Commit];

    pub fn word(self) -> &'static str {
        match self {
            What::Confirm => "confirm",
            What::Cancel => "cancel",
            What::Expire => "expire",
            What::Dispute => "dispute",
            What::Settle => "settle",
            What::Advance => "advance",
            What::Sweep => "sweep",
            What::Commit => "commit",
            What::Open => "open",
            What::Redraw => "redraw",
        }
    }

    pub fn step(self) -> &'static str {
        match self {
            What::Confirm => "bo-confirm",
            What::Cancel => "bo-cancel",
            What::Expire => "bo-expire",
            What::Dispute => "bo-dispute",
            What::Settle => "bo-settle",
            What::Advance => "bo-advance",
            What::Sweep => "bo-sweep",
            What::Commit => "bo-commit",
            What::Open => "bo-open-case",
            What::Redraw => "",
        }
    }

    fn later_gas(self) -> u64 {
        if self == What::Open { k7::OPEN_GAS } else { k7::CANCEL_GAS }
    }
}

#[derive(Clone)]
pub enum Job {
    Confirm,
    Cancel,
    Expire,
    Dispute,
    Settle(Box<act::Offer>),
    Advance,
    Sweep(Option<String>),
    Open,
    Redraw,
    Commit([u8; 32]),
}

impl Job {
    pub fn what(&self) -> What {
        match self {
            Job::Confirm => What::Confirm,
            Job::Cancel => What::Cancel,
            Job::Expire => What::Expire,
            Job::Dispute => What::Dispute,
            Job::Settle(_) => What::Settle,
            Job::Advance => What::Advance,
            Job::Sweep(_) => What::Sweep,
            Job::Commit(_) => What::Commit,
            Job::Open => What::Open,
            Job::Redraw => What::Redraw,
        }
    }
}

#[derive(Clone)]
pub struct At {
    pub on: On,
    pub me: String,
    pub case: Case,
    pub orders: Orders,
}

impl At {
    pub fn wire(&self) -> Wire {
        self.on.wire()
    }

    pub fn by(&self) -> By<'_> {
        By { s: &Session, me: &self.me, writer: "", still: &|| true }
    }
}

pub const E_DEPOSIT_SHORT: &str = "E_P6_DEPOSIT_SHORT";
pub const E_OPENED: &str = "E_WEB_OPENED";

fn down((n, d): (String, String)) -> Fault {
    Fault::new(n, d)
}

fn posts(w: &Wire, b: &By<'_>, from: &str, call: &Call, tag: &Tag) -> R<String> {
    let k = eravon_buyer::tx::Keep { data: "", writer: "", owner: b.me };
    let key = || b.s.own_key(b.me, from).map_err(|e| buyer_fault::Fault::Arg(e.detail()));
    eravon_buyer::tx::post(&k, w, from, &key, &Opts::default(), call, "0", tag).map_err(|f| Fault::new(f.token, f.detail))
}

fn opens(w: &Wire, b: &By<'_>, c: &Case) -> R<String> {
    use eravon_buyer::seller::{open_calls, OpenIn, E_OPEN_OPENED};
    let pk = eravon_link::pack::pack(c.pack.as_ref().ok_or_else(|| Fault::new("E_P6_NO_PACK", ""))?)?;
    let (p, rc) = (&pk.listing, &pk.receipt);
    eravon_buyer::buyer::order_payable(w, "", b.me, p, &c.instance, &rc.prev)?;
    let o = shared::order_of(p.terms_text.as_bytes(), rc.candidate, &rc.buyer_key, &rc.buyer_payout, rc.open_by, &rc.prev)?;
    let n = usize::try_from(rc.candidate).unwrap_or(usize::MAX);
    let sig_seller = a1::order::bytes_of("sigSeller", p.candidate_sig(n)).unwrap_or_default();
    let sig_buyer = eravon_watch::poll::sig_bytes(&rc.sig).map_err(down)?;
    let guild = n.checked_sub(p.judges.len()).and_then(|g| p.guilds.get(g)).map(|g| (g.address.to_ascii_lowercase(), rc.seq.unwrap_or(0)));
    let now = a1::precheck::chain_now(&w.t, &w.table)?;
    let opened = match open_calls(&OpenIn { w, logic: &p.logic, o: &o, sig_seller: &sig_seller, sig_buyer: &sig_buyer, from: b.me, guild: guild.as_ref().map(|(g, s)| (g.as_str(), *s)), now }) {
        Ok(x) => x,
        Err(buyer_fault::Fault::Down { token, .. }) if token == E_OPEN_OPENED => return Err(Fault::new(E_OPENED, "")),
        Err(e) => return Err(match eravon_buyer::buyer::deposit_short_of(&e) {
            Some(why) => Fault::new(E_DEPOSIT_SHORT, why),
            None => e.into(),
        }),
    };
    let tag = Tag::of(Kind::Open, &opened.instance);
    let mut done: Vec<String> = Vec::new();
    if let Some(dep) = &opened.deploy {
        done.push(posts(w, b, b.me, dep, &tag)?);
    }
    match posts(w, b, b.me, &opened.init, &tag) {
        Ok(tx) => Ok(tx),
        Err(e) if done.is_empty() => Err(e),
        Err(e) => Err(Fault::new(e.token, format!("{} · {}", e.detail, done.join(" · ")))),
    }
}

fn commits(w: &Wire, b: &By<'_>, c: &Case, manifest: &[u8; 32]) -> R<String> {
    act::guard(c)?;
    act::chain(c)?;
    a1::chain::code_matches(&w.t, &w.table, &c.instance, &w.logic, a1::chain::CaseOf::Text(&c.case_id))?;
    let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    if let Some(tx) = eravon_dispute::view::committed_by(&dw, &c.instance, &a1::order::hex_of(manifest), &[b.me.to_ascii_lowercase()])? {
        return Ok(tx);
    }
    let call = a1::call::Action::Commit { case_id: a1::order::b32_of("案号", &c.case_id)?, manifest: *manifest }.call(&c.instance)?;
    posts(w, b, b.me, &call, &Tag::of(Kind::Commit, &c.instance))
}

pub fn perform(at: &At, job: &Job) -> R<Option<String>> {
    let (w, b, c) = (at.wire(), at.by(), &at.case);
    holding(&at.orders, || {
        Ok(Some(match job {
            Job::Confirm => act::confirm(&w, &b, c)?,
            Job::Cancel => act::cancel(&w, &b, c)?.cancel,
            Job::Expire => act::expire(&w, &b, c)?.init,
            Job::Dispute => act::dispute(&w, &b, c)?,
            Job::Settle(o) => act::settle(&w, &b, c, o, true)?,
            Job::Advance => act::advance(&w, &b, c)?,
            Job::Sweep(token) => act::sweep(&w, &b, c, token.as_deref())?.0,
            Job::Open => opens(&w, &b, c)?,
            Job::Commit(m) => commits(&w, &b, c, m)?,
            Job::Redraw => return act::redraw(&w, &b, c),
        }))
    })
}

pub fn goes(at: &At, job: &Job, gone: &[Gone], key: Option<[u8; 32]>) -> (R<Option<String>>, Option<Leg>) {
    out::acting(gone, key, || perform(at, job))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fees {
    pub txs: u64,
    pub first: U256,
    pub need: U256,
    pub have: U256,
    pub wanted: U256,
}

fn over(a: &U256, b: &U256) -> bool {
    a.cmp_u(b) == std::cmp::Ordering::Greater
}

fn less(a: &U256, b: &U256) -> U256 {
    if over(a, b) { a.overflowing_sub(b).0 } else { U256::ZERO }
}

impl Fees {
    pub fn short(&self) -> bool {
        over(&self.first, &self.have)
    }

    pub fn gap(&self) -> U256 {
        less(if self.short() { &self.first } else { &self.need }, &self.have)
    }

    pub fn reaches(&self, have: &U256) -> bool {
        !over(&self.first, have)
    }
}

fn amount(raw: &str) -> U256 {
    U256::from_dec(raw).unwrap_or(U256::MAX)
}

pub fn fees(at: &At, legs: &[Leg], what: What) -> buyer_fault::R<Fees> {
    let w = at.wire();
    let of = |(i, l): (usize, &Leg)| -> (Call, Option<u64>) { (l.call.clone(), (i > 0).then(|| what.later_gas())) };
    let calls: Vec<(Call, Option<u64>)> = legs.iter().enumerate().map(of).collect();
    fees_of(&w, &at.me, &calls)
}

pub fn fees_of(w: &Wire, me: &str, calls: &[(Call, Option<u64>)]) -> buyer_fault::R<Fees> {
    let legs: Vec<cost::Leg<'_>> = calls.iter().map(|(c, later)| later.map_or(cost::Leg::Call(c), |g| cost::Leg::Later(c, g))).collect();
    let p = cost::plan(w, me, &legs, &Opts::default())?;
    let o = p.leg(0);
    let first = match (o.gas_limit, &o.fees) {
        (Some(gas), Some((cap, _))) if legs.len() > 1 => cost::most_spent(&cost::word(cap)?, gas, &[0u8; 32], &cost::word(o.l1_fee.as_deref().unwrap_or("0"))?),
        _ => p.cost.need.clone(),
    };
    let (need, have) = (amount(&p.cost.need), U256::from_dec(&p.cost.balance).unwrap_or(U256::ZERO));
    let price = eravon_wallet::ahead::price_on(w)?;
    let wanted = eravon_wallet::ahead::wanted(&price, p.cost.gas_limit, &U256::from_be(&p.cost.l1_fee), &less(&need, &have));
    Ok(Fees { txs: legs.len() as u64, first: amount(&first), need, have, wanted: eravon_wallet::fuel::rounded(&wanted) })
}

#[derive(Clone)]
pub struct Owing {
    pub token: String,
    pub got: R<act::Owed>,
}

#[derive(Clone)]
pub enum Card {
    None,
    Confirm(act::ConfirmCard),
    Refund { view: act::Refund, mine: U256, token: String },
    Advance(act::AdvanceCard),
    Sweep(Vec<Owing>, bool),
}

pub struct Look {
    pub card: R<Card>,
    pub gate: R<()>,
    pub fees: Option<buyer_fault::R<Fees>>,
    pub now: Option<u64>,
}

fn tokens_on(chain: u64, own: &str) -> Vec<String> {
    let mut out = vec![own.to_ascii_lowercase()];
    for t in k7::network_of(chain).map_or(&[][..], |n| n.tokens) {
        let t = t.address.to_ascii_lowercase();
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

fn owings(at: &At) -> (Vec<Owing>, bool) {
    let w = at.wire();
    let all = tokens_on(at.on.table.on, &at.case.token);
    a1::chain::ahead_erc20_balances(&w.t, &w.table, &all.iter().map(|t| (t.clone(), at.case.instance.clone())).collect::<Vec<_>>());
    let all: Vec<Owing> = all
        .into_iter()
        .map(|token| {
            let own = token.eq_ignore_ascii_case(&at.case.token);
            Owing { got: act::owed(&w, &at.case, (!own).then_some(token.as_str())), token }
        })
        .collect();
    let read = all.iter().any(|o| o.got.is_ok());
    (all.into_iter().filter(|o| !matches!(&o.got, Ok(x) if x.amount.trim_start_matches('0').is_empty())).collect(), read)
}

fn card(at: &At, what: What) -> R<Card> {
    let (w, c) = (at.wire(), &at.case);
    Ok(match what {
        What::Confirm => Card::Confirm(act::confirm_card(&w, c)?),
        What::Dispute => {
            let view = act::refund_view(&w, c)?;
            let mine = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, &c.token, &at.me)?.value);
            Card::Refund { view, mine, token: c.token.clone() }
        }
        What::Advance => Card::Advance(act::advance_card(&w, c)?),
        What::Sweep => {
            let (all, read) = owings(at);
            Card::Sweep(all, read)
        },
        _ => Card::None,
    })
}

fn cancel_fees(at: &At) -> buyer_fault::R<Fees> {
    let w = at.wire();
    let c = act::cancel_cost(&w, &at.me, &at.case).map_err(|f| buyer_fault::Fault::Named { name: "E_V_DOWN", why: f.detail })?;
    let (code, _) = eravon_chain_page::read::code(&w.t, &w.table, &at.case.instance, eravon_chain_page::seam::TAG_LATEST).map_err(|f| buyer_fault::Fault::Named { name: "E_CHAIN_UNREAD", why: f.detail() })?;
    let (need, have) = (amount(&c.need), U256::from_dec(&c.balance).unwrap_or(U256::ZERO));
    let wanted = eravon_wallet::ahead::wanted(&eravon_wallet::ahead::price_on(&w)?, c.gas_limit, &U256::from_be(&c.l1_fee), &less(&need, &have));
    Ok(Fees { txs: if code.is_empty() { 2 } else { 1 }, first: need, need, have, wanted: eravon_wallet::fuel::rounded(&wanted) })
}

pub const LF_SHORT: &str = "E_P6_SHORT";

pub fn look(at: &At, job: Option<&Job>, what: What) -> Look {
    holding(&at.orders, || {
        let w = at.wire();
        let now = a1::precheck::chain_now(&w.t, &w.table).ok();
        let card = card(at, what);
        let job = match (job, &card) {
            (None, Ok(Card::Sweep(all, _))) => all.iter().find(|o| o.got.is_ok()).map(|o| Job::Sweep((!o.token.eq_ignore_ascii_case(&at.case.token)).then(|| o.token.clone()))),
            (j, _) => j.cloned(),
        };
        let Some(job) = job else { return Look { card, gate: Ok(()), fees: None, now } };
        let (said, legs) = out::counting(None, || perform(at, &job));
        let (gate, legs) = match said {
            Ok(_) => (Ok(()), legs),
            Err(f) if f.token == LF_SHORT => {
                let ask = a1::call::Action::Dispute.call(&at.case.instance);
                (Err(f), ask.ok().map(|call| Leg { from: at.me.clone(), call, value: "0".into(), opts: Opts::default(), tag: None }).into_iter().collect())
            }
            Err(f) if what == What::Cancel && gate_of(&f) == Some("fee") => return Look { card, gate: Ok(()), fees: Some(cancel_fees(at)), now },
            Err(f) => return Look { card, gate: Err(f), fees: None, now },
        };
        let fees = if gate.is_err() {
            let calls: Vec<(Call, Option<u64>)> = legs.iter().map(|l| (l.call.clone(), Some(what.later_gas()))).collect();
            fees_of(&w, &at.me, &calls)
        } else {
            fees(at, &legs, what)
        };
        Look { card, gate, fees: (!legs.is_empty()).then_some(fees), now }
    })
}

pub fn named(f: &Fault) -> (String, String) {
    if let Some((_, token, why)) = buyer_fault::down_of(&f.detail).filter(|_| f.token == "E_V_DOWN") {
        return (token.to_string(), why.to_string());
    }
    (f.token.clone(), f.detail.clone())
}

pub fn gate_of(f: &Fault) -> Option<&str> {
    buyer_fault::precheck_of(&f.detail).map(|(g, _)| g)
}
