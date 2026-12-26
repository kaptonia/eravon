use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::flow::Ask;
use crate::house::i18n::{filln, t, Key as W};
use crate::house::landed::Landed;
use crate::house::orders::{self, Key};
use crate::house::seller::{Said, Tone};
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;
use crate::task::Kind;
use eravon_cli::deskops::web as w;
use eravon_literals::json::Out;
use eravon_terms::u256::U256;
use eravon_watch::look::Look;
use eravon_watch::order::State;
use eravon_watch::paste::{self, Weighed};

pub const SHEET: &str = "receipt-open";

const HELD_BACK: &str = "E_APP_WRITE";
const E_SELLER: &str = "E_WATCH_SELLER";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fee {
    pub need: String,
    pub short: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub look: Look,
    pub fee: Option<Result<Fee, Said>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Opened,
    Sent(String),
    Not(Said),
}

#[derive(Clone)]
pub struct Row {
    pub receipt: Vec<u8>,
    pub title: String,
    pub x: Result<Box<Weighed>, Said>,
    pub seen: Option<Result<Seen, Said>>,
    pub end: Option<End>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Other {
    pub id: String,
    pub name: String,
    pub count: usize,
}

#[derive(Clone)]
pub struct Card {
    pub link: String,
    pub me: String,
    pub receipts: Vec<Vec<u8>>,
    pub rows: Option<Vec<Row>>,
    pub others: Vec<Other>,
    pub read_at: Option<u64>,
    pub sending: bool,
    pub done: bool,
    pub said: Option<Said>,
    pub pressed: Option<Vec<Vec<u8>>>,
    pub(crate) turn: u64,
}

#[derive(Clone)]
struct Seller {
    id: String,
    name: String,
    address: String,
}

#[derive(Clone)]
pub enum Sorted {
    Card(Vec<Row>, Vec<Other>),
    NoKey(String),
    Refused(Said),
}

#[derive(Clone)]
pub enum Got {
    Sorted(u64, Sorted),
    Seen(u64, Vec<Row>),
    Ended(u64, usize, End),
    Done(u64, Vec<End>),
}

static TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn said((n, d): eravon_watch::Why) -> Said {
    Said::bad(&n, d)
}

fn seller_now(sh: &Shell) -> String {
    crate::house::shell::current_key(&sh.desk.data, Seat::Seller).unwrap_or_default().to_ascii_lowercase()
}

fn sellers(sh: &Shell, me: &str) -> Vec<Seller> {
    let rows = sh.identities.as_ref().map(|r| r.rows.clone()).unwrap_or_default();
    rows.iter()
        .filter_map(|r| {
            let address = r.address(crate::roles::Role::Author)?.hex().to_ascii_lowercase();
            (address != me).then(|| Seller { id: r.id.clone(), name: crate::house::notice::applied::id_name(r), address })
        })
        .collect()
}

pub fn stands(sh: &Shell) -> bool {
    sh.desk.receipt.as_ref().is_some_and(|c| !c.done || c.rows.iter().flatten().any(|r| matches!(r.end, Some(End::Not(_)))))
}

pub fn take(sh: &mut Shell, u: &str) {
    let bad = |sh: &mut Shell, head: W, next: String, detail: String| sh.desk.sh.toast(Toast { tone: Tone::Bad, head: t(head), next, detail: Some(detail) });
    if crate::house::i18n::is_phone() {
        return bad(sh, W::RlPhone, String::new(), w::E_LINK_IS_RECEIPT.to_string());
    }
    let link = match w::receipt_of(u) {
        Some(Ok(l)) => l,
        Some(Err(why)) => return bad(sh, W::RlBad, t(W::PvAgain), format!("{} · {why}", w::E_RECEIPT_LINK_FORM)),
        None => return,
    };
    let me = seller_now(sh);
    let turn = TURN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let (data, receipts, others) = (sh.desk.data.clone(), link.receipts.clone(), sellers(sh, &me));
    sh.desk.receipt = Some(Card { link: u.to_string(), me: me.clone(), receipts: link.receipts, rows: None, others: Vec::new(), read_at: None, sending: false, done: false, said: None, pressed: None, turn });
    if !spawn(sh, Site::Page, Ask::Asked, move |_| Got::Sorted(turn, sort(&data, &me, &others, &receipts))) {
        sh.desk.receipt = None;
        sh.desk.pending_url.push_front(u.to_string());
    }
}

fn spawn(sh: &mut Shell, site: Site, ask: Ask, f: impl FnOnce(&crate::house::Ticket) -> Got + Send + 'static) -> bool {
    let (was, quiet) = (sh.desk.acting.replace(Step::OpenAsk), std::mem::replace(&mut sh.desk.quiet, site == Site::Page));
    let go = sh.house_spawn(Kind::Orders, site, ask, move |t| Landed::Receipt(Box::new(f(t))));
    (sh.desk.acting, sh.desk.quiet) = (was, quiet);
    go
}

fn weighed(data: &str, me: &str, receipt: &[u8]) -> Result<Box<Weighed>, Said> {
    let wire_of = |c: u64| orders::wire_on(data, me, c).ok().map(|w| orders::sw(&w).held());
    paste::weigh_receipt(data, me, receipt, &wire_of).map(Box::new).map_err(said)
}

enum Whose {
    Other(usize),
    Nobody(String),
    Unknown,
}

fn whose(data: &str, me: &str, others: &[Seller], receipt: &[u8]) -> Whose {
    let Ok(hash) = paste::terms_hash_of(receipt) else { return Whose::Unknown };
    let listed = std::iter::once(me).chain(others.iter().map(|o| o.address.as_str())).find_map(|a| paste::archived(data, a, &hash).ok().flatten());
    let Some((listing, _, _)) = listed else { return Whose::Unknown };
    let seller = listing.order.seller_key.to_ascii_lowercase();
    match others.iter().position(|o| eravon_watch::scan::party_keys(data, &o.address).is_ok_and(|k| k.iter().any(|k| k.eq_ignore_ascii_case(&seller)))) {
        Some(i) => Whose::Other(i),
        None => Whose::Nobody(seller),
    }
}

fn sort(data: &str, me: &str, others: &[Seller], receipts: &[Vec<u8>]) -> Sorted {
    let mut rows = Vec::new();
    let mut elsewhere: Vec<Other> = Vec::new();
    let mut nobody = None;
    for r in receipts {
        let x = weighed(data, me, r);
        if let Err(s) = &x
            && (s.name == paste::E_ARCHIVE || s.name == E_SELLER)
        {
            match whose(data, me, others, r) {
                Whose::Other(i) => {
                    let o = &others[i];
                    match elsewhere.iter_mut().find(|e| e.id == o.id) {
                        Some(e) => e.count += 1,
                        None => elsewhere.push(Other { id: o.id.clone(), name: o.name.clone(), count: 1 }),
                    }
                    continue;
                }
                Whose::Nobody(a) => nobody = nobody.or(Some(a)),
                Whose::Unknown => {}
            }
        }
        rows.push(Row { receipt: r.clone(), title: x.as_ref().map(|x| product(data, me, x)).unwrap_or_default(), x, seen: None, end: None });
    }
    let first = rows.iter().find_map(|r| r.x.as_ref().err().cloned());
    match (rows.iter().any(|r| r.x.is_ok()) || !elsewhere.is_empty(), nobody, first) {
        (false, Some(a), _) => Sorted::NoKey(a),
        (false, None, Some(s)) => Sorted::Refused(s),
        _ => Sorted::Card(rows, elsewhere),
    }
}

fn fee_of(me: &str, w: &eravon_cli::shared::Wire, o: &eravon_watch::look::Opening) -> Result<Fee, Said> {
    use eravon_cli::send::Leg;
    let bad = |f: eravon_cli::fault::Fault| {
        let (n, d) = crate::house::post::evidence::named(&f);
        Said::bad(&n, d)
    };
    let legs: Vec<Leg<'_>> = match &o.deploy {
        Some(d) => vec![Leg::Call(d), Leg::Later(&o.init, o.work)],
        None => vec![Leg::Later(&o.init, o.work)],
    };
    let cost = eravon_cli::send::plan(w, me, &legs, &eravon_cli::send::Opts::default()).map_err(bad)?.cost;
    let short = (!cost.covered()).then(|| eravon_cli::send::fee_short(w.chain_id, &cost.balance, &cost.need).detail());
    Ok(Fee { need: cost.need, short })
}

