use std::collections::BTreeMap;

pub type Change = (String, Option<Vec<u8>>);

#[derive(Debug, Default)]
pub struct Shelf(BTreeMap<String, Vec<u8>>);

impl Shelf {
    pub fn new(kept: impl IntoIterator<Item = (String, Vec<u8>)>) -> Shelf {
        Shelf(kept.into_iter().collect())
    }

    pub fn get(&self, key: &str) -> Option<&[u8]> {
        self.0.get(key).map(Vec::as_slice)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub fn under<'a>(&'a self, head: &'a str) -> impl Iterator<Item = &'a str> {
        self.keys().filter_map(move |k| k.strip_prefix(head))
    }

    pub fn stored(&mut self, changes: Vec<Change>) {
        for (k, b) in changes {
            match b {
                Some(b) => self.0.insert(k, b),
                None => self.0.remove(&k),
            };
        }
    }
}
