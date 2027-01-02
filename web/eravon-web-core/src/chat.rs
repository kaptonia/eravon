use crate::say::{bool_of, fill, list, maybe, obj, say, str_of, text, Lang, Word};
use crate::web::{Args, Go, How, Reply, Trouble, Web};
use eravon_casepost::hidden::{Before, Hide, Of, Pairs};
use eravon_casepost::host::{Host as _, Said};
use eravon_casepost::letter::{self, Line, Type};
use eravon_casepost::member::{Members, Role};
use eravon_casepost::outbox::{self, Staged};
use eravon_casepost::post::{self, Book, CaseRef, Delivery, Entry, Stored};
use eravon_casepost::wire::Wire as _;
use eravon_literals::json::{Out, Raw};
use eravon_shipto::Sent;
use eravon_web_post::desk::{Live, SEAT};
use eravon_web_post::ship::Bought;
use eravon_web_post::{Air, House};
use std::rc::Rc;

#[derive(Clone, Debug, Default)]
pub struct Look {
    pub n: Option<u64>,
    pub m: Option<String>,
    judge: bool,
    picking: bool,
    picked: Vec<String>,
    fetching: Option<String>,
    resending: Option<String>,
    unsent: Option<(String, String)>,
}

impl Look {
    pub(crate) fn args(&self) -> Args {
        Args { n: self.n, ..Args::default() }
    }

    pub(crate) fn open(&mut self, with: &Args) {
        if with.n != self.n {
            *self = Look { n: with.n, ..Look::default() };
        }
        self.m = with.m.clone();
    }

    pub(crate) fn picks(&self) -> Vec<String> {
        self.picked.clone()
    }

    pub(crate) fn at(&mut self, n: u64, judge: bool) {
        *self = Look { n: Some(n), judge, ..Look::default() };
    }
}

pub(crate) struct Told {
    pub words: String,
    pub hard: bool,
    pub resend: bool,
    pub settings: bool,
}

pub(crate) fn seat_word(seat: &str, l: Lang) -> &'static str {
    say(match seat {
        "buyer" => Word::IdSeatGrantee,
        "judge" => Word::PlCands,
        _ => Word::IdSeatAuthor,
    }, l)
}

pub(crate) fn delivery_words(state: &str, why: &str, seat: &str, l: Lang) -> Option<Told> {
    let role = seat_word(seat, l);
    let told = |words: String, hard, resend, settings| Some(Told { words, hard, resend, settings });
    let failed = |cause: &str, settings| told(fill(Word::MsgFailed, l, &[cause]), true, true, settings);
    match state {
        "delivered" | "received" | "sending" | "waiting" | "" => None,
        "none" => told(format!("{role}{}", say(Word::MsgDNoneResend, l)), false, true, false),
        "off" | "closed" => told(format!("{role}{}", say(Word::MsgStateClosed, l)), false, false, false),
        "stopped" => told(say(Word::MsgJudgeSwap, l).into(), false, false, false),
        "notCurrent" => told(say(Word::MsgDNotCurrent, l).into(), true, false, false),
        "conflict" => told(say(Word::MsgWhyConflict, l).into(), true, false, false),
        _ => match why {
            "filesMedia" => failed(say(Word::ErrEMSGFILESMEDIA, l), true),
            "tooLarge" => failed(say(Word::ErrEMSGTOOLARGE, l), true),
            "filesTooLarge" => failed(say(Word::MsgDBig, l), true),
            "filesRefused" => failed(say(Word::MsgDFilesRefused, l), true),
            "filesDown" => failed(say(Word::ErrEMSGFILESDOWN, l), true),
            "notMember" => told(fill(Word::MsgFailed, l, &[say(Word::MsgWhyNotMember, l)]), true, false, false),
            "relayRefused" | "authRefused" => failed(&fill(Word::MsgDRelayRefused, l, &[role]), false),
            eravon_casepost::outbox::WHY_DIRECTORY_DOWN => failed(&fill(Word::MsgDDirectory, l, &[role]), false),
            _ => failed(&fill(Word::MsgDRelay, l, &[role]), false),
        },
    }
}

fn shown_state(state: &str) -> &'static str {
    match state {
        "delivered" => "delivered",
        "received" => "received",
        "sending" => "sending",
        "waiting" => "waiting",
        "none" => "none",
        "off" | "closed" => "closed",
        _ => "failed",
    }
}

struct Seen<'a> {
    h: &'a House,
    me: String,
    book: Book,
    members: Option<Members>,
    pairs: Pairs,
    ships: Vec<(u64, String, Sent)>,
    outbox: Vec<Staged>,
    lang: Lang,
}

