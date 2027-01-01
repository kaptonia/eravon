use eravon_evidence as k6;
use eravon_galeed as k1;
use eravon_standard_abi::{call, order};

use crate::{why, Why};

pub const MEDIA: &str = "application/octet-stream";
pub const E_LIST: &str = "E_DISPUTE_LIST";
pub const E_EMPTY: &str = "E_DISPUTE_EMPTY";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub bytes: Vec<u8>,
    pub manifest: [u8; 32],
    pub files: Vec<(String, u64)>,
}

pub fn packable(name: &str) -> bool {
    k6::listing::name_packable(name).is_ok()
}

pub fn packed_name(i: usize, name: &str) -> String {
    if packable(name) {
        return name.to_string();
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e).filter(|e| !e.is_empty() && e.len() <= 8 && e.bytes().all(|c| c.is_ascii_alphanumeric()));
    match ext {
        Some(e) => format!("file-{}.{e}", i + 1),
        None => format!("file-{}", i + 1),
    }
}

pub fn item(name: &str, bytes: &[u8]) -> Result<k6::sheet::FileItem, Why> {
    k6::listing::name_packable(name).map_err(|w| why(E_LIST, w))?;
    k6::sheet::listed(name, bytes, MEDIA).map_err(|u| why(E_LIST, format!("{name}:{}", u.name())))
}

pub fn in_order(mut items: Vec<k6::sheet::FileItem>) -> Vec<k6::sheet::FileItem> {
    items.sort_by(|a, b| a.name().as_bytes().cmp(b.name().as_bytes()));
    items
}

pub fn written(items: Vec<k6::sheet::FileItem>, me: &str, instance: &str, case_id: &str, chain_id: u64, logic: &str, note: Option<String>) -> Result<Sheet, Why> {
    let s = |x: &str| k1::Value::Str(x.to_string());
    let subject = k1::Value::Obj(vec![
        ("chainId".into(), k1::Value::Int(chain_id)),
        ("codeHash".into(), k1::Value::Str(order::hex_of(&eravon_terms::derive::proxy_code_hash(logic)))),
        ("contract".into(), s(instance)),
        ("id".into(), s(case_id)),
        ("kind".into(), s("evm")),
    ]);
    let files = items.iter().map(|f| (f.name().to_string(), f.bytes())).collect();
    let no = |name: &str| why(name, "证据清单无效");
    let m = k6::listing::from_items(subject, me, items, note.filter(|n| !n.trim().is_empty()));
    let bytes = k6::sheet::build(&m).map_err(|t| no(t.name()))?;
    let manifest = k6::listing::claim_parameter(&m).map_err(|t| no(t.name()))?;
    k6::sheet::check(&bytes).map_err(|e| no(e.name()))?;
    Ok(Sheet { bytes, manifest, files })
}

pub fn lodging(instance: &str, case_id: [u8; 32], manifest: [u8; 32]) -> Result<call::Call, Why> {
    call::Action::Commit { case_id, manifest }.call(instance).map_err(|f| why(&f.name(), f.detail()))
}
