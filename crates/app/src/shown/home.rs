use super::words::{id_kind_key, id_name};
use super::Seen;
use crate::lang::{t, Key};

impl Seen<'_> {
    pub fn me(&self) -> (String, String) {
        let row = self.shell.identities.as_ref().and_then(|r| r.now().map(|(x, _)| x));
        match row {
            Some(r) => (id_name(r), t(id_kind_key(r.kind())).to_string()),
            None => (t(Key::Unnamed).to_string(), t(Key::IdNone).to_string()),
        }
    }
}
