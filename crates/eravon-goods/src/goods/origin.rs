use eravon_store::record::{Kind, Record};
use eravon_store::seam::Box_;

use super::{field, Ctx, Fault};

const CELLS: [&str; 11] = [field::BUNDLE, field::SITE, field::SITE_KEY, field::SITE_GROUP, field::SITE_CANDS, field::SITE_DRAFT, field::DIGITAL, field::SWAP, field::REOPEN, field::DROP, field::DROPPED];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    pub site: String,
    pub key: String,
    pub group: String,
    pub cands: Vec<String>,
    pub draft: String,
    pub digital: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub bundle: String,
    pub origin: Option<Origin>,
    pub swap: bool,
}

impl Origin {
    pub fn of(r: &Record) -> Option<Origin> {
        let text = |k: &str| r.field(k).unwrap_or_default().to_string();
        r.field(field::SITE).map(|site| Origin {
            site: site.to_string(),
            key: text(field::SITE_KEY),
            group: text(field::SITE_GROUP),
            cands: text(field::SITE_CANDS).split(',').filter(|c| !c.is_empty()).map(str::to_string).collect(),
            draft: text(field::SITE_DRAFT),
            digital: r.field(field::DIGITAL) == Some("true"),
        })
    }

    fn cell(&self, k: &str) -> String {
        match k {
            field::SITE => self.site.clone(),
            field::SITE_KEY => self.key.clone(),
            field::SITE_GROUP => self.group.clone(),
            field::SITE_CANDS => self.cands.join(","),
            field::SITE_DRAFT => self.draft.clone(),
            field::DIGITAL => if self.digital { "true".into() } else { String::new() },
            _ => String::new(),
        }
    }
}

impl Source {
    fn fingerprint(&self) -> &str {
        self.bundle.split(':').next().unwrap_or_default()
    }

    fn cell(&self, k: &str, old: Option<&Record>) -> String {
        match (k, &self.origin) {
            (field::BUNDLE, _) => self.bundle.clone(),
            (field::SWAP, _) => if self.swap { self.fingerprint().to_string() } else { String::new() },
            (field::REOPEN | field::DROP | field::DROPPED, _) => String::new(),
            (_, Some(o)) => o.cell(k),
            (_, None) => old.and_then(|r| r.field(k)).unwrap_or_default().to_string(),
        }
    }
}

pub(super) fn stamp(fields: &mut Vec<(String, String)>, from: Option<&Source>, old: Option<&Record>) {
    fields.retain(|(k, _)| !CELLS.contains(&k.as_str()));
    for k in CELLS {
        let v = match from {
            Some(s) => s.cell(k, old),
            None => old.and_then(|r| r.field(k)).unwrap_or_default().to_string(),
        };
        if !v.is_empty() {
            fields.push((k.to_string(), v));
        }
    }
}

fn put(c: &Ctx<'_>, id: &str, cells: &[(&str, String)]) -> Result<(), Fault> {
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let r = s.get(&owner, Box_::Products, id)?;
    if cells.iter().all(|(k, v)| r.field(k).unwrap_or_default() == v) {
        return Ok(());
    }
    let mut fields: Vec<(String, String)> = r.fields.iter().filter(|(k, _)| !cells.iter().any(|(x, _)| x == k)).cloned().collect();
    fields.extend(cells.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_string(), v.clone())));
    s.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(())
}

pub fn restamp(c: &Ctx<'_>, id: &str, from: &Source) -> Result<(), Fault> {
    let cells: Vec<(&str, String)> = CELLS.into_iter().filter(|k| from.origin.is_some() || *k == field::BUNDLE).map(|k| (k, from.cell(k, None))).collect();
    put(c, id, &cells)
}

pub fn swapping(r: &Record) -> bool {
    r.field(field::SWAP).is_some()
}

pub fn swap_bundle(r: &Record) -> Option<&str> {
    r.field(field::BUNDLE).filter(|_| swapping(r)).and_then(|x| x.split_once(':')).map(|(fp, _)| fp)
}

pub fn swapped(c: &Ctx<'_>, id: &str) -> Result<(), Fault> {
    put(c, id, &[(field::SWAP, String::new())])
}

pub fn reopening(r: &Record) -> bool {
    r.field(field::REVOKED).is_some() && r.field(field::REOPEN).is_some_and(|v| r.field(field::VERSION) == Some(v))
}

pub fn reopen(c: &Ctx<'_>, id: &str, fingerprint: Option<&str>) -> Result<(), Fault> {
    let version = super::record(c.data, c.me, id)?.field(field::VERSION).unwrap_or_default().to_string();
    let on = fingerprint.is_some();
    put(c, id, &[(field::SWAP, fingerprint.unwrap_or_default().to_string()), (field::REOPEN, if on { version } else { String::new() })])
}

pub fn ends(data: &str, me: &str, id: &str) -> Result<Option<u64>, Fault> {
    Ok(super::terms_of(data, me, id)?.and_then(|b| eravon_terms::doc::terms(&b).ok()).map(|t| t.expiry))
}

pub fn dropping<'a>(r: &'a Record) -> Option<&'a str> {
    r.field(field::DROP)
}

pub fn drop_with(c: &Ctx<'_>, id: &str, fingerprint: Option<&str>) -> Result<(), Fault> {
    put(c, id, &[(field::DROP, fingerprint.unwrap_or_default().to_string())])
}

pub fn dropped(c: &Ctx<'_>, id: &str) -> Result<(), Fault> {
    put(c, id, &[(field::DROP, String::new()), (field::DROPPED, "true".into())])
}

pub fn was_dropped(r: &Record) -> bool {
    r.field(field::DROPPED).is_some()
}

pub fn adopt(c: &Ctx<'_>, id: &str) -> Result<bool, Fault> {
    if ends(c.data, c.me, id)?.is_some_and(|e| crate::resign::ends_soon(e, c.now)) {
        return Ok(false);
    }
    let (live, edit) = (super::load(c.data, c.me, id)?, super::load_edit(c.data, c.me, id)?);
    let s = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let r = s.get(&owner, Box_::Products, id)?;
    if r.field(field::DRAFT) != Some("false") || r.field(field::REVOKED).is_some() || r.field(field::EDITING).is_none() || !same_terms(&live, &edit) {
        return Ok(false);
    }
    let fields: Vec<(String, String)> = r.fields.iter().filter(|(k, _)| k != field::EDITING).cloned().collect();
    s.put(&owner, Kind::Product, id, &fields, &[(super::PART_DRAFT.to_string(), edit.seal())], c.now)?;
    Ok(true)
}

fn same_terms(a: &crate::draft::Draft, b: &crate::draft::Draft) -> bool {
    let bare = |d: &crate::draft::Draft| crate::draft::Draft { max_orders: None, max_count: None, auto_open: None, auto_relist: None, ..d.clone() };
    bare(a) == bare(b)
}
