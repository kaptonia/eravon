pub mod gate;
pub mod home;
pub mod said;
pub mod settings;
pub mod wizard;
pub mod words;

pub use eravon_ui::fonts;
pub use eravon_ui::kv::Val;
pub use eravon_ui::layer::Amount;
pub use eravon_ui::mark::Mark;
pub use eravon_ui::width;

#[derive(Clone, Copy)]
pub struct Seen<'a> {
    pub shell: &'a crate::shell::Shell,
}

pub fn seen(shell: &crate::shell::Shell) -> Seen<'_> {
    Seen { shell }
}
