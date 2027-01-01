use eravon_link as k3;
use eravon_literals::json::Out;
use eravon_standard as a1;
use eravon_terms as k2;

#[cfg(feature = "net")]
use eravon_store::record::Kind;
#[cfg(feature = "net")]
use eravon_store::seam::Box_;
#[cfg(feature = "net")]
use eravon_vault as h2;

#[cfg(not(feature = "net"))]
use crate::page::eravon_store::record::Kind;
#[cfg(not(feature = "net"))]
use crate::page::eravon_store::seam::Box_;
#[cfg(not(feature = "net"))]
use crate::page::{eravon_store, eravon_vault, eravon_vault as h2};

use crate::answer::hex;
use crate::fault::{Fault, R};
use crate::shared;

pub mod actions;
pub mod case;
pub mod order;
pub mod standing;

pub use actions::*;
pub use case::*;
pub use order::*;
pub use standing::*;