pub(crate) fn role_of(m: Option<&Members>, a: &str) -> &'static str {
    match m.map(|m| m.roles_of(a)).and_then(|r| r.first().copied()) {
        Some(Role::Party(0)) => "buyer",
        Some(Role::Party(_)) => "seller",
        _ => "judge",
    }
}

impl<'a> Seen<'a> {
    fn of(h: &'a House, c: &CaseRef, lang: Lang) -> Option<Seen<'a>> {
        let me = h.who(&c.case.venue);
        let book = post::book_of(h, &me, c).ok()?;
        let members = h.case(&c.case).map(|x| x.members);
        let party = |a: &str| a.eq_ignore_ascii_case(&me) || members.as_ref().is_some_and(|m| m.parties.iter().any(|p| p.address.eq_ignore_ascii_case(a) || p.stands_for.eq_ignore_ascii_case(a)));
        let pairs = Pairs::of(&book, &party);
        let ships = book.entries.iter().filter(|e| e.mine && e.line == Line::Group).filter_map(|e| Some((e.letter.created_at, e.letter.id_hex(), eravon_shipto::read(&e.letter.content)?))).collect();
        let outbox = outbox::list(h, &me).unwrap_or_default().into_iter().filter(|s| s.instance.eq_ignore_ascii_case(&c.case.venue)).collect();
        Some(Seen { h, me, book, members, pairs, ships, outbox, lang })
    }

    fn line(&self, judge: bool) -> Line {
        if !judge {
            return Line::Group;
        }
        let stands = self.members.as_ref().and_then(|m| m.parties.iter().find(|p| p.address.eq_ignore_ascii_case(&self.me)).map(|p| p.stands_for.clone()));
        Line::Party(stands.unwrap_or_else(|| self.me.clone()))
    }

    fn from(&self, a: &str) -> Out {
        let me = a.eq_ignore_ascii_case(&self.me);
        let former = !me && self.members.as_ref().is_some_and(|m| m.roles_of(a).is_empty());
        let seat = if me { SEAT } else { role_of(self.members.as_ref(), a) };
        obj(vec![("address", text(a)), ("former", Out::B(former)), ("label", text("")), ("me", Out::B(me)), ("seat", text(seat))])
    }

    fn told(&self, id: &str) -> Vec<Delivery> {
        self.book.told(id)
    }

    fn delivery(&self, ds: &[Delivery]) -> Out {
        let to = list(ds, |d| {
            let said = delivery_words(&d.state, d.why.as_deref().unwrap_or_default(), &d.seat, self.lang);
            let (words, hard, settings) = said.map_or((String::new(), false, false), |t| (t.words, t.hard, t.settings));
            obj(vec![("hard", Out::B(hard)), ("said", text(words)), ("settings", Out::B(settings)), ("state", text(shown_state(&d.state)))])
        });
        obj(vec![("sending", Out::B(ds.iter().any(|d| d.state == post::SENDING))), ("to", to)])
    }

    fn ship(&self, id: &str) -> Option<Out> {
        let (_, _, s) = self.ships.iter().find(|(_, i, _)| i == id)?;
        let last = eravon_shipto::latest(self.ships.iter().map(|(at, i, _)| (*at, i.clone())));
        let says = self.h.says();
        let rows: Vec<Out> = s.order().into_iter().filter(|f| SHOWN.contains(&f.word())).map(|f| {
            let v = if f == eravon_shipto::Field::Country { eravon_shipto::places::name(&s.country, says.tongue()).unwrap_or(&s.country) } else { s.get(f) };
            obj(vec![("field", text(f.word())), ("label", text(says.label(s.label(f)))), ("value", text(v))])
        }).collect();
        Some(obj(vec![("current", Out::B(last.as_deref() == Some(id))), ("formatted", text(s.block())), ("rows", Out::A(rows))]))
    }

    fn message(&self, e: &Stored) -> Option<Out> {
        let l = letter::read(&e.letter)?;
        let id = e.letter.id_hex();
        if self.pairs.joined(&id) {
            return None;
        }
        let event = match (l.kind, e.mine) {
            (Type::Receipt, _) | (Type::Opened, true) => return None,
            (Type::Added, _) => Some("evSent"),
            (Type::Closed, true) => Some("selfClosed"),
            (Type::Closed, false) => Some("memberClosed"),
            (Type::Opened, false) => Some("memberReopened"),
            _ => None,
        };
        let kind = match l.kind {
            Type::File => "file",
            Type::Evidence => "evidence",
            _ if event.is_some() => "system",
            _ => "text",
        };
        let rec = self.outbox.iter().find(|x| x.letter.eq_ignore_ascii_case(&id));
        let stand = self.pairs.over(&id).or_else(|| self.pairs.stand(&id));
        let file = l.blobs.first().filter(|_| l.kind == Type::File).map(|b| {
            let state = self.book.file_state(&id).0;
            obj(vec![("bytes", Out::N(b.bytes.saturating_sub(16))), ("name", text(b.name.clone())), ("state", text(if e.mine { "sent".into() } else { state }))])
        });
        let evidence = (l.kind == Type::Evidence).then(|| evidence_of(rec.map_or("delivered", |r| r.state.as_str()), rec.map_or(l.blobs.len() as u64, |r| self.h.files_of(r)), rec.map_or(0, |r| r.messages)));
        let seat = event.filter(|_| !e.mine && role_of(self.members.as_ref(), &e.from) == "seller").map(|_| text("seller"));
        Some(obj(vec![
            ("at", Out::N(e.letter.created_at)),
            ("delivery", if e.mine && event.is_none() && l.kind != Type::Evidence { self.delivery(&self.told(&id)) } else { Out::Null }),
            ("evidence", maybe(evidence, |x| x)),
            ("file", maybe(file, |x| x)),
            ("fresh", Out::Null),
            ("from", self.from(&e.from)),
            ("hidden", maybe(stand, |s| obj(vec![("content", Out::B(s.content.is_some())), ("of", text(s.mark.of.word()))]))),
            ("id", text(id.clone())),
            ("kind", text(kind)),
            ("shipTo", maybe(self.ship(&id), |x| x)),
            ("system", maybe(event, |ev| obj(vec![("event", text(ev)), ("seat", maybe(seat, |s| s))]))),
            ("text", text(e.letter.content.clone())),
            ("unread", Out::B(!e.mine && e.seq > self.book.read_of(&e.line))),
        ]))
    }

    fn waiting(&self) -> Vec<Out> {
        let held = |s: &&Staged| s.letter.is_empty() || !self.book.entries.iter().any(|e| e.letter.id_hex().eq_ignore_ascii_case(&s.letter));
        self.outbox.iter().filter(held).map(|s| {
            let none = ["delivery", "file", "fresh", "hidden", "shipTo", "system"].map(|k| (k, Out::Null));
            let mut m = vec![("at", Out::N(s.at)), ("evidence", evidence_of(&s.state, self.h.files_of(s), s.messages)), ("from", self.from(&self.me)), ("id", text(s.id.clone())), ("kind", text("evidence")), ("text", text("")), ("unread", Out::B(false))];
            m.extend(none);
            m.sort_by(|a, b| a.0.cmp(b.0));
            obj(m)
        }).collect()
    }

    fn unread_on(&self, line: &Line) -> u64 {
        let r = self.book.read_of(line);
        self.book.entries.iter().filter(|e| e.line == *line && !e.mine && e.seq > r && !self.pairs.joined(&e.letter.id_hex()) && letter::read(&e.letter).is_some_and(|l| l.kind != Type::Receipt)).count() as u64
    }

    fn member(&self, a: &str) -> Out {
        let me = a.eq_ignore_ascii_case(&self.me);
        let m = self.members.as_ref();
        let on = [(false, "all"), (true, "judge")].into_iter().filter(|(j, _)| m.is_some_and(|m| m.holds(&self.line(*j), a))).map(|(_, w)| text(w)).collect();
        let last = self.book.out.iter().rev().flat_map(|(_, ds)| ds).find(|d| d.address.eq_ignore_ascii_case(a)).map(|d| d.state.as_str());
        let state = match last {
            _ if if me { self.book.closed } else { self.book.member_closed(a) } => "closed",
            Some("none") if !me => "none",
            Some("off") if !me => "closed",
            _ => "ok",
        };
        obj(vec![("label", text("")), ("lines", Out::A(on)), ("me", Out::B(me)), ("seat", text(if me { SEAT } else { role_of(m, a) })), ("state", text(state))])
    }

    fn everyone(&self) -> Vec<String> {
        self.members.as_ref().map(|m| m.parties.iter().chain(&m.judges).map(|x| x.address.clone()).collect()).unwrap_or_default()
    }

    fn last(&self, line: &Line) -> Option<(u64, &Stored)> {
        let shown = |e: &&Stored| e.line == *line && !self.pairs.joined(&e.letter.id_hex()) && letter::read(&e.letter).is_some_and(|l| l.kind != Type::Receipt);
        self.book.entries.iter().rev().find(shown).map(|e| (e.got_at, e))
    }

    fn said(&self, e: &Stored) -> String {
        let id = e.letter.id_hex();
        let l = letter::read(&e.letter);
        match l.as_ref().map(|l| l.kind) {
            Some(Type::File) => l.and_then(|l| l.blobs.first().map(|b| b.name.clone())).unwrap_or_default(),
            Some(Type::Evidence) => say(Word::OrdersEvidence, self.lang).into(),
            _ if self.ships.iter().any(|(_, i, _)| *i == id) => say(Word::ShipOne, self.lang).into(),
            _ => self.pairs.stand(&id).map_or_else(|| e.letter.content.clone(), |s| format!("{} · {}", say(sent_word(s.mark.of), self.lang), say(Word::HideNotCome, self.lang))),
        }
    }
}

const SHOWN: [&str; 7] = ["city", "country", "line1", "name", "phone", "postcode", "region"];

pub(crate) fn sent_word(of: Of) -> Word {
    match of {
        Of::Address => Word::HideSentAddress,
        Of::File => Word::HideSentFile,
        Of::Message => Word::HideSentText,
    }
}

pub(crate) fn before(of: Of, l: Lang) -> Before {
    if l == Lang::En {
        return Before::default();
    }
    Before { sign: format!("{}({})", say(sent_word(of), l), say(Word::HideOn, l)), print: say(Word::HidePrint, l).into() }
}

fn evidence_of(state: &str, files: u64, messages: u64) -> Out {
    obj(vec![("chained", Out::B(!matches!(state, "staged" | "waiting" | ""))), ("files", Out::N(files)), ("messages", Out::N(messages))])
}

pub(crate) fn unread(h: &House) -> u64 {
    h.bought().iter().filter_map(|b| Seen::of(h, &b.at, Lang::En)).filter(|s| !s.book.mute).map(|s| [false, true].iter().filter(|j| s.unread_on(&s.line(**j)) > 0).count() as u64).sum()
}

pub(crate) fn unread_of(h: &House, b: &Bought) -> u64 {
    Seen::of(h, &b.at, Lang::En).map_or(0, |s| [false, true].iter().map(|j| s.unread_on(&s.line(*j))).sum())
}

pub(crate) fn from_seller(h: &House, b: &Bought) -> bool {
    Seen::of(h, &b.at, Lang::En).is_some_and(|s| {
        let sells = |a: &str| a.eq_ignore_ascii_case(&b.seller) || (s.members.is_some() && role_of(s.members.as_ref(), a) == "seller");
        s.book.entries.iter().any(|e| !e.mine && e.line == Line::Group && sells(&e.from) && s.pairs.stand(&e.letter.id_hex()).is_none() && letter::read(&e.letter).is_some_and(|l| matches!(l.kind, Type::Note | Type::File)))
    })
}

fn live_out(h: &House, all: &[Live]) -> Vec<Live> {
    h.set().filter(|s| s.on).map(|s| s.inbox.iter().map(|u| h.live_of(u).map_or(Live::Connecting, |(l, _)| l)).filter(|l| all.contains(l)).collect()).unwrap_or_default()
}

const EVERY: [Live; 3] = [Live::Connecting, Live::Ok, Live::Unreachable];

impl Web {
    pub(crate) fn order_at(&self) -> Option<Bought> {
        let all = self.house()?.bought();
        let n = usize::try_from(self.hold.chat.n.unwrap_or(0)).ok()?;
        all.get(n).cloned()
    }

