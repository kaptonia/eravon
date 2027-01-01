pub use eravon_buyer::buyer::standing::*;

pub fn signed_here(data: &str, me: &str, instance: &str) -> bool {
    use eravon_store::seam::Box_;
    let Ok(s) = eravon_vault::store::open_read(data) else { return false };
    let owners = eravon_vault::store::archive_of(data, me).unwrap_or_else(|_| vec![me.to_string()]);
    owners.iter().any(|o| {
        let rows = s.list(o, Box_::Packs).unwrap_or_default();
        rows.iter().any(|r| r.kind == eravon_store::record::Kind::OrderFile && r.field("instance").is_some_and(|i| i.eq_ignore_ascii_case(instance)) && s.part(o, Box_::Packs, &r.id, "receipt.json").is_ok())
    })
}

pub fn may_have_paid(data: &str, me: &str, chain: u64, instance: &str) -> bool {
    use crate::deskops::{receipts, underway};
    if !signed_here(data, me, instance) {
        return true;
    }
    let Ok(kept) = receipts::list_on(data, me, Some(chain)) else { return true };
    let keys = eravon_vault::store::keys_of(data, me).unwrap_or_else(|_| vec![me.to_string()]);
    let sent = underway::of(&keys);
    let new = |r: &&underway::Row| r.chain == chain && !kept.iter().any(|t| t.hash.eq_ignore_ascii_case(&r.hash));
    kept.iter().any(|t| t.went_to(instance)) || sent.iter().filter(new).any(|r| r.went_to(instance))
}
