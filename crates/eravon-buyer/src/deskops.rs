pub mod ask;
pub mod back;
#[cfg(not(feature = "net"))]
#[path = "../../eravon-cli/src/deskops/batch.rs"]
pub mod batch;
pub mod buyerpage;
pub mod consent;
pub mod follow;
#[cfg(not(feature = "net"))]
#[path = "../../eravon-cli/src/deskops/launch.rs"]
pub mod launch;
pub mod many;
pub mod paypage;
pub mod said;
pub mod settle;
pub mod underway;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct No {
    pub name: String,
    pub facts: Vec<String>,
}

impl No {
    pub fn new(name: &str, facts: Vec<String>) -> No {
        No { name: name.to_string(), facts }
    }

    #[cfg(feature = "net")]
    pub fn store(e: eravon_store::fault::Fault) -> No {
        No { name: e.name().to_string(), facts: vec![e.detail()] }
    }

    pub fn detail(&self) -> String {
        self.facts.join(" · ")
    }

    pub fn fault(&self) -> crate::fault::Fault {
        crate::fault::Fault::Down { layer: "desk", token: self.name.clone(), why: self.detail() }
    }
}

impl From<No> for crate::fault::Fault {
    fn from(n: No) -> crate::fault::Fault {
        n.fault()
    }
}
