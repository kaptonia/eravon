use crate::session::Session;
use crate::vault::role_of;
use crate::vfault::{Fault, R};
use crate::{chains, keybox, records, store};
use eravon_store::vault::Seat;

pub const PAIRING: &str = "agent-pair";
pub const UNREAD: &str = "agents-unread";

pub fn empty(data: &str, passcode: &str) -> R<()> {
    eravon_store::atomic::mkdirs(data)?;
    records::bind(data)?;
    keybox::set_pin(passcode)?;
    Ok(())
}

pub fn pairing(data: &str) -> R<Option<Vec<u8>>> {
    records::bind(data)?;
    Ok(keybox::get(PAIRING)?)
}

pub fn keep_pairing(data: &str, bytes: &[u8]) -> R<()> {
    records::bind(data)?;
    Ok(keybox::put(PAIRING, bytes)?)
}

pub fn unread(data: &str) -> R<Option<(String, Vec<u64>)>> {
    records::bind(data)?;
    let Some(b) = keybox::get(UNREAD)? else { return Ok(None) };
    let text = String::from_utf8(b).unwrap_or_default();
    Ok(text.split_once(' ').map(|(main, all)| (main.to_string(), all.split(',').filter_map(|c| c.parse().ok()).collect::<Vec<u64>>())).filter(|(_, all)| !all.is_empty()))
}

pub fn keep_unread(data: &str, main: &str, all: &[u64]) -> R<()> {
    records::bind(data)?;
    if all.is_empty() && keybox::get(UNREAD)?.is_none() {
        return Ok(());
    }
    let all: Vec<String> = all.iter().map(u64::to_string).collect();
    Ok(keybox::put(UNREAD, format!("{main} {}", all.join(",")).as_bytes())?)
}

pub fn add(s: &Session, seat: Seat, label: &str, key: [u8; 32]) -> R<String> {
    let address = add_beside(s, seat, label, key)?;
    crate::accounts::adopt(s.data(), seat, &address)?;
    Ok(address)
}

pub fn add_beside(_s: &Session, seat: Seat, label: &str, key: [u8; 32]) -> R<String> {
    let secret = crate::key::Secret::take(key).ok_or_else(|| Fault::KeyFileBroken(String::new()))?;
    let address = secret.address().map(|a| a.hex()).ok_or_else(|| Fault::KeyFileBroken(String::new()))?;
    crate::accounts::file(label, false, |reg, checked| crate::identity::add_existing(reg, &secret, role_of(seat), false, checked))?;
    Ok(address)
}

pub fn lay_chains(data: &str, address: &str, all: &[u64]) -> R<Vec<(u64, usize)>> {
    store::change_home(data, address, |s| {
        let has_own = |s: &crate::settings::Settings| s.chains.iter().any(|c| all.contains(&c.chain_id));
        if !has_own(s) {
            chains::none(s);
        }
        for c in all {
            if s.chain(*c).is_none() {
                let row = eravon_literals::constants::network_of(*c).map_or_else(|| chains::custom(*c, 0), |n| chains::factory(&n));
                chains::put(s, row, chains::Measured::default());
            }
        }
        let more: Vec<u64> = s.chains.iter().map(|c| c.chain_id).filter(|c| !all.contains(c)).collect();
        more.into_iter().for_each(|c| chains::remove(s, c));
        chains::fill_log_indexes(s);
    })
    .map_err(Fault::from)?;
    let now = store::home_settings(data, address).map_err(Fault::from)?.unwrap_or_default();
    Ok(all.iter().map(|c| (*c, now.chain(*c).map_or(0, |r| r.nodes.len()))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIN: &str = "48261537";

    #[test]
    fn a_box_with_no_identity_keeps_a_pairing_and_then_one_key_that_has_no_words() {
        let data = crate::testing::fresh();
        empty(&data, PIN).expect("a box with nobody in it");
        keep_pairing(&data, b"half").expect("kept");
        crate::vault::lock_now();
        let mut s = Session::locked(&data);
        s.unlock(PIN).expect("opens");
        assert!(s.vault().expect("reads").identities.is_empty());
        assert_eq!(pairing(&data).expect("reads").as_deref(), Some(&b"half"[..]), "victim: one whose agent's computer stopped between the two steps");
        let key = [0x11; 32];
        let a = add(&s, Seat::Buyer, "Grok Bot", key).expect("taken");
        crate::onboard::seat(&data, Seat::Buyer, &a, chains::Ground::On(8453), 900).expect("a seat");
        let laid = lay_chains(&data, &a, &[10, 8453]).expect("laid");
        assert!(laid.iter().all(|(_, n)| *n > 0) && laid.len() == 2, "{laid:?}");
        drop(s);
        let mut s = Session::locked(&data);
        s.unlock(PIN).expect("opens again");
        let v = s.vault().expect("reads");
        assert_eq!(v.identities.iter().map(|i| (i.address.clone(), i.seat)).collect::<Vec<_>>(), vec![(a.clone(), Seat::Buyer)]);
        assert_eq!(s.key_for(&a).expect("signs"), key);
        let h = store::home_settings(&data, &a).expect("reads").expect("a table");
        assert_eq!(chains::trade_chains(&h).into_iter().collect::<std::collections::BTreeSet<_>>(), [10, 8453].into(), "the networks the person chose and no other");
        assert!(s.phrase_for(&a).is_err(), "there are no words to give away");
    }
}
