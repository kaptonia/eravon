use crate::fault::{Fault, Known};

pub const fn consent_role(seat: crate::roles::Role) -> &'static str {
    match seat {
        crate::roles::Role::Author => eravon_vault::sign::CONSENT_ROLES[0],
        crate::roles::Role::Grantee => eravon_vault::sign::CONSENT_ROLES[1],
    }
}

pub(super) fn face_consent(identity: &str, seat: crate::roles::Role) -> Result<(String, &'static str), Fault> {
    let text = identity.trim();
    let hex = text.strip_prefix(eravon_glue::face::MARKER_PREFIX).unwrap_or(text);
    let root = crate::key::Address::parse(hex).filter(|_| hex.len() == 42).ok_or_else(|| Fault::known(Known::AddressShape, "root".to_string()))?;
    let empty = || Fault::known(Known::SeatUnseated, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::IdSeatEmpty).to_string()));
    let view = crate::register::view()?;
    let row = crate::identity::now_row(&view).map(|(row, _)| row).ok_or_else(empty)?;
    let acct = row.account(seat).ok_or_else(empty)?;
    let key = crate::key::load(Some(&acct))?.ok_or_else(|| Fault::known(Known::KeychainMissing, acct.clone()))?;
    if key.address() != row.current(seat) {
        return Err(Fault::known(Known::SignFailed, "the seat's key in office".to_string()));
    }
    let role = consent_role(seat);
    Ok((eravon_vault::sign::sign_consent(&key, &root.0, role)?.text(), role))
}
