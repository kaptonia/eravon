use super::ops::{self, CaseRef, Sending};
use eravon_casepost::book::{Find, Session as Seen};
use eravon_casepost::post;
use eravon_cli::deskops::autodeliver::{self as ad, Round, Row};
use eravon_deliver::deliver;
use eravon_goods::goods::auto::{self, Message, Plan, Settings, State};
use eravon_store::vault::Seat;
use eravon_watch::order::Order;

pub const NOT_SET_UP: &str = "notSetUp";
pub const LATE: &str = "late";
pub const PENDING: &str = "pending";
pub const EMPTY: &str = "empty";

static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn round(r: &Round<'_>) -> Vec<Row> {
    let Ok(_turn) = TURN.try_lock() else { return Vec::new() };
    if ops::company(r.data, r.me) {
        return Vec::new();
    }
    let mut all = Vec::new();
    let rows = ad::due(r.data, r.me).into_iter().filter_map(|(o, s)| one(r, &o, &s, &mut |over| all.push(ad::Stood { group: s.group.clone(), order: o.id.clone(), over }))).collect();
    ad::stood(r.data, r.writer, r.me, r.now, &all);
    rows
}

struct Going<'a> {
    r: &'a Round<'a>,
    p: Plan,
}

impl Going<'_> {
    fn keep(&self) -> Result<(), String> {
        auto::save_plan(self.r.data, self.r.writer, self.r.me, self.r.now, &self.p).map_err(|e| ops::said(e.said()))
    }

    fn at(&mut self, state: State, why: &str) -> Row {
        let same = self.p.state == state && self.p.why == why;
        (self.p.state, self.p.why) = (state, why.to_string());
        if !same || self.p.at == 0 {
            if self.p.at == 0 {
                self.p.at = self.r.now;
            }
            if let Err(e) = self.keep() {
                return self.row(&e);
            }
        }
        self.row(why)
    }

    fn row(&self, why: &str) -> Row {
        Row { id: self.p.order.clone(), state: self.p.state, why: why.to_string() }
    }
}

fn one(r: &Round<'_>, o: &Order, s: &Settings, stood: &mut dyn FnMut(bool)) -> Option<Row> {
    let was = auto::plan(r.data, r.me, &o.id).ok()?;
    let known = was.is_some();
    let mut g = Going { r, p: was.unwrap_or_else(|| Plan { order: o.id.clone(), group: s.group.clone(), ..Plan::default() }) };
    let chain = eravon_watch::poll::order_chain(r.data, r.me, o);
    let w = match r.ways.wire(chain) {
        Ok(w) => w,
        Err(e) => return known.then(|| g.row(&ops::said(e))),
    };
    if let Err(e) = eravon_standard::chain::code_matches(&w.t, &w.table, &o.instance, &w.logic, eravon_standard::chain::CaseOf::Text(&o.case_id)) {
        return known.then(|| g.row(&ops::said((e.name(), e.detail()))));
    }
    let sw = crate::house::orders::sw(&w);
    let stand = match deliver::stand(&sw, &o.instance, &o.case_id) {
        Ok(x) => x,
        Err(e) => return known.then(|| g.row(&ops::said(e))),
    };
    if stand.live.phase != deliver::FUNDED {
        if stand.live.phase > deliver::FUNDED {
            stood(true);
        }
        let ours = !g.p.tx.is_empty();
        return known.then(|| g.at(if ours { State::Claimed } else { State::Closed }, ""));
    }
    match deliver::gate(&stand) {
        Ok(()) => stood(false),
        Err((n, _)) if n == deliver::E_DELIVER_LATE => {
            stood(true);
            return known.then(|| g.at(g.p.state, LATE));
        }
        Err(_) => {
            stood(false);
            return None;
        }
    }
    g.p.by = stand.live.seat.map_or(0, |x| x.window_end);
    Some(deliver_one(&mut g, o, &w).unwrap_or_else(|why| {
        let state = g.p.state;
        g.at(state, &why)
    }))
}

