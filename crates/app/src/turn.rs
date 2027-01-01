use crate::shell::Shell;
use crate::task::{Done, Kind, Outcome};

#[derive(Default)]
pub struct Beat {
    pub pen_look: bool,
    pub syncing: Vec<Kind>,
    pub sync_said: Vec<Result<Done, crate::fault::Fault>>,
    pub synced_at: Option<f64>,
}

pub fn landed(shell: &mut Shell, now: f64) -> Vec<Outcome> {
    shell.drain_at(now)
}

pub fn update_due(shell: &mut Shell) -> bool {
    shell.keep_small_line();
    let wall = crate::when::wall_secs();
    let busy = shell.tasks.in_flight(Kind::UpdateCheck) || shell.tasks.in_flight(Kind::UpdateFetch);
    let check_on = shell.machine.update_check;
    let unlocked = shell.unlocked();
    shell.update.due(check_on, unlocked, busy, wall)
}

pub fn update_wake(shell: &Shell) -> Option<f64> {
    if matches!(shell.update.phase, crate::update::Phase::Fetching(_)) {
        Some(0.25)
    } else if shell.update.auto && shell.machine.update_check {
        let left = shell.update.checked_at.map_or(crate::update::EVERY, |at| at.saturating_add(crate::update::EVERY).saturating_sub(crate::when::wall_secs()));
        Some(left.clamp(60, 3_600) as f64)
    } else {
        None
    }
}

pub fn locks_in(shell: &Shell, last_input: f64, now: f64) -> Option<f64> {
    crate::machine::locks_at(&shell.machine, last_input).filter(|_| shell.unlocked()).map(|at| (at - now).max(0.5))
}

pub fn draining(shell: &Shell) -> Option<std::time::Duration> {
    (shell.tasks.polled() || crate::task::rang_lately()).then_some(crate::task::RING_EVERY)
}
