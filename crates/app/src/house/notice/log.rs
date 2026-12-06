use super::{applied, landed, Notice};
use crate::action::Applied;
use crate::shell::Shell;
use eravon_literals::json::Out;

#[derive(Default)]
pub struct Notices {
    asked: Vec<crate::task::Kind>,
    faults_told: usize,
    toast_fed: Option<(String, String, u64)>,
    home_seen: String,
    log: Vec<Notice>,
}

impl Notices {
    fn claim(&mut self, k: crate::task::Kind) -> bool {
        match self.asked.iter().position(|x| *x == k) {
            Some(i) => {
                self.asked.remove(i);
                true
            }
            None => false,
        }
    }

    pub fn out(&self) -> Out {
        Out::A(self.log.iter().map(Notice::out).collect())
    }

    pub fn push(&mut self, n: Notice) {
        self.log.push(n);
    }

    pub fn drain(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.log)
    }
}

fn with(sh: &mut Shell, f: impl FnOnce(&mut Notices, &mut Shell)) {
    let mut n = std::mem::take(&mut sh.desk.notices);
    f(&mut n, sh);
    sh.desk.notices = n;
}

pub fn applied(sh: &mut Shell, a: &Applied) {
    applied_named(sh, a, None);
}

pub fn applied_named(sh: &mut Shell, a: &Applied, deleting: Option<String>) {
    with(sh, |n, sh| {
        if let Applied::Started(k) = a {
            n.asked.push(*k);
        }
        let label = sh.new_label.clone().unwrap_or_default();
        if let Some(x) = applied::of_applied(sh, a, applied::Typed { new_label: &label, deleting, home_seen: &mut n.home_seen }) {
            n.log.push(x);
        }
    });
}

pub fn landed(sh: &mut Shell, outs: &[crate::task::Outcome]) {
    use crate::landing::{goes_back, Back};
    with(sh, |n, _| {
        for o in outs.iter().filter(|o| !goes_back(o.kind, Back::Said)) {
            if !n.claim(o.kind) || o.renoded || landed::quiet(o) {
                continue;
            }
            if let Some(x) = landed::of_landed(o) {
                n.log.push(x);
            }
        }
    });
}

pub fn refused(sh: &mut Shell, before: &[crate::house::shell::Toast], e: &str) {
    if let Some(t) = super::step_fallback(before, &sh.desk.sh.toasts, e) {
        let lang = crate::lang::lang();
        with(sh, |n, _| n.log.push(super::of_toast(lang, &t)));
    }
}

pub fn turn(sh: &mut Shell) {
    let lang = crate::lang::lang();
    with(sh, |n, sh| {
        let said = super::faults(sh, &mut n.faults_told, &|_| false);
        n.log.extend(said);
        match super::toast_key(&sh.desk.sh) {
            None => n.toast_fed = None,
            Some(key) if n.toast_fed.as_ref() != Some(&key) => {
                if let Some(t) = sh.desk.sh.toasts.first() {
                    n.log.push(super::of_toast(lang, t));
                }
                n.toast_fed = Some(key);
            }
            Some(_) => {}
        }
    });
}
