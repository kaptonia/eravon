#![forbid(unsafe_code)]

pub mod agree;
pub mod batch;
pub mod behind;
pub mod checked;
pub mod fingerprint;
pub mod node;
pub mod sent;

pub use eravon_chain::trouble::{node_said, said, Code, Trouble, Why};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Note {
    Stage(u8),
    Balance,
}

pub trait Facts {
    fn known(&self) -> eravon_chain::scan::Known;
    fn known_single(&self) -> eravon_chain::scan::Known {
        self.known()
    }
    fn add(&self, runs: &[(Vec<u64>, eravon_chain::scan::Sightings)], thin: &[u64]);
}

type Added = (Vec<(Vec<u64>, eravon_chain::scan::Sightings)>, Vec<u64>);

pub struct Collected {
    known: eravon_chain::scan::Known,
    single: eravon_chain::scan::Known,
    added: std::sync::Mutex<Vec<Added>>,
}

impl Collected {
    pub fn of(f: &dyn Facts) -> Collected {
        Collected { known: f.known(), single: f.known_single(), added: std::sync::Mutex::new(Vec::new()) }
    }

    pub fn replay(&self, f: &dyn Facts) {
        let added = std::mem::take(&mut *self.added.lock().unwrap_or_else(|e| e.into_inner()));
        for (runs, thin) in added {
            f.add(&runs, &thin);
        }
    }
}

impl Facts for Collected {
    fn known(&self) -> eravon_chain::scan::Known {
        self.known.clone()
    }
    fn known_single(&self) -> eravon_chain::scan::Known {
        self.single.clone()
    }
    fn add(&self, runs: &[(Vec<u64>, eravon_chain::scan::Sightings)], thin: &[u64]) {
        self.added.lock().unwrap_or_else(|e| e.into_inner()).push((runs.to_vec(), thin.to_vec()));
    }
}

pub struct Bare;

impl Facts for Bare {
    fn known(&self) -> eravon_chain::scan::Known {
        eravon_chain::scan::Known::default()
    }
    fn add(&self, _runs: &[(Vec<u64>, eravon_chain::scan::Sightings)], _thin: &[u64]) {}
}
