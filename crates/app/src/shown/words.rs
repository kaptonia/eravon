use super::{Amount, Mark, Seen};
use crate::lang::{fill1, t, Key};

pub use crate::house::notice::applied::{appearance_label, cli_anchor_label, id_name, id_seat_key};
pub use crate::house::shown::figure::size_say;

pub fn id_seat_row_key(r: crate::roles::Role) -> Key {
    match r {
        crate::roles::Role::Author => Key::IdSeatRowAuthor,
        crate::roles::Role::Grantee => Key::IdSeatRowGrantee,
    }
}

pub fn id_kind_key(k: crate::identity::Kind) -> Key {
    match k {
        crate::identity::Kind::Words => Key::IdKindWords,
        crate::identity::Kind::Existing => Key::IdKindExisting,
    }
}

pub fn zone_label(z: crate::when::Zone) -> &'static str {
    match z {
        crate::when::Zone::Utc => t(Key::ZoneUtc),
        crate::when::Zone::System => t(Key::ZoneSystem),
    }
}

pub fn held_amount(wei: u128, say: impl Fn(&str) -> String) -> Amount {
    let tip = crate::house::coin::figure_tip(crate::lang::lang(), &wei.to_string(), Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)));
    Amount::new(say(&tip.shown), say(&tip.whole))
}

pub fn no_amount(words: impl Into<String>) -> Amount {
    let w = words.into();
    Amount::new(w.clone(), w)
}

pub fn stage_words(k: crate::task::Kind) -> &'static [Key] {
    use crate::task::Kind;
    match k {
        Kind::Backup => &[Key::BackupStageCollect, Key::BackupCipher, Key::SetPen, Key::BackupStageVerify],
        _ => &[],
    }
}

pub fn still_needs(items: &[(bool, Key)]) -> String {
    let need: Vec<&str> = items.iter().filter(|(missing, _)| *missing).map(|(_, k)| t(*k)).collect();
    if need.is_empty() {
        String::new()
    } else {
        fill1(Key::GoodsPublishMissing, &need.join(t(Key::ListJoin)))
    }
}

pub fn with_unit(amount: &str, unit: Option<&str>) -> String {
    match unit {
        Some(unit) => format!("{amount} {unit}"),
        None => amount.to_string(),
    }
}

impl Seen<'_> {
    pub fn gas_words(&self, chain: Option<u64>, amount: &str) -> String {
        with_unit(amount, self.own_gas_unit(chain))
    }

    pub fn chain_gas_said(&self, chain: u64, payer: &crate::key::Address) -> (Mark, Amount) {
        let held = |w: u128| (if w > 0 { Mark::Ok } else { Mark::Warn }, held_amount(w, |x| self.gas_words(Some(chain), x)));
        match self.shell.chain_gas.of(chain, payer) {
            Some(crate::chainpages::Gas::Held(w)) => held(*w),
            Some(crate::chainpages::Gas::Failed(why)) => (Mark::Bad, no_amount(fill1(Key::SetReadFailedNow, why.spoken()))),
            None => (Mark::Todo, no_amount(t(Key::SetNotRead))),
        }
    }

    pub fn own_gas_unit(&self, chain: Option<u64>) -> Option<&'static str> {
        match chain {
            Some(c) => eravon_literals::constants::native_of(c),
            None => Some(eravon_literals::constants::NATIVE_SYMBOL),
        }
    }
}

#[cfg(test)]
mod names {
    use super::*;
    use crate::house::notice::applied::id_name_of;

    #[test]
    fn an_unnamed_identity_is_said_by_its_address_cut_short() {
        let (a, b) = (crate::key::Address([0x11; 20]), crate::key::Address([0x22; 20]));
        assert_eq!(id_name_of("bench", Some(a)), "bench");
        assert_eq!(id_name_of("  ", Some(a)), eravon_ui::card::short(&a.hex()));
        assert_ne!(id_name_of("", Some(a)), id_name_of("", Some(b)), "two unnamed identities told apart");
        assert_eq!(crate::lang::both_of(|| id_name_of("", None)), crate::lang::both_of(|| t(Key::Unnamed)));
    }
}
