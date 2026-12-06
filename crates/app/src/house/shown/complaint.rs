use eravon_dispute::complaint::Kind;
use eravon_literals::json::Out;

use super::face::{obj, opt, s};
use crate::house::complaint::Complaint;
use crate::house::i18n::{get, Key, Lang};

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

pub fn kind_word(lang: Lang, k: Kind) -> String {
    w(
        lang,
        match k {
            Kind::Dispatch => Key::CpKindDispatch,
            Kind::Pass => Key::CpKindPass,
            Kind::AuditInput => Key::CpKindAuditInput,
            Kind::Other => Key::CpKindOther,
        },
    )
}

pub fn written_line(lang: Lang, path: &str) -> String {
    let p = std::path::Path::new(path);
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let dir = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    crate::house::i18n::filln_in(lang, Key::CpWritten, &[&name, &dir])
}

pub fn out(c: &Complaint, lang: Lang) -> Out {
    let guilds: Vec<Out> = c
        .guild
        .as_ref()
        .map(|l| {
            l.iter()
                .map(|g| {
                    let (name, home, note, unread) = match &g.card {
                        Err(x) => (None, None, None, Some(format!("{} · {}", w(lang, Key::CpCardUnread), crate::house::refusal::line(lang, &x.name, &x.detail)))),
                        Ok(card) if !card.read() => (None, None, None, Some(if card.none() { w(lang, Key::CpCardNone) } else { format!("{} · {}", w(lang, Key::CpCardUnread), card.card) })),
                        Ok(card) => (Some(card.name.clone().unwrap_or_else(|| w(lang, Key::CpNoName))), card.home.clone(), card.words.clone().filter(|x| !x.trim().is_empty()), None),
                    };
                    obj(vec![("address", s(g.address.clone())), ("home", opt(home)), ("name", opt(name)), ("note", opt(note)), ("pointer", s(g.pointer.clone())), ("short", s(eravon_orders::table::short(&g.address))), ("unread", opt(unread))])
                })
                .collect()
        })
        .unwrap_or_default();
    let to_said = match &c.guild {
        Err(x) => Some(crate::house::refusal::line(lang, &x.name, &x.detail)),
        Ok(l) if l.is_empty() => Some(w(lang, Key::ErrECOMPLAINTNOGUILD)),
        Ok(_) => None,
    };
    let written = match &c.written {
        Some(Ok(p)) => obj(vec![("file", s(p.clone())), ("line", s(written_line(lang, p)))]),
        Some(Err(x)) => obj(vec![("refused", s(crate::house::refusal::line(lang, &x.name, &x.detail)))]),
        None => Out::Null,
    };
    obj(vec![
        ("guilds", Out::A(guilds)),
        ("instance", s(c.instance.clone())),
        ("judge", s(c.judge.clone())),
        ("kinds", Out::A(Kind::ALL.iter().map(|k| obj(vec![("label", s(kind_word(lang, *k))), ("word", s(k.word()))])).collect())),
        ("pickHint", s(w(lang, Key::CpPickGuild))),
        ("toSaid", opt(to_said)),
        ("written", written),
    ])
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_written_line_on_the_phone_names_the_file_and_not_its_scratch_folder() {
        let path = "/data/x/outbox/1733000000000-0/complaint-a1b2c3d4-1796005560.json";
        let desk = super::written_line(crate::house::i18n::Lang::Zh, path);
        assert!(desk.contains("complaint-a1b2c3d4-1796005560.json") && desk.contains("1733000000000-0"), "the desktop names the folder it chose: {desk}");
        let phone = crate::house::i18n::filln_in(crate::house::i18n::Lang::Zh, crate::house::i18n::phone_word(crate::house::i18n::Key::CpWritten, true), &["complaint-a1b2c3d4-1796005560.json", "1733000000000-0"]);
        assert!(!phone.contains("1733000000000-0") && !phone.contains("/data/"), "victim: a phone user told the file is in a scratch folder named by a clock: {phone}");
    }
}
