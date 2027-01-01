use eravon_evidence as k6;

use crate::{why, Why};

pub type Pick = k6::recipients::Pick;
pub type Refused = k6::recipients::Refused;

pub const E_SEAL_SEATS: &str = "E_EVIDENCE_SEATS";
pub const E_SEAL_RECIPIENT: &str = "E_EVIDENCE_NO_RECIPIENT";
pub const E_SEAL_CHANGED: &str = "E_EVIDENCE_CHANGED";

pub const MANIFEST_NAME: &str = "manifest.json";
pub const MANIFEST_MEDIA: &str = "application/json";
pub const SEALED_SUFFIX: &str = ".age";

pub fn pick_of_input(bytes: &[u8]) -> Pick {
    match eravon_galeed::canon::read(bytes) {
        Ok(input) => k6::recipients::pick(&input),
        Err(_) => Pick::Unread,
    }
}


pub fn seal_one(to: &k6::recipients::Binding, name: &str, media_type: &str, b: &[u8]) -> Result<Vec<u8>, Why> {
    match k6::recipients::seal(to, name, media_type, b) {
        Ok(s) => Ok(s.ciphertext),
        Err(k6::recipients::Unsealed::Recipient(r)) => Err(unusable(r)),
        Err(k6::recipients::Unsealed::Listing(u)) => Err(why(E_SEAL_CHANGED, format!("{name} 列不进清单({})", u.name()))),
    }
}


fn unusable(r: Refused) -> Why {
    why(E_SEAL_RECIPIENT, format!("判官的收件钥不能用({}):不导出,也不发明文", r.name()))
}

pub fn recipient(seats: &[Pick]) -> Result<k6::recipients::Binding, Why> {
    match seats {
        [Pick::One(b)] => match usable(&seats[0]) {
            Some(Err(r)) => Err(unusable(r)),
            _ => Ok(b.clone()),
        },
        [] => Err(why(E_SEAL_RECIPIENT, "这一案还没有在席的判官:没有收件钥")),
        [Pick::Candidates { list, .. }] => on_candidates(list, &seats[0]),
        [_] => Err(why(E_SEAL_RECIPIENT, format!("判官的收件钥挑不出唯一一把({}):不导出,也不发明文", said(&seats[0])))),
        _ => Err(why(E_SEAL_SEATS, format!("这一案在席的判官有 {} 位:本端只封给一把收件钥,不逐个另封、不发明文", seats.len()))),
    }
}

fn on_candidates(_list: &[k6::recipients::Binding], p: &Pick) -> Result<k6::recipients::Binding, Why> {
    Err(why(E_SEAL_RECIPIENT, format!("判官的收件钥挑不出唯一一把({}):不导出,也不发明文", said(p))))
}


pub fn usable(p: &Pick) -> Option<Result<(), Refused>> {
    match p {
        Pick::One(b) => Some(recipient_usable(b)),
        _ => None,
    }
}

fn recipient_usable(b: &k6::recipients::Binding) -> Result<(), Refused> {
    k6::recipients::usable(b.recipient())
}



pub fn sealing_why(got: &Result<Pick, Why>) -> Option<(&'static str, String)> {
    use eravon_casepost::outbox as ob;
    match got {
        Err((n, _)) => Some((
            match n.as_str() {
                "E_CANDS_NO_DOCUMENT" | "E_CANDS_SUCCEEDED" | "E_CANDS_RETIRED" => ob::WHY_JUDGE_NO_DOCUMENT,
                _ => ob::WHY_JUDGE_LEDGER_UNREAD,
            },
            n.clone(),
        )),
        Ok(Pick::Unread) => Some((ob::WHY_JUDGE_LEDGER_UNREAD, E_SEAL_RECIPIENT.to_string())),
        Ok(Pick::None) => Some((ob::WHY_NO_RECEIVE_KEY, E_SEAL_RECIPIENT.to_string())),
        Ok(Pick::Candidates { .. }) => Some((ob::WHY_JUDGE_LEDGER_HOLES, E_SEAL_RECIPIENT.to_string())),
        Ok(p @ Pick::One(_)) => match usable(p) {
            Some(Err(_)) => Some((ob::WHY_JUDGE_KEY_UNUSABLE, E_SEAL_RECIPIENT.to_string())),
            _ => None,
        },
    }
}

pub fn seal_for(manifest: &[u8], files: &[eravon_casepost::outbox::File], got: Result<Pick, Why>) -> eravon_casepost::outbox::Sealed {
    if let Some((why, name)) = sealing_why(&got) {
        return eravon_casepost::outbox::Sealed::No { why, name };
    }
    let Ok(p) = got else { return eravon_casepost::outbox::Sealed::NotYet };
    match seal_bytes(manifest, files, &[p]) {
        Ok(parts) => eravon_casepost::outbox::Sealed::Parts(parts),
        Err((n, _)) => eravon_casepost::outbox::Sealed::No { why: eravon_casepost::outbox::WHY_JUDGE_KEY_UNUSABLE, name: n },
    }
}

pub fn said(p: &Pick) -> String {
    match p {
        Pick::One(b) => format!("{} · {}", Pick::ONE, b.recipient()),
        Pick::Candidates { reason, list, .. } => format!("{} · {} · {} 把", Pick::CANDIDATES, reason.name(), list.len()),
        Pick::None => Pick::NONE.to_string(),
        Pick::Unread => Pick::UNREAD.to_string(),
    }
}

pub fn seal_bytes(manifest: &[u8], files: &[(String, String, Vec<u8>)], seats: &[Pick]) -> Result<Vec<(String, Vec<u8>)>, Why> {
    let to = recipient(seats)?;
    let mut out = Vec::new();
    for (name, media, b) in files {
        out.push((format!("{name}{SEALED_SUFFIX}"), seal_one(&to, name, media, b)?));
    }
    out.push((format!("{MANIFEST_NAME}{SEALED_SUFFIX}"), seal_one(&to, MANIFEST_NAME, MANIFEST_MEDIA, manifest)?));
    Ok(out)
}