fn deliver_one(g: &mut Going<'_>, o: &Order, w: &eravon_cli::shared::Wire) -> Result<Row, String> {
    let r = g.r;
    let c = super::case_ref(r.data, r.me, Seat::Seller, &o.instance)?;
    let x = Sending { s: r.session, data: r.data, me: r.me, now: r.now, inline: true };
    let m = ops::members_of(r.data, r.me, &c.case, true).map_err(ops::said)?;
    let buyer = m.parties.iter().find(|p| ops::role_word(&m, &p.address) == "buyer").map(|p| p.address.clone()).ok_or_else(|| ops::no(ops::E_NO_CASE, "no buyer on this order"))?;
    if !g.p.fixed() {
        post::need_on(&x.home()).map_err(ops::said)?;
        let mut dir = Seen::directory(&ops::directory(), r.now);
        let found = dir.find(&buyer);
        dir.close();
        match found {
            Find::Open { .. } => {}
            Find::NotSetUp | Find::Off { .. } if !holds() => {}
            Find::NotSetUp | Find::Off { .. } => return Ok(g.at(State::Waiting, NOT_SET_UP)),
            Find::Unreachable => return Err(eravon_casepost::outbox::WHY_DIRECTORY_DOWN.into()),
            Find::Conflict => return Err("conflict".into()),
        }
        match auto::take(r.data, r.writer, r.me, r.now, &g.p.group, &o.id).map_err(|e| ops::said(e.said()))? {
            Some(what) => g.p.messages = auto::messages_of(&what),
            None => return Ok(g.at(State::Out, "")),
        }
        (g.p.state, g.p.why) = (State::Sending, String::new());
        g.p.at = r.now;
        g.keep()?;
    }
    for i in 0..g.p.messages.len() {
        if g.p.state == State::Sent {
            break;
        }
        if let Some((state, why)) = sent(g, &x, &c, &buyer, i)?.filter(|_| holds()) {
            return Ok(g.at(state, &why));
        }
    }
    if g.p.state != State::Sent {
        let _ = g.at(State::Sent, "");
    }
    claimed(g, o, w)
}

fn holds() -> bool {
    true
}


fn sent(g: &mut Going<'_>, x: &Sending<'_>, c: &CaseRef, buyer: &str, i: usize) -> Result<Option<(State, String)>, String> {
    let fresh = g.p.messages[i].id.is_empty();
    if fresh {
        let id = match adopted(g, x, c, i)? {
            Some(id) => id,
            None => entered(g, x, c, i)?,
        };
        g.p.messages[i].id = id;
        g.keep()?;
    }
    let id = g.p.messages[i].id.clone();
    let row = |b: &post::Book| b.deliveries(&id).into_iter().find(|d| d.address.eq_ignore_ascii_case(buyer) || d.seat == "buyer");
    let mut now = row(&ops::book_of(x.data, x.me, c)?);
    if !now.as_ref().is_some_and(post::Delivery::done) {
        if now.as_ref().is_some_and(|d| d.state == post::SENDING) {
            ops::deliver(x, c, &id)?;
        } else {
            let _ = ops::resend(x, c, &id, Some(buyer))?;
        }
        now = row(&ops::book_of(x.data, x.me, c)?);
    }
    Ok(match now {
        Some(d) if d.done() => None,
        Some(d) if matches!(d.state.as_str(), post::NONE | post::OFF | post::CLOSED) => Some((State::Waiting, if d.state == post::CLOSED { "closed" } else { NOT_SET_UP }.to_string())),
        Some(d) => Some((State::Sending, d.why.unwrap_or(d.state))),
        None => Some((State::Sending, "relayDown".into())),
    })
}

fn is_it(e: &post::Stored, m: &Message) -> bool {
    let Some(l) = eravon_casepost::letter::read(&e.letter) else { return false };
    match &m.file {
        None => l.blobs.is_empty() && l.event.content == m.text,
        Some(f) => l.blobs.first().is_some_and(|b| eravon_casepost::hexs::lower(&b.ox) == f.sha256),
    }
}

