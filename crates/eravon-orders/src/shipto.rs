use eravon_shipto::{Address, Fault, Field};
use eravon_store::record::{Kind, Record};
use eravon_store::seam::Box_;

use crate::{Why, a5w, why};

pub const E_FIELD: &str = "E_SHIPTO_FIELD";
pub const E_NAMED: &str = "E_SHIPTO_NAMED";
pub const E_NOT_IN: &str = "E_SHIPTO_NOT_IN";
pub const E_COUNTRY: &str = "E_SHIPTO_COUNTRY";

const AUTO_ID: &str = "shipto-auto";
const AUTO: &str = "auto";
const DIAL: &str = "dial";
const DEFAULT: &str = "default";
const YES: &str = "true";
const NTH: &str = "nth";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub id: String,
    pub owner: String,
    pub address: Address,
    pub default: bool,
    nth: u64,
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
        let l = eravon_shipto::clean(label).to_lowercase();
        self.rows.iter().find(|k| k.address.label.to_lowercase() == l)
    }

    pub fn found(&self, label: &str) -> Result<&Kept, Why> {
        self.named(label).ok_or_else(|| why(E_NOT_IN, eravon_shipto::clean(label)))
    }

    pub fn hits<'a>(&'a self, q: &str) -> Vec<&'a Kept> {
        let q = q.trim().to_lowercase();
        self.rows.iter().filter(|k| q.is_empty() || [&k.address.label, &k.address.name, &k.address.city, &k.address.region].iter().any(|v| v.to_lowercase().contains(&q)) || eravon_shipto::Tongue::ALL.iter().any(|t| eravon_shipto::places::name(&k.address.country, *t).is_some_and(|n| n.to_lowercase().contains(&q)))).collect()
    }
}

fn rows_of(data: &str, me: &str) -> Result<Vec<(String, Record)>, Why> {
    let s = eravon_vault::store::open_read(data).map_err(a5w)?;
    let mut out = Vec::new();
    for owner in eravon_vault::store::archive_of(data, me).map_err(a5w)? {
        match s.list(&owner, Box_::Orders) {
            Ok(rows) => out.extend(rows.into_iter().filter(|r| r.kind == Kind::ShipTo).map(|r| (owner.clone(), r))),
            Err(eravon_store::fault::Fault::Missing(_)) => {}
            Err(e) => return Err(a5w(e)),
        }
    }
    Ok(out)
}

fn address_of(r: &Record) -> Address {
    let mut a = Address { dial: r.field(DIAL).unwrap_or_default().to_string(), ..Address::default() };
    for f in Field::ALL {
        *a.slot(f) = r.field(f.word()).unwrap_or_default().to_string();
    }
    a
}

pub fn book(data: &str, me: &str) -> Result<Book, Why> {
    let (switch, mut rows): (Vec<_>, Vec<_>) = rows_of(data, me)?.into_iter().partition(|(_, r)| r.id == AUTO_ID);
    let nth = |r: &Record| r.field(NTH).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
    rows.sort_by(|(_, a), (_, b)| (nth(a), a.created, &a.id).cmp(&(nth(b), b.created, &b.id)));
    let first = rows.iter().filter(|(_, r)| r.field(DEFAULT) == Some(YES)).max_by_key(|(_, r)| r.updated).or_else(|| rows.first()).map(|(_, r)| r.id.clone());
    Ok(Book {
        auto: switch.iter().max_by_key(|(_, r)| r.updated).is_some_and(|(_, r)| r.field(AUTO) == Some(YES)),
        rows: rows.into_iter().map(|(owner, r)| Kept { default: Some(&r.id) == first.as_ref(), address: address_of(&r), nth: nth(&r), id: r.id, owner }).collect(),
    })
}

pub fn auto_on(data: &str, me: &str) -> Result<bool, Why> {
    book(data, me).map(|b| b.auto)
}

