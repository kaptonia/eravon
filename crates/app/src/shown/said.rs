use crate::fault::Fault;
use crate::lang::{fill2, t, Key};
use crate::task::Done;

pub use crate::house::notice::applied::cli_expiry_said;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Note,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    UpdateFetch,
    UpdateOpen,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub voice: Voice,
    pub keys: Vec<(String, Press)>,
}

impl Line {
    pub fn plain(text: impl Into<String>, voice: Voice) -> Line {
        Line { text: text.into(), voice, keys: Vec::new() }
    }
}

pub enum Synced {
    Fault(Fault),
    Line(Line),
}

pub fn synced(results: Vec<Result<Done, Fault>>) -> (Synced, bool) {
    match results.into_iter().filter_map(Result::err).last() {
        Some(f) => (Synced::Fault(f), false),
        None => (Synced::Line(Line::plain("", Voice::Note)), true),
    }
}

pub fn update_notice(say: crate::update::Say) -> Line {
    use crate::update::{shown, Say};
    let name = t(Key::AppName);
    let (text, word, press) = match say {
        Say::CanUpdate(v) => (fill2(Key::UpdateToastCan, name, &shown(v)), Key::UpdateFetchGo, Press::UpdateFetch),
        Say::Ready(v) => (fill2(Key::UpdateToastReady, name, &shown(v)), Key::UpdateInstall, Press::UpdateOpen),
        Say::Summed(v) => (fill2(Key::UpdateToastSummed, name, &shown(v)), Key::UpdateInstall, Press::UpdateOpen),
    };
    Line { keys: vec![(t(word).to_string(), press)], ..Line::plain(text, Voice::Note) }
}