fn adopted(g: &Going<'_>, x: &Sending<'_>, c: &CaseRef, i: usize) -> Result<Option<String>, String> {
    let Some(after) = g.p.messages[i].after else { return Ok(None) };
    let b = ops::book_of(x.data, x.me, c)?;
    let had = |id: &str| g.p.messages.iter().any(|m| m.id == id);
    Ok(b.entries.iter().filter(|e| e.mine && e.seq > after && is_it(e, &g.p.messages[i])).map(|e| e.letter.id_hex()).find(|id| !had(id)))
}

fn entered(g: &mut Going<'_>, x: &Sending<'_>, c: &CaseRef, i: usize) -> Result<String, String> {
    let file = match &g.p.messages[i].file {
        Some(f) => Some((f.name.clone(), auto::bytes_of(x.data, x.me, f).map_err(|e| ops::said(e.said()))?)),
        None => None,
    };
    if g.p.messages[i].after.is_none() {
        let last = ops::book_of(x.data, x.me, c)?.entries.iter().map(|e| e.seq).max().unwrap_or(0);
        g.p.messages[i].after = Some(last);
        g.keep()?;
    }
    let hiding = super::hidden::Hiding::As(super::hidden::of_kind(file.is_some()));
    ops::enter(x, c, "all", &g.p.messages[i].text, file, hiding).map(|o| o.id)
}

fn flying(w: &eravon_cli::shared::Wire, tx: &str) -> bool {
    match eravon_chain::sending::receipt(&w.t, &w.table, tx) {
        Ok(Some(r)) => {
            eravon_cli::send::landed(w, r.block);
            false
        }
        Ok(None) => {
            let held = eravon_chain::read::read_agreed(&w.t, &w.table, eravon_chain::seam::M_GET_TX, vec![eravon_literals::json::Out::S(tx.to_string())]);
            held.map_or(true, |r| !matches!(r.value, eravon_literals::json::In::Null))
        }
        Err(_) => true,
    }
}

fn claimed(g: &mut Going<'_>, o: &Order, w: &eravon_cli::shared::Wire) -> Result<Row, String> {
    let r = g.r;
    if !g.p.tx.is_empty() && flying(w, &g.p.tx) {
        return Ok(g.at(State::Sent, PENDING));
    }
    let files = ad::files_of(r.data, r.me, &g.p).map_err(ops::said)?;
    let sheet = deliver::sheet_of_bytes(&files, r.me, o, w.chain_id, &w.logic, Some(ad::NOTE.to_string())).map_err(ops::said)?;
    let held = eravon_zikaron::origins::held_bytes(&sheet.bytes, files).map_err(ops::said)?;
    let sw = crate::house::orders::sw(w);
    let mut got: Option<Result<deliver::Claimed, eravon_watch::Why>> = None;
    let p = &mut g.p;
    r.ways.post(w.chain_id, w, &mut |post| {
        got = Some(deliver::claim_held(r.data, r.writer, r.now, r.me, &sw, o, &sheet, held.clone(), "", ad::NOTE, post, &mut |tx, held| {
            eravon_dispute::outbox::hold_delivery(r.data, r.writer, r.now, r.me, &o.instance, w.chain_id, &o.case_id, held)?;
            p.tx = tx.to_string();
            auto::save_plan(r.data, r.writer, r.me, r.now, p).map_err(|e| e.said())
        }));
    });
    super::listen::bump();
    match got {
        Some(Ok(done)) => {
            g.p.tx = done.tx;
            Ok(g.at(State::Claimed, ""))
        }
        Some(Err((n, _))) if n == eravon_goods::goods::E_SENT_UNREAD => Ok(g.at(State::Sent, PENDING)),
        Some(Err(e)) => Err(ops::said(e)),
        None => Err(ops::no("E_VAULT_LOCKED", "the key is not open")),
    }
}