#[cfg(not(test))]
use real_looked as looked;
#[cfg(not(test))]
use orders::open_kept as opened;
#[cfg(test)]
use stand::{looked, opened};

fn real_looked(data: &str, me: &str, w: &eravon_cli::shared::Wire, x: &Weighed, now: u64) -> Result<Look, Said> {
    eravon_watch::look::look(data, me, &orders::sw(w), x, now).map_err(said)
}

#[cfg(test)]
pub(crate) mod stand {
    use super::*;
    use eravon_watch::send::Ticked;

    pub(crate) type Looks = Vec<(String, Look)>;
    pub(crate) type Opens = Vec<(String, Result<(), (String, String)>)>;

    #[derive(Default)]
    pub(crate) struct Stand {
        pub looks: Looks,
        pub opens: Opens,
        pub asked: Vec<String>,
    }

    pub(crate) static STAND: std::sync::Mutex<Stand> = std::sync::Mutex::new(Stand { looks: Vec::new(), opens: Vec::new(), asked: Vec::new() });

    pub(super) fn looked(data: &str, me: &str, w: &eravon_cli::shared::Wire, x: &Weighed, now: u64) -> Result<Look, Said> {
        let held = STAND.lock().unwrap_or_else(|e| e.into_inner()).looks.iter().find(|(i, _)| *i == x.order.instance).map(|(_, l)| l.clone());
        held.map_or_else(|| real_looked(data, me, w, x, now), Ok)
    }

