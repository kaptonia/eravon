use eravon_literals::json::Out;

use super::face::{amount, obj, opt, s, section};
use crate::house::buyer_home::BHome;
use crate::house::buyer_orders::BRow;
use crate::house::i18n::{filln, get, library, Key, Lang};

pub enum NoteGo {
    Order(String),
    Goods,
    Account,
}

pub fn note_go(n: &eravon_home::notes::Note) -> Option<(&'static str, NoteGo)> {
    use eravon_home::notes::Kind;
    match n.kind {
        Kind::Backup => Some(("home.goSettings", NoteGo::Account)),
        Kind::Link if n.instance.is_empty() => Some(("home.goGoods", NoteGo::Goods)),
        _ if !n.instance.is_empty() => Some(("home.goOrder", NoteGo::Order(n.instance.clone()))),
        _ => None,
    }
}

pub fn note_line(lang: Lang, n: &eravon_home::notes::Note) -> String {
    let say = library(lang, &n.say);
    if n.instance.is_empty() || n.subject.is_empty() {
        return say;
    }
    say.replace(&n.subject, &crate::house::orders::order_label(&n.subject))
}

pub fn note_sub(n: &eravon_home::notes::Note) -> String {
    if n.instance.is_empty() || n.say.contains(&n.subject) { String::new() } else { crate::house::orders::order_label(&n.subject) }
}

pub fn open_notes<'a>(notes: &'a [eravon_home::notes::Note], marks: &[(String, bool, bool)]) -> Vec<&'a eravon_home::notes::Note> {
    notes.iter().filter(|n| !marks.iter().any(|(k, d, _)| *k == n.key && *d)).collect()
}

pub fn short_line(sh: &crate::shell::Shell, h: &BHome) -> Option<String> {
    (!h.short.is_empty()).then(|| filln(Key::HomeChainsShort, &[&h.short.iter().map(|c| sh.house_chain_named(*c)).collect::<Vec<_>>().join("、")]))
}

pub fn active_sub(h: &BHome, syncing: bool, short: Option<&String>, lang: Lang) -> String {
    let unread = matches!(&h.active, Some(Err(e)) if super::order::unread(&e.name));
    if unread {
        return super::order::unread_word(syncing);
    }
    if let Some(s) = short {
        return s.clone();
    }
    format!("{} {}", eravon_home::notes::orders_to_handle(h.notes.as_ref().and_then(|r| r.as_deref().ok()).unwrap_or_default(), &h.marks), get(lang, Key::HomeTodo).0)
}

pub fn done_sub(short: Option<&String>, lang: Lang) -> String {
    short.cloned().unwrap_or_else(|| get(lang, Key::OrdersWordLapsed).0)
}

pub fn row_name(r: &BRow) -> String {
    if r.product.is_empty() { crate::house::orders::row_label(&r.row) } else { r.product.clone() }
}

pub fn act_line(lang: Lang, a: &eravon_home::activity::Act) -> String {
    match &a.unread {
        Some(_) if crate::house::i18n::is_phone() => format!("{} · {}", get(lang, Key::HomeActUnread).0, crate::house::orders::order_label(&a.order)),
        Some((n, d)) => format!("{} {}{}", crate::house::orders::order_label(&a.order), get(lang, Key::HomeActUnread).0, crate::house::refusal::line(lang, n, d)),
        None => format!("{} {}", crate::house::orders::order_label(&a.order), library(lang, &a.say)),
    }
}

pub fn fresh(sh: &crate::shell::Shell) -> Option<&BHome> {
    sh.desk.sh.buyer_home.as_ref().filter(|h| h.fresh_for(&sh.desk.addr))
}

pub fn page_state(sh: &crate::shell::Shell) -> Option<(&'static str, String, String)> {
    let lang = crate::lang::lang();
    if sh.desk.addr.is_empty() || sh.anchor.is_none() {
        return Some(("noKey", get(lang, Key::ChipNoKey).0, get(lang, Key::PageFirstRun).0));
    }
    if sh.home.is_none() {
        return Some(("noHome", get(lang, Key::FaultWhatNoHome).0, get(lang, Key::SetChangeHome).0));
    }
    None
}

