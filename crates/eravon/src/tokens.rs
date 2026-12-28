pub use zikaron_core::tokens::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Domain {
    Entry,
    Adoption,
}

impl Domain {
    pub fn as_str(self) -> &'static str {
        match self {
            Domain::Entry => "eravon/1",
            Domain::Adoption => "eravon/1-adoption",
        }
    }
}

pub const SPEC: &str = "eravon/1";
