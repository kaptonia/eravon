#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Terms(eravon_terms::token::Fault),
    Link(eravon_link::token::Fault),
    Standard(eravon_standard_abi::fault::Fault),
    State(String),
}

impl Fault {
    pub fn name(&self) -> String {
        match self {
            Fault::Terms(f) => f.token.name().to_string(),
            Fault::Link(f) => f.token.name().to_string(),
            Fault::Standard(f) => f.name(),
            Fault::State(_) => "E_V_STATE".to_string(),
        }
    }

    pub fn detail(&self) -> String {
        let nth = |i: Option<usize>| i.map(|i| format!("第 {i} 位")).unwrap_or_default();
        match self {
            Fault::Terms(f) => nth(f.index),
            Fault::Link(f) => nth(f.index),
            Fault::Standard(f) => f.detail(),
            Fault::State(s) => s.clone(),
        }
    }
}

impl From<eravon_terms::token::Fault> for Fault {
    fn from(f: eravon_terms::token::Fault) -> Fault {
        Fault::Terms(f)
    }
}

impl From<eravon_link::token::Fault> for Fault {
    fn from(f: eravon_link::token::Fault) -> Fault {
        Fault::Link(f)
    }
}

impl From<eravon_standard_abi::fault::Fault> for Fault {
    fn from(f: eravon_standard_abi::fault::Fault) -> Fault {
        Fault::Standard(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Path(String),
    Address(String),
}

impl Refused {
    pub fn name(&self) -> &'static str {
        match self {
            Refused::Path(_) => "E_VAULT_PATH",
            Refused::Address(_) => "E_VAULT_ADDRESS",
        }
    }

    pub fn detail(&self) -> &str {
        match self {
            Refused::Path(s) | Refused::Address(s) => s,
        }
    }
}
