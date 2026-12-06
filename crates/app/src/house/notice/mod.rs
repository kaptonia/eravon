pub mod applied;
pub mod landed;
pub mod log;

use crate::house::seller::Tone;
use crate::house::shell::Toast;
use eravon_literals::json::Out;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub head: String,
    pub next: String,
    pub detail: String,
    pub tone: Tone,
    pub copy: Option<(String, String)>,
}

impl Notice {
    pub fn note(head: String) -> Notice {
        Notice { head, next: String::new(), detail: String::new(), tone: Tone::Note, copy: None }
    }

    pub fn bad(head: String) -> Notice {
        Notice { head, next: String::new(), detail: String::new(), tone: Tone::Bad, copy: None }
    }

    pub fn out(&self) -> Out {
        Out::O(vec![
            ("copy", self.copy.as_ref().map_or(Out::Null, |(label, value)| Out::O(vec![("label", Out::S(label.clone())), ("value", Out::S(value.clone()))]))),
            ("detail", Out::S(self.detail.clone())),
            ("head", Out::S(self.head.clone())),
            ("next", Out::S(self.next.clone())),
            ("tone", Out::S(self.tone.word().to_string())),
        ])
    }
}

pub fn of_fault(sh: &crate::shell::Shell, f: &crate::fault::Fault) -> Notice {
    use crate::fault::Known;
    let mut next = f.next().to_string();
    if f.which() == Some(Known::Locked) && sh.vault.absent() {
        next = crate::lang::t(crate::lang::Key::FaultNextNoPinYet).to_string();
    }
    let copy = if f.which() == Some(Known::InsufficientFunds) { sh.anchor.map(|a| (crate::lang::t(crate::lang::Key::IdDoCopy).to_string(), a.hex())) } else { None };
    Notice { head: f.human().to_string(), next, detail: f.shown(), tone: Tone::Bad, copy }
}

pub fn faults(sh: &crate::shell::Shell, told: &mut usize, skip: &dyn Fn(&crate::fault::Fault) -> bool) -> Vec<Notice> {
    use crate::fault::Known;
    let n = sh.faults.len();
    if *told > n {
        *told = n;
    }
    let shut = sh.vault.gate_up();
    let mut out = Vec::new();
    for f in &sh.faults[*told..n] {
        let locked = f.which() == Some(Known::Locked);
        let pin = matches!(f.which(), Some(Known::PinWrong));
        if (shut && (locked || pin)) || skip(f) {
            continue;
        }
        out.push(of_fault(sh, f));
    }
    *told = n;
    out
}

pub fn toast_key(sh: &crate::house::shell::Shell) -> Option<(String, String, u64)> {
    sh.toasts.first().map(|t| (t.head.clone(), t.next.clone(), sh.toast_bumps))
}

pub fn of_toast(lang: crate::lang::Lang, t: &Toast) -> Notice {
    use crate::house::shown::said::split_raw;
    let tone = match t.tone {
        Tone::Bad => Tone::Bad,
        Tone::Ok | Tone::Note => Tone::Note,
    };
    let refusal = match (&t.tone, t.detail.as_deref()) {
        (Tone::Bad, Some(name)) if !name.is_empty() && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') => Some(name),
        _ => None,
    };
    let t_head = match refusal {
        Some(name) => crate::house::refusal::line(lang, name, &t.head),
        None => crate::house::i18n::library(lang, &t.head),
    };
    let t_next = crate::house::i18n::library(lang, &t.next);
    let (head, raw_h) = split_raw(&t_head);
    let (next, raw_n) = split_raw(&t_next);
    let mut detail = match refusal {
        Some(name) if t_head != t.head && !t.head.is_empty() => format!("{name} · {}", t.head),
        _ => t.detail.as_deref().map(|d| crate::house::i18n::library(lang, d)).unwrap_or_default(),
    };
    for r in raw_h.iter().chain(&raw_n) {
        if !detail.is_empty() {
            detail.push_str(" · ");
        }
        detail.push_str(r);
    }
    let head = if head.is_empty() { t_head } else { head };
    Notice { head, next, detail, tone, copy: None }
}

pub fn step_fallback(before: &[Toast], now: &[Toast], e: &str) -> Option<Toast> {
    (now == before && !before.iter().any(|t| t.head == e)).then(|| Toast { tone: Tone::Bad, head: e.to_string(), next: String::new(), detail: None })
}

pub fn moved() -> Option<Notice> {
    crate::home::moved_unsaid().map(|was| Notice::note(crate::lang::fill1(crate::lang::Key::MachineMovedFrom, &was.display().to_string())))
}

#[cfg(test)]
mod tests {
    use crate::house::seller::Tone;
    use crate::house::shell::Toast;

    fn toast(tone: Tone, head: &str, detail: Option<&str>) -> Toast {
        Toast { tone, head: head.into(), next: String::new(), detail: detail.map(str::to_string) }
    }

    #[test]
    fn a_step_refused_with_nothing_said_gets_its_words_said_once() {
        let was = vec![toast(Tone::Note, "已保存", None)];
        let got = super::step_fallback(&was, &was, "E_V_DOWN · 下层拒了").expect("nothing said: said now");
        assert_eq!((got.tone, got.head.as_str()), (Tone::Bad, "E_V_DOWN · 下层拒了"));
        assert_eq!(super::step_fallback(&was, &[toast(Tone::Bad, "x", None)], "e"), None, "the step said something itself");
        assert_eq!(super::step_fallback(&[toast(Tone::Bad, "e", None)], &[toast(Tone::Bad, "e", None)], "e"), None, "already said");
    }

    #[test]
    fn a_house_toast_reads_in_the_language_with_its_raw_words_moved_to_the_detail() {
        let lang = crate::lang::Lang::Zh;
        let n = super::of_toast(lang, &toast(Tone::Ok, "已导出提案 · /tmp/x/p.json", None));
        assert_eq!((n.head.as_str(), n.tone), ("已导出提案", Tone::Note));
        assert_eq!(n.detail, "/tmp/x/p.json");
        let n = super::of_toast(lang, &toast(Tone::Bad, "下层拒了", Some("E_V_DOWN")));
        assert_eq!(n.tone, Tone::Bad);
        assert_eq!(n.head, crate::house::refusal::line(lang, "E_V_DOWN", "下层拒了"));
    }
}
