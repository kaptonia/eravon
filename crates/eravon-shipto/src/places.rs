use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    fn at(self) -> usize {
        self as usize
    }
}

pub const FIRST: [&str; 8] = ["CN", "US", "DE", "AE", "ID", "FR", "ES", "SA"];

struct Row {
    code: &'static str,
    dial: &'static str,
    names: [&'static str; 6],
}

fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        include_str!("../data/countries.tsv")
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                let (code, dial) = (c.next()?, c.next()?);
                let mut names = [""; 6];
                for n in &mut names {
                    *n = c.next()?;
                }
                Some(Row { code, dial, names })
            })
            .collect()
    })
}

fn row(code: &str) -> Option<&'static Row> {
    rows().binary_search_by(|r| r.code.cmp(code)).ok().map(|i| &rows()[i])
}

pub fn codes() -> impl Iterator<Item = &'static str> {
    rows().iter().map(|r| r.code)
}

pub fn name(code: &str, t: Tongue) -> Option<&'static str> {
    row(code).map(|r| r.names[t.at()])
}

pub fn dial(code: &str) -> Option<&'static str> {
    row(code).map(|r| r.dial)
}

pub fn dial_of(digits: &str) -> Option<String> {
    (1..=3).rev().filter_map(|n| digits.get(..n)).find(|d| rows().iter().any(|r| r.dial == *d)).map(str::to_string)
}

pub fn listed(t: Tongue, q: &str) -> Vec<&'static str> {
    let order = include_str!("../data/order.tsv").lines().nth(t.at()).unwrap_or_default();
    let sorted = order.split('\t').skip(1);
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return FIRST.into_iter().chain(sorted.filter(|c| !FIRST.contains(c))).collect();
    }
    sorted.filter(|c| row(c).is_some_and(|r| r.code.to_lowercase() == q || r.names.iter().any(|n| n.to_lowercase().contains(&q)))).collect()
}

fn table() -> &'static [(&'static str, Vec<&'static str>)] {
    static REGIONS: OnceLock<Vec<(&'static str, Vec<&'static str>)>> = OnceLock::new();
    REGIONS.get_or_init(|| include_str!("../data/regions.tsv").lines().filter_map(|l| l.split_once('\t')).map(|(c, r)| (c, r.split('\t').collect())).collect())
}

pub fn regions(code: &str) -> &'static [&'static str] {
    table().iter().find(|(c, _)| *c == code).map_or(&[], |(_, r)| r)
}

pub fn local(region: &str) -> &str {
    split(region).0
}

fn split(region: &str) -> (&str, &str) {
    match region.char_indices().find(|(i, c)| c.is_ascii_alphabetic() && region[..*i].ends_with(' ') && !region[..*i].is_ascii()) {
        Some((i, _)) => (region[..i].trim_end(), &region[i..]),
        None => (region, region),
    }
}

pub fn region(code: &str, said: &str) -> Option<&'static str> {
    let s = said.trim().to_lowercase();
    regions(code).iter().copied().find(|r| {
        let (local, latin) = split(r);
        [*r, local, latin].iter().any(|x| x.to_lowercase() == s)
    })
}
