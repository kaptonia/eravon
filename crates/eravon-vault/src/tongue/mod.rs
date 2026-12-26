pub use crate::table::*;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

mod ar;
mod es;
mod fr;
mod id;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tongue {
    Zh,
    En,
    Es,
    Ar,
    Fr,
    Id,
}

impl Tongue {
    pub const ALL: [Tongue; 6] = [Tongue::Zh, Tongue::En, Tongue::Es, Tongue::Ar, Tongue::Fr, Tongue::Id];

    pub fn as_str(self) -> &'static str {
        match self {
            Tongue::Zh => Lang::Zh.as_str(),
            Tongue::En => Lang::En.as_str(),
            Tongue::Es => "es",
            Tongue::Ar => "ar",
            Tongue::Fr => "fr",
            Tongue::Id => "id",
        }
    }

    pub fn of(name: &str) -> Option<Tongue> {
        Tongue::ALL.into_iter().find(|t| t.as_str() == name)
    }

    pub fn of_system(tag: &str) -> Tongue {
        let first = tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
        Tongue::of(if first == "in" { Tongue::Id.as_str() } else { &first }).unwrap_or(Tongue::En)
    }

    pub fn base(self) -> Lang {
        if self == Tongue::Zh { Lang::Zh } else { Lang::En }
    }

    fn words(self) -> Option<&'static HashMap<&'static str, &'static str>> {
        static ES: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
        static AR: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
        static FR: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
        static ID: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
        let (held, rows, more): (_, &'static [(Key, &'static str)], &'static [(&'static str, &'static str)]) = match self {
            Tongue::Zh | Tongue::En => return None,
            Tongue::Es => (&ES, &es::TABLE, &es::MORE),
            Tongue::Ar => (&AR, &ar::TABLE, &ar::MORE),
            Tongue::Fr => (&FR, &fr::TABLE, &fr::MORE),
            Tongue::Id => (&ID, &id::TABLE, &id::MORE),
        };
        Some(held.get_or_init(|| {
            let en: HashMap<usize, &'static str> = TABLE.iter().map(|(k, _, en)| (*k as usize, *en)).collect();
            more.iter().copied().chain(rows.iter().filter_map(|(k, w)| en.get(&(*k as usize)).map(|e| (*e, *w)))).collect()
        }))
    }
}

impl From<Lang> for Tongue {
    fn from(l: Lang) -> Tongue {
        match l {
            Lang::Zh => Tongue::Zh,
            Lang::En => Tongue::En,
        }
    }
}

static OVER_EN: AtomicU8 = AtomicU8::new(1);

thread_local! {
    static HERE: Cell<Option<Tongue>> = const { Cell::new(None) };
}

pub fn over_english() -> Tongue {
    HERE.with(Cell::get).unwrap_or_else(|| Tongue::ALL[usize::from(OVER_EN.load(Ordering::Relaxed))])
}

pub fn tongue() -> Tongue {
    if let Some(t) = HERE.with(Cell::get) {
        return t;
    }
    if lang() == Lang::Zh { Tongue::Zh } else { over_english() }
}

pub fn speak(t: Tongue) {
    let over = if t == Tongue::Zh { Tongue::En } else { t };
    OVER_EN.store(Tongue::ALL.iter().position(|x| *x == over).map_or(1, |i| i as u8), Ordering::Relaxed);
    set(t.base());
}

pub fn speaking<T>(t: Tongue, say: impl FnOnce() -> T) -> T {
    struct Back(Option<Tongue>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.with(|c| c.set(self.0));
        }
    }
    let _back = Back(HERE.with(|c| c.replace(Some(t))));
    say()
}

pub fn plain<T>(say: impl FnOnce() -> T) -> T {
    speaking(Tongue::En, say)
}

pub fn shown(en: &'static str) -> &'static str {
    over_english().words().and_then(|w| w.get(en).copied()).unwrap_or(en)
}

pub fn units(lang: Lang) -> &'static crate::tokens::Words<'static> {
    static SAID: OnceLock<[crate::tokens::Words<'static>; Tongue::ALL.len()]> = OnceLock::new();
    let (zh, en) = (&crate::tokens::ZH, &crate::tokens::EN);
    match lang {
        Lang::Zh => zh,
        Lang::En => &SAID.get_or_init(|| Tongue::ALL.map(|t| speaking(t, || crate::tokens::Words { smallest: shown(en.smallest), unlisted: shown(en.unlisted) })))[over_english() as usize],
    }
}

pub fn pair(k: Key) -> (&'static str, &'static str) {
    crate::table::both(k)
}

pub fn both(k: Key) -> (&'static str, &'static str) {
    let (zh, en) = pair(k);
    (zh, shown(en))
}

pub fn t(k: Key) -> &'static str {
    let (zh, en) = pair(k);
    match lang() {
        Lang::Zh => zh,
        Lang::En => shown(en),
    }
}

pub fn twin(s: &str) -> Option<&'static str> {
    crate::table::twin(s)
}

const ISOLATE: char = '\u{2068}';
const RELEASE: char = '\u{2069}';

fn arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06ff}')
}

pub fn apart(tpl: &str, arg: &str) -> String {
    let plain_figure = arg.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ':' | '/' | '%' | '،' | ' '));
    if plain_figure || arg.starts_with(ISOLATE) || !tpl.chars().any(arabic) { arg.to_string() } else { format!("{ISOLATE}{arg}{RELEASE}") }
}

pub fn own_way(shown: String) -> String {
    if tongue() != Tongue::Ar || shown.is_empty() || shown.starts_with(ISOLATE) { shown } else { format!("{ISOLATE}{shown}{RELEASE}") }
}

pub fn filln(k: Key, args: &[&str]) -> String {
    let tpl = t(k);
    let mut out = String::with_capacity(tpl.len() + 16);
    let mut rest = tpl;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}').and_then(|j| after[..j].parse::<usize>().ok().map(|n| (j, n))) {
            Some((j, n)) if n < args.len() => {
                out.push_str(&apart(tpl, args[n]));
                rest = &after[j + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn fill1(k: Key, a: &str) -> String {
    filln(k, &[a])
}

pub fn fill2(k: Key, a: &str, b: &str) -> String {
    filln(k, &[a, b])
}

pub fn fill3(k: Key, a: &str, b: &str, c: &str) -> String {
    filln(k, &[a, b, c])
}

#[cfg(test)]
mod tests;
