use super::Seen;
use crate::keybox::PrimaryKind;
use crate::lang::{fill1, t, Key};

pub struct Gate {
    pub title: Key,
    pub say: Option<String>,
    pub locked_out: bool,
    pub empty_out: bool,
    pub by_words: bool,
    pub by_file: bool,
}

pub fn gate_said(f: &crate::fault::Fault) -> String {
    format!("{} {}", f.human(), f.next())
}

pub fn trouble_said(f: &crate::fault::Fault, locked_out: bool) -> Option<String> {
    use crate::fault::Known;
    match f.which() {
        Some(Known::PinWrong) if locked_out => None,
        Some(Known::PinWrong) => Some(fill1(Key::PinWrongLeft, f.tail())),
        Some(Known::KdfBelowFloor) => Some(gate_said(f)),
        _ => Some(f.human().to_string()),
    }
}

pub fn pin_said(why: crate::keybox::PinTrouble) -> &'static str {
    t(if why == crate::keybox::PinTrouble::Shape { Key::PinRules } else { Key::PinTooSimple })
}

impl Seen<'_> {
    pub fn gate(&self, asked_recover: bool) -> Option<Gate> {
        let state = &self.shell.vault;
        if !state.gate_up() {
            return None;
        }
        if let crate::shell::Vault::Damaged(_) = state {
            return Some(Gate { title: Key::VaultDamagedTitle, say: None, locked_out: false, empty_out: false, by_words: false, by_file: false });
        }
        let locked_out = state.is(crate::keybox::State::LockedOut);
        let recover = asked_recover || locked_out;
        let empty_out = locked_out && !self.shell.vault_recoverable;
        let (by_words, by_file) = match self.shell.primary.as_ref().map(|(_, k)| *k) {
            Some(PrimaryKind::Words) => (true, true),
            Some(PrimaryKind::KeyFile) => (false, true),
            None => (false, false),
        };
        let title = if !recover {
            Key::PinGateTitle
        } else if locked_out {
            Key::PinLockedTitle
        } else {
            Key::PinRecoverTitle
        };
        let say = (recover && (by_words || by_file)).then(|| {
            let how = t(if by_words { Key::GateByWords } else { Key::GateByFile });
            if locked_out { format!("{}{}", t(Key::GateLockedFive), how) } else { how.to_string() }
        });
        Some(Gate { title, say, locked_out, empty_out, by_words, by_file })
    }
}
