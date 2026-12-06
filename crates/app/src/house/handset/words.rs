use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::house::i18n::{Key, Lang};

fn table() -> &'static BTreeMap<String, Key> {
    static T: OnceLock<BTreeMap<String, Key>> = OnceLock::new();
    T.get_or_init(|| Key::ALL.iter().map(|k| (format!("{k:?}"), *k)).collect())
}

pub fn names() -> Vec<String> {
    Key::ALL.iter().map(|k| format!("{k:?}")).collect()
}

pub fn key_of(name: &str) -> Option<Key> {
    table().get(name).copied()
}

pub fn word(lang: Lang, name: &str) -> (String, bool) {
    match key_of(name) {
        Some(k) => crate::house::i18n::get(lang, k),
        None => (format!("⟦{name}⟧"), false),
    }
}

pub fn named(lang: Lang, name: &str) -> String {
    crate::house::i18n::get_named(lang, name).0
}

pub fn qr_modules(text: &str) -> Vec<Vec<bool>> {
    crate::house::shown::figure::qr(text).map(|c| c.modules).unwrap_or_default()
}
