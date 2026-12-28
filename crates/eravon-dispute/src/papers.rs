use eravon_casepost::host::{Shelf, Store};

use crate::host::{Kept, FACTS};
use crate::{Why, why};

pub type Files = Vec<(String, Vec<u8>)>;

const HEAD: &str = "paper-";
const MANIFEST: &str = "manifest";
const NAMES: &str = "names";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paper {
    pub owner: String,
    pub manifest: String,
    pub names: Vec<String>,
    record: String,
}

fn head(chain: u64, instance: &str) -> String {
    let h = eravon_casepost::file::sha256(format!("{chain}|{}", instance.to_ascii_lowercase()).as_bytes());
    format!("{FACTS}{HEAD}{}-", eravon_casepost::hexs::lower(&h[..8]))
}

fn name(chain: u64, instance: &str, manifest: &str) -> String {
    let m = manifest.trim_start_matches("0x").to_ascii_lowercase();
    format!("{}{}", head(chain, instance), m.get(..16).unwrap_or(&m))
}

pub fn keep(data: &str, writer: &str, now: u64, me: &str, chain: u64, instance: &str, manifest: &str, files: &[(String, Vec<u8>)]) -> Result<(), Why> {
    if let Some((n, _)) = files.iter().find(|(_, b)| b.len() as u64 > eravon_evidence::listing::FILE_BOUND) {
        return Err(why("E_DISPUTE_LIST", format!("{n} 超过 16 MiB")));
    }
    let fields = vec![(MANIFEST.to_string(), manifest.to_ascii_lowercase()), (NAMES.to_string(), files.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join("\n"))];
    let parts: Vec<(String, Vec<u8>)> = files.iter().enumerate().map(|(i, (_, b))| (format!("p{i}"), b.clone())).collect();
    Kept { data, writer, now }.put(me, Shelf::Post, &name(chain, instance, manifest), &fields, &parts).map_err(|(n, d)| why(&n, d))
}

fn paper(st: &Kept<'_>, owner: &str, record: String) -> Option<Paper> {
    let fields = st.fields(owner, Shelf::Post, &record).ok()??;
    let f = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
    Some(Paper { owner: owner.to_string(), manifest: f(MANIFEST), names: f(NAMES).lines().map(str::to_string).collect(), record })
}

pub fn all(data: &str, owners: &[String], chain: u64, instance: &str) -> Result<Vec<Paper>, Why> {
    let (st, head) = (Kept { data, writer: "", now: 0 }, head(chain, instance));
    let mut out = Vec::new();
    for o in owners {
        for n in st.names(o, Shelf::Post).map_err(|(n, d)| why(&n, d))?.into_iter().filter(|n| n.starts_with(&head)) {
            out.extend(paper(&st, o, n));
        }
    }
    Ok(out)
}

pub fn file(data: &str, p: &Paper, name: &str) -> Option<Vec<u8>> {
    let i = p.names.iter().position(|n| n == name)?;
    Kept { data, writer: "", now: 0 }.part(&p.owner, Shelf::Post, &p.record, &format!("p{i}")).ok()?
}

pub fn files(data: &str, p: &Paper) -> Option<Files> {
    p.names.iter().map(|n| Some((n.clone(), file(data, p, n)?))).collect()
}

pub fn originals(data: &str, chain: u64, instance: &str, manifest: &[u8]) -> Option<Vec<eravon_zikaron::origins::File>> {
    let hash = format!("0x{}", eravon_casepost::hexs::lower(&eravon_casepost::file::sha256(manifest)));
    let owners = eravon_vault::store::identity_table(data).unwrap_or_default();
    let record = name(chain, instance, &hash);
    let st = Kept { data, writer: "", now: 0 };
    let p = owners.iter().find_map(|o| paper(&st, o, record.clone()))?;
    held(manifest, files(data, &p)?).ok().map(eravon_zikaron::origins::Held::into_files)
}

pub fn held(manifest: &[u8], files: Files) -> Result<eravon_zikaron::origins::Held, Why> {
    let listed = eravon_evidence::sheet::check(manifest).map_err(|e| why("E_DISPUTE_LIST", format!("{e:?}")))?;
    let media = |n: &str| listed.files.iter().find(|f| f.name() == n).map(|f| f.media_type().to_string()).unwrap_or_default();
    eravon_zikaron::origins::held_bytes(manifest, files.into_iter().map(|(n, b)| (n.clone(), media(&n), b)).collect())
}
