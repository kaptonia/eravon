use crate::{clean, places, Address, Fault, Field, Tongue};

pub const E_FIELD: &str = "E_SHIPTO_FIELD";
pub const E_NAMED: &str = "E_SHIPTO_NAMED";
pub const E_NOT_IN: &str = "E_SHIPTO_NOT_IN";
pub const E_COUNTRY: &str = "E_SHIPTO_COUNTRY";

pub type Why = (String, String);

fn why(name: &str, detail: impl Into<String>) -> Why {
    (name.to_string(), detail.into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub id: String,
    pub owner: String,
    pub address: Address,
    pub default: bool,
    pub nth: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub rows: Vec<Kept>,
    pub auto: bool,
}

impl Book {
    pub fn default_one(&self) -> Option<&Kept> {
        self.rows.iter().find(|k| k.default)
    }

    pub fn named(&self, label: &str) -> Option<&Kept> {
        let l = clean(label).to_lowercase();
        self.rows.iter().find(|k| k.address.label.to_lowercase() == l)
    }

    pub fn found(&self, label: &str) -> Result<&Kept, Why> {
        self.named(label).ok_or_else(|| why(E_NOT_IN, clean(label)))
    }

    pub fn hits<'a>(&'a self, q: &str) -> Vec<&'a Kept> {
        let q = q.trim().to_lowercase();
        self.rows.iter().filter(|k| q.is_empty() || [&k.address.label, &k.address.name, &k.address.city, &k.address.region].iter().any(|v| v.to_lowercase().contains(&q)) || Tongue::ALL.iter().any(|t| places::name(&k.address.country, *t).is_some_and(|n| n.to_lowercase().contains(&q)))).collect()
    }

    pub fn next_nth(&self) -> u64 {
        self.rows.iter().map(|k| k.nth).max().map_or(0, |n| n + 1)
    }

    pub fn fit(&self, a: Address, own: Option<&str>) -> Result<Address, Why> {
        let a = a.tidy();
        if let Some(w) = why_of(&a.faults()) {
            return Err(w);
        }
        match self.named(&a.label) {
            Some(k) if Some(k.id.as_str()) != own => Err(why(E_NAMED, k.address.label.clone())),
            _ => Ok(a),
        }
    }
}

pub fn why_of(bad: &[(Field, Fault)]) -> Option<Why> {
    let said = |v: &[&(Field, Fault)]| v.iter().map(|(f, e)| format!("{}: {}", f.word(), e.said())).collect::<Vec<_>>().join("; ");
    match bad {
        [] => None,
        [(Field::Country, Fault::Country), ..] => Some(why(E_COUNTRY, said(&[&bad[0]]))),
        _ => Some(why(E_FIELD, said(&bad.iter().collect::<Vec<_>>()))),
    }
}