    pub(crate) fn arrive_chat(&self, screen: &str, with: &Args) -> Option<(&'static str, &'static str)> {
        let mut look = self.hold.chat.clone();
        look.open(with);
        Some(match screen {
            "msg-inbox" => ("msg-inbox", self.inbox_state()),
            "chat" => ("chat", self.chat_state(&look)),
            "chat-member" => ("chat-member", "ok"),
            "chat-delivery" => ("chat-delivery", self.delivery_state(&look)),
            "chat-close" => ("chat-close", "ask"),
            _ => return None,
        })
    }

    pub(crate) fn live_state(&self, screen: &str) -> Option<&'static str> {
        match screen {
            "msg-inbox" => Some(self.inbox_state()),
            "chat" => Some(self.chat_state(&self.hold.chat)),
            "set-stations" if !(self.waits() && self.at(screen) == "checking") => self.arrive_stations(screen).map(|(_, s)| s),
            _ => self.live_page(screen),
        }
    }

    fn live_page(&self, screen: &str) -> Option<&'static str> {
        if let Some(s) = self.agent_live(screen) {
            return Some(s);
        }
        if self.standing() != crate::web::Standing::Open {
            return None;
        }
        let pays = |s: &str| self.co().is_some() && self.arrive_pay(s).is_some();
        match screen {
            "order-save" | "order-import" if self.at(screen) == "busy" => None,
            "settings" => self.arrive_settings(screen).map(|(_, s)| s),
            "restore-scan" => Some(self.restore_sub()),
            s if s.starts_with("pay") && pays(s) => Some(self.pay_sub(s)),
            s => self
                .arrive_door(s)
                .or_else(|| self.arrive_orders(s, self.at(s)))
                .or_else(|| self.arrive_net(s))
                .filter(|(to, _)| *to == s)
                .map(|(_, sub)| sub)
                .or_else(|| self.order_page(s).map(|p| self.order_sub(p)))
                .or_else(|| self.after_live(s)).or_else(|| self.proof_live(s)).or_else(|| (s == "complaint").then(|| self.complaint_sub())).or_else(|| self.export_live(s)),
        }
    }

    fn inbox_state(&self) -> &'static str {
        let (Some(h), Some(set)) = (self.house(), self.mail()) else { return "not-set-up" };
        if !set.on {
            return "master-off";
        }
        let live = live_out(&h, &EVERY);
        if !live.is_empty() && live.iter().all(|l| *l == Live::Unreachable) {
            return "relay-down";
        }
        let seen: Vec<Seen<'_>> = h.bought().iter().filter_map(|b| Seen::of(&h, &b.at, self.lang)).collect();
        let talk = |s: &Seen<'_>| [false, true].iter().any(|j| s.last(&s.line(*j)).is_some());
        if !seen.iter().any(talk) {
            return "empty";
        }
        if unread(&h) > 0 { "unread" } else if seen.iter().any(|s| s.book.mute) { "muted" } else { "ok" }
    }

    fn chat_state(&self, look: &Look) -> &'static str {
        let (Some(h), Some(set)) = (self.house(), self.mail()) else { return "not-set-up" };
        if !set.on {
            return "master-off";
        }
        let Some(b) = usize::try_from(look.n.unwrap_or(0)).ok().and_then(|n| h.bought().get(n).cloned()) else { return "fail-no-case" };
        let Some(s) = Seen::of(&h, &b.at, self.lang) else { return "list-fail" };
        let Some(m) = &s.members else { return "fail-chain-unread" };
        if m.roles_of(&h.who(&b.at.case.venue)).is_empty() {
            return "fail-not-member";
        }
        let live = live_out(&h, &EVERY);
        if look.fetching.is_some() {
            "file-downloading"
        } else if look.picking {
            "picking"
        } else if look.unsent.is_some() {
            "msg-unsent"
        } else if s.book.closed {
            "closed"
        } else if !live.is_empty() && live.iter().all(|l| *l == Live::Unreachable) {
            "relay-down"
        } else if !live.contains(&Live::Ok) {
            "relay-connecting"
        } else if s.last(&s.line(look.judge)).is_none() && s.outbox.is_empty() {
            "empty"
        } else if s.unread_on(&s.line(look.judge)) > 0 {
            "new-line"
        } else if s.book.mute {
            "muted"
        } else if look.judge {
            "judge"
        } else {
            "all"
        }
    }

    fn delivery_state(&self, look: &Look) -> &'static str {
        if look.resending.is_some() {
            return "resending";
        }
        let bad = self.house().zip(self.order_at()).and_then(|(h, b)| {
            let s = Seen::of(&h, &b.at, self.lang)?;
            let id = look.m.clone()?;
            let ds = s.told(&id);
            let of = |d: &Delivery| delivery_words(&d.state, d.why.as_deref().unwrap_or_default(), &d.seat, self.lang);
            Some((ds.iter().any(|d| of(d).is_some_and(|t| t.settings)), ds.iter().any(|d| of(d).is_some())))
        });
        match bad {
            Some((true, _)) => "files",
            Some((false, true)) => "failed",
            _ => "ok",
        }
    }

    pub(crate) fn inbox_fields(&self) -> Vec<(&'static str, Out)> {
        let h = self.house();
        let set = self.mail();
        let mut rows: Vec<(u64, Out)> = Vec::new();
        for (b, h) in h.iter().flat_map(|h| h.bought().into_iter().map(move |b| (b, h))) {
            let Some(s) = Seen::of(h, &b.at, self.lang) else { continue };
            for judge in [false, true] {
                let line = s.line(judge);
                let Some((at, e)) = s.last(&line) else { continue };
                let last = obj(vec![("at", Out::N(e.letter.created_at)), ("from", obj(vec![("label", text("")), ("me", Out::B(e.mine))])), ("say", text(s.said(e)))]);
                rows.push((at, obj(vec![("face", text(b.seller.clone())), ("instance", text(b.at.case.venue.clone())), ("last", last), ("line", text(if judge { "judge" } else { "all" })), ("muted", Out::B(s.book.mute)), ("title", text(b.at.title.clone())), ("unread", Out::N(s.unread_on(&line)))])));
            }
        }
        rows.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        let inbox = obj(vec![("conversations", Out::A(rows.into_iter().map(|(_, r)| r).collect())), ("refused", Out::Null), ("said", Out::Null), ("setUp", Out::B(set.is_some()))]);
        let live = h.as_ref().map(|h| live_out(h, &[Live::Ok, Live::Unreachable])).unwrap_or_default();
        let status = obj(vec![("inbox", list(live, |l| obj(vec![("live", text(l.as_str()))]))), ("on", Out::B(set.is_some_and(|s| s.on)))]);
        vec![("shown", obj(vec![("inbox", inbox), ("pulling", Out::B(false)), ("status", status)]))]
    }

    pub(crate) fn chat_fields(&self) -> Vec<(&'static str, Out)> {
        let (look, h, set) = (&self.hold.chat, self.house(), self.mail());
        let b = self.order_at();
        let s = h.as_ref().zip(b.as_ref()).and_then(|(h, b)| Seen::of(h, &b.at, self.lang));
        let refused = match self.chat_state(look) {
            "fail-no-case" => Some("E_MSG_NO_CASE"),
            "fail-chain-unread" => Some(post::E_CHAIN_UNREAD),
            "fail-not-member" => Some(eravon_casepost::refuse::NOT_MEMBER),
            _ => None,
        };
        let words = refused.map(|r| self.banner(r));
        let judges = s.as_ref().and_then(|s| s.members.as_ref()).is_some_and(|m| m.judge_accepted());
        let sides: &[bool] = if judges { &[false, true] } else { &[false] };
        let lines = obj(vec![
            ("judgeAccepted", Out::B(judges)),
            ("lines", list(sides, |j| obj(vec![("line", text(if *j { "judge" } else { "all" })), ("unread", Out::N(s.as_ref().map_or(0, |s| s.unread_on(&s.line(*j)))))]))),
            ("members", Out::A(s.as_ref().map(|s| s.everyone().iter().map(|a| s.member(a)).collect()).unwrap_or_default())),
            ("muted", Out::B(s.as_ref().is_some_and(|s| s.book.mute))),
            ("next", maybe(words.clone(), |(_, n)| text(n))),
            ("on", Out::B(set.as_ref().is_some_and(|s| s.on))),
            ("receiving", Out::B(s.as_ref().is_none_or(|s| !s.book.closed))),
            ("refused", maybe(refused, text)),
            ("said", maybe(words, |(s, _)| text(s))),
            ("setUp", Out::B(set.is_some())),
        ]);
        let rows: Vec<Out> = s.as_ref().map(|s| {
            let line = s.line(look.judge);
            let mut v: Vec<Out> = s.book.entries.iter().filter(|e| e.line == line).filter_map(|e| s.message(e)).collect();
            if look.judge {
                v.extend(s.waiting());
            }
            v
        }).unwrap_or_default();
        let live = h.as_ref().map(|h| live_out(h, &EVERY)).unwrap_or_default();
        let ended = h.as_ref().zip(b.as_ref()).and_then(|(h, b)| h.case(&b.at.case)).is_some_and(|c| c.phase >= 4);
        let titles = h.as_ref().map(|h| h.bought()).unwrap_or_default();
        let (unsent, unsent_said) = look.unsent.clone().unwrap_or_default();
        vec![("shown", obj(vec![
            ("below", Out::N(0)),
            ("ended", Out::B(ended)),
            ("fetching", maybe(look.fetching.clone(), text)),
            ("fileMax", Out::N(eravon_casepost::FILE_MAX)),
            ("inbox", obj(vec![("conversations", list(titles, |b| obj(vec![("instance", text(b.at.case.venue)), ("title", text(b.at.title))])))])),
            ("instance", text(b.as_ref().map_or_else(|| format!("0x{}", "0".repeat(40)), |b| b.at.case.venue.clone()))),
            ("line", text(if look.judge { "judge" } else { "all" })),
            ("lines", lines),
            ("list", obj(vec![("messages", Out::A(rows)), ("refused", Out::Null), ("said", Out::Null)])),
            ("lock", Out::Null),
            ("moving", Out::A(Vec::new())),
            ("noShip", Out::B(h.as_ref().is_none_or(|h| h.ship_book().rows.is_empty()))),
            ("picked", list(&look.picked, |p| text(p.clone()))),
            ("picking", Out::B(look.picking)),
            ("pulling", Out::B(false)),
            ("setUpSaid", text("")),
            ("settingUp", Out::B(false)),
            ("status", obj(vec![("inbox", list(live, |l| obj(vec![("live", text(l.as_str()))])))])),
            ("title", text(b.map(|b| b.at.title).unwrap_or_default())),
            ("unsent", text(unsent)),
            ("unsentSaid", text(unsent_said)),
        ]))]
    }

    pub(crate) fn member_fields(&self) -> Vec<(&'static str, Out)> {
        let h = self.house();
        let s = h.as_ref().zip(self.order_at()).and_then(|(h, b)| Seen::of(h, &b.at, self.lang));
        let members = s.as_ref().map(|s| s.everyone().iter().map(|a| {
            let me = a.eq_ignore_ascii_case(&s.me);
            obj(vec![("address", text(a.clone())), ("inBook", Out::B(false)), ("label", text("")), ("me", Out::B(me)), ("seat", text(if me { SEAT } else { role_of(s.members.as_ref(), a) }))])
        }).collect()).unwrap_or_default();
        vec![("shown", obj(vec![("busy", Out::B(false)), ("lines", obj(vec![("members", Out::A(members))]))]))]
    }

    pub(crate) fn delivery_fields(&self) -> Vec<(&'static str, Out)> {
        let h = self.house();
        let s = h.as_ref().zip(self.order_at()).and_then(|(h, b)| Seen::of(h, &b.at, self.lang));
        let one = s.as_ref().zip(self.hold.chat.m.as_ref()).map(|(s, id)| {
            let to = list(s.told(id), |d| {
                let said = delivery_words(&d.state, d.why.as_deref().unwrap_or_default(), &d.seat, s.lang);
                let state = match shown_state(&d.state) {
                    "received" => "received",
                    "delivered" => "delivered",
                    _ => "failed",
                };
                let (words, hard, resend, settings) = said.map_or((String::new(), false, false, false), |t| (t.words, t.hard, t.resend, t.settings));
                obj(vec![("address", text(d.address)), ("hard", Out::B(hard)), ("label", text("")), ("resend", Out::B(resend)), ("said", text(words)), ("seat", text(if d.seat == "judge" { "judge" } else { "seller" })), ("settings", Out::B(settings)), ("state", text(state))])
            });
            obj(vec![("delivery", obj(vec![("to", to)])), ("from", obj(vec![("me", Out::B(true))])), ("id", text(id.clone()))])
        });
        let resending = maybe(self.hold.chat.resending.clone(), |a| obj(vec![("to", text(a))]));
        vec![("shown", obj(vec![("list", obj(vec![("messages", Out::A(one.into_iter().collect()))])), ("resending", resending)]))]
    }

    fn chat_again(&mut self, how: How) -> Reply {
        let sub = self.chat_state(&self.hold.chat);
        let args = self.hold.chat.args();
        self.go("chat", sub, how, args)
    }

    fn listens_again(&mut self, screen: &'static str) -> Option<Go> {
        self.desk.as_mut()?.listens_again();
        self.sync(true);
        let args = self.hold.chat.args();
        let sub = self.state_again(screen);
        Some(Go::Done(self.go(screen, sub, How::Replace, args)))
    }

    fn kept_then(&mut self) -> Option<Go> {
        self.wait(|_, air| async move { air.kept().await }, |w, ok| {
            let r = w.chat_again(How::Replace);
            Go::Done(if ok { r } else { r.trouble(crate::web::unstored()) })
        })
    }

    fn sends(&mut self, text: String, file: Option<(String, Vec<u8>)>, hidden: bool) -> Option<Go> {
        let c = self.order_at()?.at;
        let line = if self.hold.chat.judge { "judge" } else { "all" };
        let of = if file.is_some() { Of::File } else { Of::Message };
        let hide = hidden.then(|| Hide { of, before: before(of, self.lang) });
        let words = text.clone();
        self.wait(move |h, air| enters(h, air, c, Entry::note(line, &text, file).hidden(hide)), move |w, r| {
            w.hold.chat.unsent = r.err().map(|(n, _)| (words, w.banner(&n).0));
            let bad = w.hold.chat.unsent.is_some();
            let r = w.chat_again(How::Replace);
            Go::Done(if bad { r.failed() } else { r })
        })
    }

    pub(crate) fn says_in_case(&mut self, id: &str, text: String, then: impl FnOnce(&mut Web, Result<(), Said>) -> Go + 'static) -> Option<Go> {
        let c = self.house()?.bought().into_iter().find(|b| b.at.case.case_id.eq_ignore_ascii_case(id))?.at;
        self.wait(move |h, air| enters(h, air, c, Entry::note("all", &text, None)), move |w, r| then(w, r.map(|_| ())))
    }

    pub(crate) fn chatting(&mut self, here: &str, name: &str, args: &Raw, with: &Args) -> Option<Go> {
        if !["msg-inbox", "chat", "chat-delivery", "chat-close"].contains(&here) {
            return None;
        }
        let h = self.house()?;
        if here != "msg-inbox" {
            self.hold.chat.open(with);
        }
        match (here, name) {
            ("msg-inbox", "home-order") => {
                let instance = str_of(args, "instance")?;
                let n = h.bought().iter().position(|b| b.at.case.venue.eq_ignore_ascii_case(&instance))?;
                self.hold.chat.at(n as u64, str_of(args, "line").as_deref() == Some("judge"));
                Some(Go::Done(self.chat_again(How::Push)))
            }
            ("msg-inbox", "msg-inbox" | "msg-status") => self.listens_again("msg-inbox"),
            ("chat", "msg-list" | "msg-status") => self.listens_again("chat"),
            ("chat", "msg-line") => {
                self.hold.chat.judge = str_of(args, "line").as_deref() == Some("judge");
                Some(Go::Done(self.chat_again(How::Replace)))
            }
            ("chat", "msg-pick") => {
                let look = &mut self.hold.chat;
                match str_of(args, "id") {
                    _ if bool_of(args, "off") == Some(true) => (look.picking, look.picked) = (false, Vec::new()),
                    Some(id) if look.picking => match look.picked.iter().position(|p| *p == id) {
                        Some(i) => drop(look.picked.remove(i)),
                        None => look.picked.push(id),
                    },
                    _ => (look.picking, look.picked) = (true, Vec::new()),
                }
                Some(Go::Done(self.chat_again(How::Replace)))
            }
            ("chat", "msg-mute" | "msg-read") => {
                let c = self.order_at()?.at;
                let line = Seen::of(&h, &c, self.lang)?.line(self.hold.chat.judge);
                let r = if name == "msg-mute" { post::mute(&*h, &h.who(&c.case.venue), &c, bool_of(args, "on")?) } else { post::mark_read(&*h, &h.who(&c.case.venue), &c, &line, None) };
                match r {
                    Ok(_) => self.kept_then(),
                    Err((n, d)) => Some(Go::Done(self.chat_again(How::Replace).trouble(Trouble::new(n, d)))),
                }
            }
            ("chat" | "chat-close", "msg-receiving") => {
                let (c, on) = (self.order_at()?.at, bool_of(args, "on")?);
                self.wait(move |h, air| async move {
                    let since = h.reads(c.case.chain).await;
                    post::receiving_over(&air, &*h, &h.who(&c.case.venue), &c, on, since).await.map(|_| ())
                }, |w, r| {
                    let to = w.chat_again(How::Replace);
                    Go::Done(match r {
                        Ok(()) => to,
                        Err((n, d)) => to.trouble(Trouble::new(n, d)),
                    })
                })
            }
            ("chat", "msg-send") => self.sends(str_of(args, "text")?, None, bool_of(args, "hidden") == Some(true)),
            ("chat", "msg-send-file") => {
                let (name, bytes) = self.take_file(args)?;
                self.sends(String::new(), Some((name, bytes)), false)
            }
            ("chat", "msg-fetch") => self.fetches(str_of(args, "id")?),
            ("chat-delivery", "msg-resend") => {
                let (c, id, to) = (self.order_at()?.at, str_of(args, "message")?, str_of(args, "to")?);
                self.hold.chat.resending = Some(to.clone());
                self.set("chat-delivery", "resending");
                self.wait(move |h, air| async move { post::resend_over(&air, &*h, &h.who(&c.case.venue), &c, &id, Some(&to)).await.map(|_| ()) }, |w, r| {
                    w.hold.chat.resending = None;
                    let to = w.chat_again(How::Replace);
                    Go::Done(match r {
                        Ok(()) => to,
                        Err((n, d)) => to.trouble(Trouble::new(n, d)),
                    })
                })
            }
            _ => None,
        }
    }

    fn fetches(&mut self, id: String) -> Option<Go> {
        let c = self.order_at()?.at;
        self.hold.chat.fetching = Some(id.clone());
        self.set("chat", "file-downloading");
        let at = c.clone();
        self.wait(move |h, air| async move { post::fetch_file_over(&air, &*h, &h.who(&at.case.venue), &at, &id).await }, move |w, got| {
            w.hold.chat.fetching = None;
            let (stored, file) = match got {
                Ok(x) => x,
                Err(_) => return Go::Done(w.chat_again(How::Replace).failed()),
            };
            Go::Give(file.blob.name.clone(), file.plain.clone(), Box::new(move |w, took| {
                if !took {
                    return Go::Done(w.chat_again(How::Replace).trouble(Trouble::new("E_WEB_FILE", "the browser took no file")));
                }
                w.wait(move |h, air| async move { post::fetched_over(&air, &*h, &h.who(&c.case.venue), &c, &stored, &file, "").await }, |w, _| Go::Done(w.chat_again(How::Replace))).unwrap_or_else(|| Go::Done(Reply::stay()))
            }))
        })
    }
}

async fn enters(h: Rc<House>, air: Air, c: CaseRef, e: Entry) -> Result<String, Said> {
    let out = post::enter(&*h, &h.who(&c.case.venue), &c, e)?;
    if !air.kept().await {
        return Err((post::E_STORE.to_string(), "the browser did not store it".to_string()));
    }
    h.poke();
    Ok(out.id)
}