fn order_row(r: &BRow, lang: Lang) -> Out {
    let (say, shade) = super::order::row_pill(r, lang, super::order::Past::Unsaid);
    let turn = r.row.status.as_ref().ok().map(|st| super::order::turn_word(st.word, lang)).unwrap_or_default();
    obj(vec![
        ("amount", amount(&crate::house::coin::pair(r.row.chain_id, lang, &r.row.amount, r.row.decimals, &r.row.token))),
        ("deadline", s(if r.row.deadline == 0 { String::new() } else { super::figure::day_or(r.row.deadline) })),
        ("instance", s(r.row.instance.clone())),
        ("name", s(row_name(r))),
        ("readOnly", Out::B(r.access == eravon_after::act::Access::ByCall)),
        ("say", s(say)),
        ("seller", s(eravon_orders::table::short(&r.seller))),
        ("shade", s(shade.word())),
        ("turn", s(turn)),
    ])
}

fn note_row(lang: Lang, n: &eravon_home::notes::Note) -> Out {
    let go = match note_go(n).map(|(_, g)| g) {
        Some(NoteGo::Order(i)) => obj(vec![("instance", s(i)), ("to", s("order"))]),
        Some(NoteGo::Account) => obj(vec![("to", s("data"))]),
        Some(NoteGo::Goods) | None => Out::Null,
    };
    obj(vec![
        ("go", go),
        ("key", s(n.key.clone())),
        ("kind", s(format!("{:?}", n.kind).to_ascii_lowercase())),
        ("line", s(note_line(lang, n))),
        ("sub", s(note_sub(n))),
    ])
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    if let Some((state, head, go)) = page_state(sh) {
        return vec![("state", s(state)), ("stateSay", obj(vec![("go", s(go)), ("head", s(head))]))];
    }
    let Some(h) = fresh(sh) else { return vec![("state", s("loading"))] };
    if h.stopped {
        return vec![("state", s("locked")), ("stateSay", obj(vec![("go", s(String::new())), ("head", s(get(lang, Key::PinLockedTitle).0))]))];
    }
    let syncing = sh.house_in_flight(crate::task::Kind::Sync);
    let short = short_line(sh, h);
    let (balance, sub) = super::order::home_balance(h, syncing, lang);
    let name = sh.identities.as_ref().and_then(|r| r.now()).map(|(row, _)| crate::house::notice::applied::id_name(row));
    let notes: Vec<Out> = match &h.notes {
        Some(Ok(v)) => open_notes(v, &h.marks).into_iter().map(|n| note_row(lang, n)).collect(),
        _ => Vec::new(),
    };
    let acts: Vec<Out> = match &h.activity {
        Some(Ok(v)) => v
            .iter()
            .map(|a| {
                obj(vec![
                    ("at", s(if a.unread.is_some() { String::new() } else { super::figure::short_at(a.at) })),
                    ("bad", Out::B(a.unread.is_some())),
                    ("line", s(act_line(lang, a))),
                    ("minute", s(if a.at > 0 { eravon_orders::when::minute(a.at) } else { String::new() })),
                    ("tx", s(a.tx.clone())),
                ])
            })
            .collect(),
        _ => Vec::new(),
    };
    vec![
        ("active", obj(vec![("figure", s(super::order::home_count(&h.active, lang))), ("short", Out::B(short.is_some())), ("sub", s(active_sub(h, syncing, short.as_ref(), lang)))])),
        ("activity", obj(vec![("rows", Out::A(acts)), ("section", section(lang, &h.activity, syncing))])),
        ("badge", Out::N(h.badge)),
        ("balance", Out::A(balance.into_iter().map(|(f, u)| Out::A(vec![s(f), s(u)])).collect())),
        ("balanceSub", s(sub)),
        ("balanceTitle", s(match &name {
            Some(n) => format!("{} · {n}", get(lang, Key::PlStepBalance).0),
            None => get(lang, Key::PlStepBalance).0,
        })),
        ("done", obj(vec![("figure", s(super::order::home_count(&h.done, lang))), ("short", Out::B(short.is_some())), ("sub", s(done_sub(short.as_ref(), lang)))])),
        ("name", opt(name)),
        ("notes", obj(vec![("rows", Out::A(notes)), ("section", section(lang, &h.notes, syncing))])),
        ("orders", Out::A(h.orders.iter().map(|r| order_row(r, lang)).collect())),
        ("state", s("ready")),
    ]
}