    pub(super) fn opened(data: &str, me: &str, now: u64, key: &Key, chain: u64, id: &str) -> Result<Ticked, Said> {
        let mut o = eravon_watch::order::load(data, me, id).map_err(said)?;
        let mut st = STAND.lock().unwrap_or_else(|e| e.into_inner());
        st.asked.push(o.instance.clone());
        let Some(got) = st.opens.iter().find(|(i, _)| *i == o.instance).map(|(_, g)| g.clone()) else {
            drop(st);
            return orders::open_kept(data, me, now, key, chain, id);
        };
        let tx = format!("0x{}", "0e".repeat(32));
        let (sent, refused) = match got {
            Ok(()) => (Some((eravon_watch::send::PENDING_INIT, tx.clone())), None),
            Err(e) => (None, Some(e)),
        };
        if sent.is_some() {
            o.deployed(&tx);
            eravon_watch::order::save(data, "t", now, me, &o, &[]).map_err(said)?;
        }
        Ok(Ticked { order: o, sent, refused, unsure: None, landed: None })
    }
}

fn seen(data: &str, me: &str, x: &Weighed, now: u64) -> Result<Seen, Said> {
    let w = orders::wire_on(data, me, x.listing.chain_id)?;
    let look = looked(data, me, &w, x, now)?;
    let fee = look.opening.as_ref().map(|o| fee_of(me, &w, o));
    Ok(Seen { look, fee })
}

fn read(data: &str, me: &str, row: &Row, now: u64) -> Row {
    let x = weighed(data, me, &row.receipt);
    let seen = x.as_ref().ok().map(|x| seen(data, me, x, now));
    Row { receipt: row.receipt.clone(), title: row.title.clone(), x, seen, end: row.end.clone() }
}

fn settled(r: &Row) -> bool {
    r.x.is_err() || r.seen.as_ref().is_some_and(|s| s.as_ref().is_ok_and(|s| matches!(s.look.state, State::Deployed | State::Cancelled | State::Revoked | State::Expired)))
}

pub(crate) fn turn(sh: &mut Shell) {
    let now = sh.desk.pace_now();
    let due = |c: &Card| !c.sending && !c.done && c.rows.as_ref().is_some_and(|r| r.iter().any(|r| !settled(r))) && c.read_at.is_none_or(|at| now.saturating_sub(at) >= eravon_literals::constants::DETAIL_READ_SECS);
    if !sh.desk.receipt.as_ref().is_some_and(due) || sh.act_in_flight(Kind::Orders, Step::OpenAsk) || moved_away(sh) {
        return;
    }
    let Some(card) = sh.desk.receipt.as_ref() else { return };
    let (data, me, rows, turn, at) = (sh.desk.data.clone(), card.me.clone(), card.rows.clone().unwrap_or_default(), card.turn, sh.desk.now());
    let went = spawn(sh, Site::Page, Ask::Asked, move |_| Got::Seen(turn, rows.iter().map(|r| read(&data, &me, r, at)).collect()));
    if let Some(c) = sh.desk.receipt.as_mut().filter(|_| went) {
        c.read_at = Some(now);
    }
}

