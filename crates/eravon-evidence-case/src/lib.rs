#![forbid(unsafe_code)]

pub mod seal;
pub mod sheet;

pub type Why = (String, String);

fn why(name: &str, detail: impl Into<String>) -> Why {
    (name.to_string(), detail.into())
}
