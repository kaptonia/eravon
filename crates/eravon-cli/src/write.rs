use eravon_terms as k2;

use crate::fault::{Fault, R};
use crate::seam;

fn checked<T>(bytes: Vec<u8>, read: impl FnOnce(&[u8]) -> R<T>) -> R<Vec<u8>> {
    read(&bytes)?;
    Ok(bytes)
}

pub fn land(path: &str, bytes: &[u8]) -> R<()> {
    if holds(path, bytes) {
        return Ok(());
    }
    eravon_store::landing::land_bytes(std::path::Path::new(path), bytes).map_err(|t| match t {
        eravon_store::landing::Trouble::Occupied(_) => occupied(path),
        eravon_store::landing::Trouble::Io(_, said) => Fault::Io(format!("写不进 {path}:{said}")),
    })
}

pub fn land_received(path: &str, bytes: &[u8]) -> R<()> {
    let at = std::path::Path::new(path);
    let had = std::fs::symlink_metadata(at).is_ok();
    land(path, bytes)?;
    eravon_os::received(at).map_err(|e| {
        if !had {
            let _ = std::fs::remove_file(at);
        }
        Fault::Io(e.to_string())
    })
}

pub fn free(items: &[(&str, &[u8])]) -> R<()> {
    for (i, (p, bytes)) in items.iter().enumerate() {
        if std::fs::symlink_metadata(p).is_ok() && !holds(p, bytes) {
            return Err(occupied(p));
        }
        if items[..i].iter().any(|(q, b)| q == p && b != bytes) {
            return Err(occupied(p));
        }
    }
    Ok(())
}

fn holds(path: &str, bytes: &[u8]) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_file() && m.len() == bytes.len() as u64 => std::fs::read(path).map(|b| b == bytes).unwrap_or(false),
        _ => false,
    }
}

fn occupied(path: &str) -> Fault {
    Fault::Exists(format!("{path} 已经有了,一个字节也没盖"))
}

pub fn terms_document(block: &[u8]) -> R<Vec<u8>> {
    let mut out = Vec::new();
    out.extend_from_slice(format!("```{}\n", seam::V_TERMS).as_bytes());
    out.extend_from_slice(block);
    out.extend_from_slice(b"\n```\n");
    checked(out, |b| k2::doc::terms(b).map_err(Fault::from))
}

pub fn receipt(
    terms_hash: &str,
    candidate: u64,
    buyer_key: &str,
    buyer_payout: &str,
    open_by: u64,
    prev: &str,
    sig: &str,
    seq: Option<u64>,
) -> R<Vec<u8>> {
    Ok(eravon_order_form::papers::receipt(terms_hash, candidate, buyer_key, buyer_payout, open_by, prev, sig, seq)?)
}

pub fn pack(
    chain_id: u64,
    instance: &str,
    case_id: &str,
    link_bytes: &[u8],
    listing_bytes: &[u8],
    receipt_bytes: &[u8],
    attachments: &[String],
) -> R<Vec<u8>> {
    Ok(eravon_order_form::papers::pack(chain_id, instance, case_id, link_bytes, listing_bytes, receipt_bytes, attachments)?)
}