fn moved_away(sh: &mut Shell) -> bool {
    let now = seller_now(sh);
    let Some(card) = sh.desk.receipt.take_if(|c| c.me != now) else { return false };
    sh.desk.pending_url.push_front(card.link);
    true
}

pub fn ready(r: &Row) -> bool {
    let Some(Ok(s)) = &r.seen else { return false };
    r.x.is_ok() && r.end.is_none() && s.look.opening.is_some() && !matches!(&s.fee, Some(Ok(Fee { short: Some(_), .. })))
}

pub fn answer(sh: &mut Shell, v: &str, n: Option<usize>) -> Result<String, String> {
    let card = sh.desk.receipt.as_ref().ok_or_else(|| "没有打开的开案卡".to_string())?;
    match v {
        "go" => go(sh)?,
        "cancel" => {
            if card.sending {
                sh.sheet_left(&[SHEET]);
            }
            sh.desk.receipt = None;
        }
        "switch" => switch(sh)?,
        "view" => {
            let x = card.rows.iter().flatten().nth(n.unwrap_or(0)).and_then(|r| r.x.as_ref().ok()).ok_or_else(|| "这一单没有可看的订单".to_string())?;
            let link = format!("{}i={}&c={}&seat=seller", eravon_literals::literals::PREFIX_ORDER, x.order.instance, x.listing.chain_id);
            if !card.sending {
                sh.desk.receipt = None;
                sh.desk.pending_url.push_front(link);
            }
        }
        _ => return Err(format!("这张卡没有这一键:{v}")),
    }
    Ok(v.to_string())
}

fn switch(sh: &mut Shell) -> Result<(), String> {
    let (id, link) = sh.desk.receipt.as_ref().and_then(|c| c.others.first().map(|o| (o.id.clone(), c.link.clone()))).ok_or_else(|| "没有要切换的身份".to_string())?;
    match crate::house::act::family_said_started(sh, crate::action::Action::SwitchIdentity { id }) {
        crate::action::Applied::Trouble(f) => return Err(f.said().to_string()),
        crate::action::Applied::Refused(_) => return Err(t(W::ErrBusy)),
        _ => {}
    }
    sh.desk.receipt = None;
    sh.desk.pending_url.push_front(link);
    Ok(())
}

fn go(sh: &mut Shell) -> Result<(), String> {
    if moved_away(sh) {
        return Err(t(W::ErrBusy));
    }
    let (why, reading) = (sh.write_why(crate::house::shell::Write::Local), sh.act_in_flight(Kind::Orders, Step::OpenAsk));
    let Some(card) = sh.desk.receipt.as_mut().filter(|c| !c.sending && !c.done) else { return Err(t(W::ErrBusy)) };
    if let Some(why) = why {
        card.said = Some(Said::bad(HELD_BACK, why.clone()));
        return Err(why);
    }
    let wanted = card.pressed.take();
    let picked: Vec<(usize, Vec<u8>)> = card.rows.iter().flatten().enumerate().filter(|(_, r)| ready(r) && wanted.as_ref().is_none_or(|w| w.contains(&r.receipt))).map(|(i, r)| (i, r.receipt.clone())).collect();
    if picked.is_empty() {
        return Err("没有开得了的单".to_string());
    }
    if reading {
        card.pressed = Some(picked.into_iter().map(|(_, r)| r).collect());
        return Ok(());
    }
    let (me, turn) = (card.me.clone(), card.turn);
    let (data, now, key) = (sh.desk.data.clone(), sh.desk.now(), Key::of(&sh.desk.session, &me));
    let started = spawn(sh, Site::Sheet(SHEET), Ask::Act, move |t| {
        let key = key.bound(t);
        if eravon_cli::stop::leave().is_err() {
            return Got::Done(turn, Vec::new());
        }
        let ends = picked.iter().map(|(i, r)| {
            let end = open_one(&data, &me, now, &key, r);
            crate::task::land_part(crate::task::Done::House(Box::new(Landed::Receipt(Box::new(Got::Ended(turn, *i, end.clone()))))));
            end
        });
        Got::Done(turn, ends.collect())
    });
    sh.started(started)?;
    if let Some(c) = sh.desk.receipt.as_mut() {
        (c.sending, c.said) = (true, None);
    }
    Ok(())
}

