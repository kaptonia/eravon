pub use eravon_buyer::deskops::{back, follow, many, said, No};

pub mod batch;
pub mod buyerpage;
pub mod autodeliver;
pub mod bundle;
pub mod restock;
pub mod cands;
pub mod candsview;
pub mod chain;
pub mod company;
pub mod consent;
pub mod complaint;
pub mod direct;
pub mod export;
pub mod home;
pub mod launch;
pub mod network;
pub mod orderlink;
pub mod orderpage;
pub mod payways;
pub mod paypage;
pub mod receipts;
pub mod relist;
pub mod reset;
pub mod seal;
pub mod settle;
pub mod terms;
pub mod tokens;
pub mod underway;
pub mod web;

pub fn write_identity(data: &str, writer: &str, now: u64, me: &str, f: impl FnOnce(&mut eravon_store::settings::Identity)) -> Result<(), No> {
    let s = eravon_vault::store::open_write(data, writer, now).map_err(No::store)?;
    eravon_vault::store::change_identity(s.data(), me, f).map_err(No::store)
}

pub fn write_global(data: &str, writer: &str, now: u64, f: impl FnOnce(&mut eravon_store::settings::Global)) -> Result<(), No> {
    let s = eravon_vault::store::open_write(data, writer, now).map_err(No::store)?;
    let mut g = eravon_vault::store::global_to_change(s.data()).map_err(No::store)?;
    let was = g.clone();
    f(&mut g);
    if g == was {
        return Ok(());
    }
    eravon_vault::store::write_global(s.data(), &g).map_err(No::store)
}
