use eravon_literals::json::{Out, Raw};

pub use crate::words::Word;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    Zh,
    #[default]
    En,
    Es,
    Ar,
    Fr,
    Id,
}

impl Lang {
    pub fn of(name: &str) -> Option<Lang> {
        [("zh", Lang::Zh), ("en", Lang::En), ("es", Lang::Es), ("ar", Lang::Ar), ("fr", Lang::Fr), ("id", Lang::Id)].into_iter().find(|(n, _)| *n == name).map(|(_, l)| l)
    }
}

pub fn say(w: Word, l: Lang) -> &'static str {
    crate::words::SAID[w as usize][l as usize]
}

pub fn fill(w: Word, l: Lang, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = say(w, l);
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}').and_then(|j| Some((j, args.get(after[..j].parse::<usize>().ok()?)?))) {
            Some((j, a)) => {
                out.push_str(a);
                rest = &after[j + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn text(s: impl Into<String>) -> Out {
    Out::S(s.into())
}

pub fn maybe<T>(x: Option<T>, of: impl FnOnce(T) -> Out) -> Out {
    x.map_or(Out::Null, of)
}

pub fn count(n: usize) -> Out {
    Out::N(n as u64)
}

pub fn list<T>(xs: impl IntoIterator<Item = T>, of: impl Fn(T) -> Out) -> Out {
    Out::A(xs.into_iter().map(of).collect())
}

pub fn obj(members: Vec<(&'static str, Out)>) -> Out {
    Out::O(members)
}

pub fn str_of(v: &Raw, k: &str) -> Option<String> {
    v.get(k).and_then(Raw::as_str).map(str::to_string)
}

pub fn secret_of(v: &Raw, k: &str) -> Secret {
    Secret::new(str_of(v, k).unwrap_or_default())
}

pub type Secret = eravon_galeed::vault::Zeroizing<String>;

pub fn num_of(v: &Raw, k: &str) -> Option<u64> {
    v.get(k).and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
}

pub fn bool_of(v: &Raw, k: &str) -> Option<bool> {
    match v.get(k) {
        Some(Raw::Bool(b)) => Some(*b),
        _ => None,
    }
}

pub fn arr_of<'a>(v: &'a Raw, k: &str) -> &'a [Raw] {
    match v.get(k) {
        Some(Raw::Arr(a)) => a,
        _ => &[],
    }
}