fn open_one(data: &str, me: &str, now: u64, key: &Key, receipt: &[u8]) -> End {
    if !key.is_open() {
        return End::Not(orders::locked_said());
    }
    let x = match weighed(data, me, receipt) {
        Ok(x) => x,
        Err(s) => return End::Not(s),
    };
    if let Err(e) = x.keep(data, crate::house::seam::WRITER, now, me) {
        return End::Not(said(e));
    }
    let got = match opened(data, me, now, key, x.listing.chain_id, &x.order.id) {
        Ok(got) => got,
        Err(s) => return End::Not(s),
    };
    let o = &got.order;
    match (&got.sent, &got.unsure, &got.refused) {
        (Some((eravon_watch::send::PENDING_INIT, _)), ..) => End::Opened,
        (Some((_, tx)), ..) => End::Sent(tx.clone()),
        (None, Some(_), _) => End::Sent(o.pending().map(|(_, tx)| tx).unwrap_or_default()),
        (None, None, Some((n, d))) => End::Not(Said::bad(n, d.clone())),
        (None, None, None) if o.state == State::Deployed => End::Opened,
        (None, None, None) => End::Not(Said::bad(HELD_BACK, state_why(o.state, &o.note, stage(&x)))),
    }
}

fn state_why(state: State, note: &str, stage: Option<u64>) -> String {
    let lang = crate::lang::lang();
    crate::house::shown::order::local_why(state, note, stage, lang).unwrap_or_else(|| crate::house::i18n::library(lang, state.say()))
}

fn refused(sh: &mut Shell, s: &Said) {
    let next = crate::house::refusal::next(crate::lang::lang(), &s.name).unwrap_or_default();
    sh.desk.sh.toast(Toast { tone: Tone::Bad, head: line(s, ""), next, detail: Some(format!("{} · {}", s.name, s.detail)) });
}

pub(crate) fn land(sh: &mut Shell, got: Got) {
    let mine = |sh: &Shell, turn: u64| sh.desk.receipt.as_ref().is_some_and(|c| c.turn == turn);
    match got {
        Got::Sorted(turn, x) if mine(sh, turn) => match x {
            Sorted::Card(rows, others) => {
                if let Some(c) = sh.desk.receipt.as_mut() {
                    (c.rows, c.others) = (Some(rows), others);
                }
            }
            Sorted::NoKey(a) => {
                sh.desk.receipt = None;
                sh.desk.sh.toast(Toast { tone: Tone::Bad, head: t(W::RlNoKey), next: format!("{a}\n{}", t(W::CsNoKeyNext)), detail: Some(format!("{E_SELLER} · {a}")) });
            }
            Sorted::Refused(s) => {
                sh.desk.receipt = None;
                refused(sh, &s);
            }
        },
        Got::Seen(turn, rows) if mine(sh, turn) => {
            if let Some(c) = sh.desk.receipt.as_mut().filter(|c| !c.sending && !c.done) {
                c.rows = Some(rows);
            }
            if sh.desk.receipt.as_ref().is_some_and(|c| c.pressed.is_some()) {
                let _ = go(sh);
            }
        }
        Got::Ended(turn, i, end) if mine(sh, turn) => {
            if let Some(r) = sh.desk.receipt.as_mut().and_then(|c| c.rows.as_mut()).and_then(|r| r.get_mut(i)) {
                r.end = Some(end);
            }
        }
        Got::Done(turn, ends) => {
            let mine = mine(sh, turn);
            if let Some(c) = sh.desk.receipt.as_mut().filter(|_| mine) {
                (c.sending, c.done) = (false, true);
            }
            let bad: Vec<&Said> = ends.iter().filter_map(|e| if let End::Not(s) = e { Some(s) } else { None }).collect();
            sh.desk.tr.push(Step::OpenAsk, crate::house::mark::FEATURE, format!("receipt · {} · {} 单没开 {}", ends.len(), bad.len(), bad.first().map(|s| s.name.clone()).unwrap_or_default()));
            if !mine && !ends.is_empty() {
                match bad.first() {
                    None => sh.desk.sh.toast(Toast { tone: Tone::Ok, head: t(W::OrdersSentDeploy), next: String::new(), detail: None }),
                    Some(s) => refused(sh, s),
                }
            }
            if !ends.is_empty() {
                sh.reenter_read(Kind::Orders);
                sh.refresh_for(crate::house::refresh::Cause::Landed, None);
            }
        }
        Got::Sorted(..) | Got::Seen(..) | Got::Ended(..) => {}
    }
    sh.desk.flush();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Reading,
    Ready,
    Opened,
    Sent,
    Bad,
}

