use eravon_order_form::derive;

use crate::vfault::R;

pub use derive::{ROLE_BUYER, ROLE_SELLER};

pub fn path_of(role: &str, i: u32) -> R<String> {
    Ok(derive::path_of(role, i)?)
}

pub fn at(seed: &[u8], path: &str) -> R<[u8; 32]> {
    derive::guard(path)?;
    crate::mark::mark(crate::mark::FEATURE);
    Ok(derive::at(seed, path)?)
}

pub fn address(key: &[u8; 32]) -> R<String> {
    Ok(derive::address(key)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eravon_galeed as k1;

    const PHRASE: &str = "test test test test test test test test test test test junk";

    fn seed() -> [u8; 64] {
        k1::words::seed(PHRASE, "").expect("参照助记词读得出种子")
    }

    #[test]
    fn the_table_lands_on_the_addresses_the_family_reference_pins() {
        let s = seed();
        let one = |role: &str, i: u32| {
            let p = path_of(role, i).unwrap();
            address(&at(&s, &p).unwrap()).unwrap()
        };
        assert_eq!(one(ROLE_SELLER, 0), "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46", "卖家信誉钥");
        assert_eq!(one(ROLE_BUYER, 0), "0x60526c65a346c9218f9b8bd124444f826f792780", "买家钥");
    }

    #[test]
    fn the_two_foreign_slots_are_refused_by_name() {
        let s = seed();
        let e = at(&s, "m/44'/60'/0'/0/0").unwrap_err();
        assert_eq!(e.name(), "E_VAULT_PATH");
        assert!(at(&s, "m/44'/60'/1'/0/0").is_err());
        assert!(at(&s, "m/44'/60'/1'/0/1").is_err());
        assert!(at(&s, "m/44'/60'/2'/0/0").is_ok());
    }

    #[test]
    fn the_paths_come_from_the_register_not_from_here() {
        assert_eq!(path_of(ROLE_SELLER, 0).unwrap(), "m/44'/60'/2'/0/0");
        assert_eq!(path_of(ROLE_BUYER, 0).unwrap(), "m/44'/60'/2'/1/0");
        assert!(path_of("buyer-case", 3).is_err(), "表上没有逐案钥那一行");
        assert!(path_of("judge", 0).is_err(), "表上没有的角色即拒");
    }
}
