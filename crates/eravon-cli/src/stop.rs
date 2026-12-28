use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

pub const E_SEND_STOPPED: &str = "E_SEND_STOPPED";

const FREE: u8 = 0;
const LEFT: u8 = 1;
const STOPPED: u8 = 2;

#[derive(Debug, Default)]
pub struct Stop(AtomicU8);

impl Stop {
    pub fn ask(&self) -> bool {
        self.0.compare_exchange(FREE, STOPPED, Ordering::SeqCst, Ordering::SeqCst).map_or_else(|at| at == STOPPED, |_| true)
    }

    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::SeqCst) == STOPPED
    }

    pub fn left(&self) -> bool {
        self.0.load(Ordering::SeqCst) == LEFT
    }
}

thread_local! {
    static HERE: RefCell<Option<Arc<Stop>>> = const { RefCell::new(None) };
}

pub fn under<T>(stop: Arc<Stop>, f: impl FnOnce() -> T) -> T {
    struct Back(Option<Arc<Stop>>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.with(|h| *h.borrow_mut() = self.0.take());
        }
    }
    let _back = Back(HERE.with(|h| h.borrow_mut().replace(stop)));
    f()
}

pub fn leave() -> Result<(), crate::fault::Fault> {
    let Some(s) = HERE.with(|h| h.borrow().clone()) else { return Ok(()) };
    match s.0.compare_exchange(FREE, LEFT, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) | Err(LEFT) => Ok(()),
        Err(_) => Err(crate::fault::Fault::Named { name: E_SEND_STOPPED, why: "cancelled before it was handed over; nothing was sent".into() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_cancelled_before_its_first_send_sends_nothing_and_one_that_began_is_carried_through() {
        let early = Arc::new(Stop::default());
        under(early.clone(), || {
            assert!(!early.left() && early.ask() && early.ask());
            assert!(leave().is_err_and(|f| f.name() == E_SEND_STOPPED), "victim: one who pressed Cancel and paid for a product put up all the same");
            assert!(!early.left());
        });
        let late = Arc::new(Stop::default());
        under(late.clone(), || {
            assert!(leave().is_ok() && late.left() && !late.ask(), "victim: one told a send was cancelled when it had left");
            assert!(leave().is_ok(), "victim: a buyer whose payment went out and whose opening is dropped by closing the sheet");
        });
        assert!(leave().is_ok(), "a command of its own has nothing to stop it");
    }
}