pub struct Shown {
    pub title: String,
    pub amount: String,
    pub paid: Option<bool>,
    pub buyer_name: String,
    pub buyer: String,
    pub payout: Option<String>,
    pub instance: String,
    pub chain: String,
    pub open_by: String,
    pub mark: Mark,
    pub why: Option<String>,
    pub viewable: bool,
}

fn line(s: &Said, me: &str) -> String {
    let lang = crate::lang::lang();
    match s.name.as_str() {
        HELD_BACK => s.detail.clone(),
        _ => crate::house::refusal::fee_line_to(lang, me, &s.detail).unwrap_or_else(|| crate::house::refusal::line(lang, &s.name, &s.detail)),
    }
}

fn product(data: &str, me: &str, x: &Weighed) -> String {
    let shelf = || eravon_goods::goods::relist::Shelf::of(data, me).ok()?.by_terms(data, &[x.terms_hash()]).map(|d| d.name);
    let named = eravon_goods::terms::goods_of(&x.listing.terms.block, None).map(|g| eravon_goods::terms::name_of(&g));
    named.or_else(shelf).filter(|n| !n.is_empty()).unwrap_or_else(|| eravon_literals::constants::order_number(x.listing.chain_id, &x.order.instance))
}

fn stage(x: &Weighed) -> Option<u64> {
    x.listing.terms.series.as_ref().map(|s| s.stage)
}

fn standing(r: &Row, me: &str) -> (Mark, Option<String>) {
    match &r.end {
        Some(End::Opened) => return (Mark::Opened, None),
        Some(End::Sent(tx)) => return (Mark::Sent, Some(filln(W::OrdersSentWaiting, &[&eravon_orders::table::short(tx)]))),
        Some(End::Not(s)) => return (Mark::Bad, Some(line(s, me))),
        None => {}
    }
    let look = match (&r.x, &r.seen) {
        (Err(s), _) | (_, Some(Err(s))) => return (Mark::Bad, Some(line(s, me))),
        (_, None) => return (Mark::Reading, None),
        (_, Some(Ok(s))) => s,
    };
    let l = &look.look;
    if l.flying {
        return (Mark::Sent, Some(filln(W::OrdersSentWaiting, &[&eravon_orders::table::short(&l.note)])));
    }
    if l.state == State::Deployed {
        return (Mark::Opened, None);
    }
    let short = look.fee.as_ref().and_then(|f| f.as_ref().ok()).and_then(|f| f.short.as_ref()).and_then(|d| crate::house::refusal::fee_line_to(crate::lang::lang(), me, d));
    if let Some(s) = short {
        return (Mark::Bad, Some(s));
    }
    if l.opening.is_some() {
        return (Mark::Ready, None);
    }
    let why = match (&r.x, l.state) {
        (_, State::Awaiting) => None,
        (Ok(x), State::Short) => Some(filln(W::OrdersGapLine, &[&orders::money(x.listing.chain_id, crate::house::i18n::current(), Some(&x.order), &l.gap), &crate::house::i18n::library(crate::lang::lang(), eravon_watch::order::GAP_NOTE)])),
        _ => Some(state_why(l.state, &l.note, r.x.as_ref().ok().and_then(|x| stage(x)))),
    };
    (Mark::Bad, why)
}

pub fn shown(sh: &Shell, card: &Card, r: &Row, names: &[eravon_addrbook::Entry]) -> Option<Shown> {
    let x = r.x.as_ref().ok()?;
    let (o, lang) = (&x.order, crate::house::i18n::current());
    let (mark, why) = standing(r, &card.me);
    let until = o.expiry.min(o.open_by);
    let left = until.saturating_sub(crate::house::post::clock(sh.desk.clock));
    let look = r.seen.as_ref().and_then(|s| s.as_ref().ok()).map(|s| &s.look);
    Some(Shown {
        title: r.title.clone(),
        amount: orders::money(x.listing.chain_id, lang, Some(o), &o.need),
        paid: look.filter(|l| !l.flying && !matches!(l.state, State::Deployed | State::Cancelled)).map(|l| l.paid),
        buyer_name: eravon_addrbook::named(names, &o.buyer_key).map(|e| e.label.clone()).unwrap_or_default(),
        buyer: o.buyer_key.clone(),
        payout: (!o.buyer_payout.eq_ignore_ascii_case(&o.buyer_key)).then(|| o.buyer_payout.clone()),
        instance: o.instance.clone(),
        chain: crate::house::consent::chain_name(sh, x.listing.chain_id),
        open_by: if left == 0 { t(W::OrdersStateExpired) } else { filln(W::RlLeft, &[&crate::house::shown::figure::span_text(left)]) },
        mark,
        why,
        viewable: matches!(mark, Mark::Opened | Mark::Sent) || x.kept,
    })
}