fn put(data: &str, writer: &str, now: u64, (owner, id, nth): (&str, &str, u64), a: &Address, default: bool) -> Result<(), Why> {
    let mut fields: Vec<(String, String)> = Field::ALL.into_iter().filter(|f| !a.get(*f).is_empty()).map(|f| (f.word().to_string(), a.get(f).to_string())).collect();
    fields.push((DIAL.into(), a.dial.clone()));
    fields.push((NTH.into(), nth.to_string()));
    if default {
        fields.push((DEFAULT.into(), YES.into()));
    }
    let s = eravon_vault::store::open_write(data, writer, now).map_err(a5w)?;
    s.put(owner, Kind::ShipTo, id, &fields, &[], now).map(|_| ()).map_err(a5w)
}

pub fn why_of(bad: &[(Field, Fault)]) -> Option<Why> {
    let said = |v: &[&(Field, Fault)]| v.iter().map(|(f, e)| format!("{}: {}", f.word(), e.said())).collect::<Vec<_>>().join("; ");
    match bad {
        [] => None,
        [(Field::Country, Fault::Country), ..] => Some(why(E_COUNTRY, said(&[&bad[0]]))),
        _ => Some(why(E_FIELD, said(&bad.iter().collect::<Vec<_>>()))),
    }
}

fn fit(b: &Book, a: Address, own: Option<&str>) -> Result<Address, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let a = a.tidy();
    if let Some(w) = why_of(&a.faults()) {
        return Err(w);
    }
    match b.named(&a.label) {
        Some(k) if Some(k.id.as_str()) != own => Err(why(E_NAMED, k.address.label.clone())),
        _ => Ok(a),
    }
}

fn alone_by_default(data: &str, writer: &str, now: u64, b: &Book, own: &str) -> Result<(), Why> {
    for k in b.rows.iter().filter(|k| k.default && k.id != own) {
        put(data, writer, now, (&k.owner, &k.id, k.nth), &k.address, false)?;
    }
    Ok(())
}

pub fn add(data: &str, writer: &str, now: u64, me: &str, a: Address, default: bool) -> Result<String, Why> {
    let b = book(data, me)?;
    let a = fit(&b, a, None)?;
    let default = default || b.rows.is_empty();
    let id = format!("shipto-{}", eravon_os::random(4).map_err(|e| why("E_UNREADABLE", e.to_string()))?.iter().map(|b| format!("{b:02x}")).collect::<String>());
    let nth = b.rows.iter().map(|k| k.nth).max().map_or(0, |n| n + 1);
    put(data, writer, now, (me, &id, nth), &a, default)?;
    if default {
        alone_by_default(data, writer, now, &b, &id)?;
    }
    Ok(a.label)
}

pub fn edit(data: &str, writer: &str, now: u64, me: &str, label: &str, a: Address, default: Option<bool>) -> Result<String, Why> {
    let b = book(data, me)?;
    let k = b.found(label)?;
    let a = fit(&b, a, Some(&k.id))?;
    let default = default.unwrap_or(k.default);
    put(data, writer, now, (&k.owner, &k.id, k.nth), &a, default)?;
    if default {
        alone_by_default(data, writer, now, &b, &k.id)?;
    }
    Ok(a.label)
}

pub fn remove(data: &str, writer: &str, now: u64, me: &str, label: &str) -> Result<String, Why> {
    let b = book(data, me)?;
    let k = b.found(label)?;
    let s = eravon_vault::store::open_write(data, writer, now).map_err(a5w)?;
    s.delete(&k.owner, Kind::ShipTo, &k.id).map_err(a5w)?;
    Ok(k.address.label.clone())
}

pub fn set_auto(data: &str, writer: &str, now: u64, me: &str, on: bool) -> Result<(), Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let owner = rows_of(data, me)?.into_iter().filter(|(_, r)| r.id == AUTO_ID).max_by_key(|(_, r)| r.updated).map_or_else(|| me.to_string(), |(o, _)| o);
    let s = eravon_vault::store::open_write(data, writer, now).map_err(a5w)?;
    s.put(&owner, Kind::ShipTo, AUTO_ID, &[(AUTO.into(), if on { YES } else { "false" }.into())], &[], now).map(|_| ()).map_err(a5w)
}
