#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Inline,
    File,
    Identity,
    Factory,
}

impl Source {
    pub const fn word(self) -> &'static str {
        match self {
            Source::Inline => "inline",
            Source::File => "file",
            Source::Identity => "identity",
            Source::Factory => "factory",
        }
    }
}
