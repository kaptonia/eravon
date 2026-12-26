use std::path::{Path, PathBuf};

use crate::lang::{Lang, Tongue};

fn place(home: &str) -> PathBuf {
    Path::new(home).join("phone-language")
}

pub fn chosen(home: &str, base: Option<Lang>) -> Option<Tongue> {
    let kept = std::fs::read_to_string(place(home)).ok().and_then(|t| Tongue::of(t.trim()));
    base.map(|l| kept.filter(|t| t.base() == l).unwrap_or_else(|| l.into()))
}

pub fn keep(home: &str, t: Tongue) -> Result<(), String> {
    eravon_glue::landing::put(&place(home), t.as_str().as_bytes()).map_err(|e| format!("{} {}", e.code(), e.subject()))
}