pub struct Sums {
    pub deposit: String,
    pub fee: String,
}

pub fn sums(card: &Card) -> Option<Sums> {
    let mut deposits: Vec<(u64, &eravon_watch::order::Order, U256)> = Vec::new();
    let mut fees: Vec<(u64, U256)> = Vec::new();
    let mut unread = false;
    for r in card.rows.iter().flatten().filter(|r| ready(r)) {
        let (Ok(x), Some(Ok(s))) = (&r.x, &r.seen) else { continue };
        let Some(o) = &s.look.opening else { continue };
        let chain = x.listing.chain_id;
        match deposits.iter_mut().find(|(c, k, _)| *c == chain && k.token.eq_ignore_ascii_case(&x.order.token)) {
            Some((_, _, n)) => *n = n.overflowing_add(&o.deposit).0,
            None => deposits.push((chain, &x.order, o.deposit)),
        }
        match s.fee.as_ref().and_then(|f| f.as_ref().ok()).and_then(|f| U256::from_dec(&f.need)) {
            Some(n) => match fees.iter_mut().find(|(c, _)| *c == chain) {
                Some((_, all)) => *all = all.overflowing_add(&n).0,
                None => fees.push((chain, n)),
            },
            None => unread = true,
        }
    }
    let lang = crate::house::i18n::current();
    (!deposits.is_empty()).then(|| Sums {
        deposit: deposits.iter().map(|(c, o, n)| orders::money(*c, lang, Some(o), &n.to_dec())).collect::<Vec<_>>().join(" + "),
        fee: if unread { t(W::SetNotRead) } else { fees.iter().map(|(c, n)| crate::house::gasusd::fee(*c, crate::lang::lang(), &n.to_dec()).shown).collect::<Vec<_>>().join(" + ") },
    })
}

pub fn names(sh: &Shell, card: &Card) -> Vec<eravon_addrbook::Entry> {
    eravon_orders::label::all(&sh.desk.data, &card.me).unwrap_or_default()
}

pub fn trouble(card: &Card) -> Option<String> {
    card.said.as_ref().map(|s| line(s, &card.me))
}

pub fn out(sh: &Shell) -> Out {
    let Some(card) = &sh.desk.receipt else { return Out::Null };
    let book = names(sh, card);
    let word = |m: Mark| match m {
        Mark::Reading => "reading",
        Mark::Ready => "ready",
        Mark::Opened => "opened",
        Mark::Sent => "sent",
        Mark::Bad => "blocked",
    };
    let rows = card.rows.iter().flatten().map(|r| match shown(sh, card, r, &book) {
        Some(s) => Out::O(vec![
            ("amount", Out::S(s.amount)),
            ("buyer", Out::S(s.buyer)),
            ("instance", Out::S(s.instance)),
            ("mark", Out::S(word(s.mark).into())),
            ("paid", s.paid.map_or(Out::Null, Out::B)),
            ("title", Out::S(s.title)),
            ("why", s.why.map_or(Out::Null, Out::S)),
        ]),
        None => Out::O(vec![("mark", Out::S(word(Mark::Bad).into())), ("why", standing(r, &card.me).1.map_or(Out::Null, Out::S))]),
    });
    Out::O(vec![
        ("done", Out::B(card.done)),
        ("others", Out::A(card.others.iter().map(|o| Out::O(vec![("count", Out::N(o.count as u64)), ("name", Out::S(o.name.clone()))])).collect())),
        ("rows", Out::A(rows.collect())),
        ("sending", Out::B(card.sending)),
    ])
}

pub fn refused_row(r: &Row, me: &str) -> String {
    standing(r, me).1.unwrap_or_default()
}
