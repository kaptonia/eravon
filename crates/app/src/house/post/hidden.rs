use eravon_casepost::hexs;
use super::ship::{Ships, Told};
use eravon_casepost::hidden::{self, Before, Hide, Of, Pairs, StandIn};
use eravon_casepost::post::Book;
use eravon_literals::json::Out;

use crate::house::i18n::{t, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hiding {
    Shown,
    As(Of),
    Usual,
}

impl Hiding {
    pub fn asked(said: Option<&str>, file: bool) -> Result<Hiding, String> {
        match said.filter(|v| !v.is_empty()) {
            None => Ok(Hiding::Usual),
            Some("true") => Ok(Hiding::As(of_kind(file))),
            Some("false") => Ok(Hiding::Shown),
            Some(x) => Err(format!("E_ARGS: --hidden takes true or false: {x:?}")),
        }
    }

    pub fn settled(self, file: bool, seat: eravon_store::vault::Seat, line: &str) -> Option<bool> {
        match self {
            Hiding::As(_) => Some(true),
            Hiding::Usual if file && seat == eravon_store::vault::Seat::Seller && line == ALL => None,
            Hiding::Shown | Hiding::Usual => Some(false),
        }
    }
}

pub const ALL: &str = "all";

pub fn line_named(line: &str, me: &str) -> String {
    match line {
        "" | "group" => ALL.into(),
        l if l.eq_ignore_ascii_case(me) => "judge".into(),
        l => l.into(),
    }
}

pub fn of_kind(file: bool) -> Of {
    if file { Of::File } else { Of::Message }
}

pub fn pairs(data: &str, me: &str, book: &Book) -> Told {
    let (stands, ships) = (book.entries.iter().any(|e| hidden::read(&e.letter.content).is_some()), Ships::any(book));
    if !stands && !ships {
        return Told::default();
    }
    let f = book.case.as_ref().and_then(|c| super::facts::load_case(data, me, Some(c.chain), &c.venue));
    let mine: Vec<&str> = book.entries.iter().filter(|e| e.mine).map(|e| e.from.as_str()).collect();
    let bought = |e: &eravon_casepost::post::Stored| if e.mine { book.seat == "buyer" } else { f.as_ref().is_some_and(|f| f.seat_of(&e.from) == "buyer") };
    let pairs = Pairs::of(book, &|a| a.eq_ignore_ascii_case(me) || mine.contains(&a) || f.as_ref().is_some_and(|f| matches!(f.seat_of(a), "buyer" | "seller")));
    Told { pairs, ships: Ships::of(book, &bought) }
}

fn sent_key(of: Of) -> Key {
    match of {
        Of::Address => Key::HideSentAddress,
        Of::File => Key::HideSentFile,
        Of::Message => Key::HideSentText,
    }
}

pub fn says(of: Of) -> String {
    t(sent_key(of))
}

pub fn hide(of: Of) -> Hide {
    let before = match crate::lang::tongue() {
        crate::lang::Tongue::En => Before::default(),
        _ => Before { sign: format!("{}({})", says(of), t(Key::HideOn)), print: t(Key::HidePrint) },
    };
    Hide { of, before }
}

pub fn out(s: &StandIn) -> Out {
    Out::O(vec![("content", Out::B(s.content.is_some())), ("fingerprint", Out::S(hexs::lower(&s.mark.print))), ("of", Out::S(s.mark.of.word().to_string()))])
}

pub fn alone(s: &StandIn) -> String {
    format!("{} · {}", says(s.mark.of), t(Key::HideNotCome))
}

pub fn waits(seat: &str) -> String {
    t(if seat == "seller" { Key::HideWaitsBuyer } else { Key::HideWaitsSeller })
}
