use super::Seen;
use crate::nav::Step;

impl Seen<'_> {
    pub fn later(&self, step: Step, done: bool) -> bool {
        let role = self.shell.settings.role;
        step.deferrable(role) && !done
    }
}
