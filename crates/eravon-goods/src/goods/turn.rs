use std::collections::BTreeSet;
use std::sync::{Condvar, Mutex};

type At = (String, String);

static GOING: (Mutex<BTreeSet<At>>, Condvar) = (Mutex::new(BTreeSet::new()), Condvar::new());

thread_local! {
    static MINE: std::cell::RefCell<BTreeSet<At>> = const { std::cell::RefCell::new(BTreeSet::new()) };
}

pub(super) struct Turn(Option<At>);

fn at(data: &str, id: &str) -> At {
    (std::fs::canonicalize(data).map_or_else(|_| data.to_string(), |p| p.to_string_lossy().into_owned()), id.to_string())
}

impl Turn {
    pub(super) fn wait(data: &str, id: &str) -> Turn {
        let a = at(data, id);
        if MINE.with(|m| m.borrow().contains(&a)) {
            return Turn(None);
        }
        let mut going = GOING.0.lock().unwrap_or_else(|e| e.into_inner());
        while going.contains(&a) {
            going = GOING.1.wait(going).unwrap_or_else(|e| e.into_inner());
        }
        Turn::held(going, a)
    }

    pub(super) fn free(data: &str, id: &str) -> Option<Turn> {
        let a = at(data, id);
        if MINE.with(|m| m.borrow().contains(&a)) {
            return Some(Turn(None));
        }
        let going = GOING.0.lock().unwrap_or_else(|e| e.into_inner());
        (!going.contains(&a)).then(|| Turn::held(going, a))
    }

    fn held(mut going: std::sync::MutexGuard<'_, BTreeSet<At>>, a: At) -> Turn {
        going.insert(a.clone());
        MINE.with(|m| m.borrow_mut().insert(a.clone()));
        Turn(Some(a))
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let Some(a) = self.0.take() else { return };
        MINE.with(|m| m.borrow_mut().remove(&a));
        GOING.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&a);
        GOING.1.notify_all();
    }
}

pub fn busy(data: &str, id: &str) -> bool {
    GOING.0.lock().unwrap_or_else(|e| e.into_inner()).contains(&at(data, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_product_is_signed_and_sent_by_one_hand_at_a_time() {
        let mine = Turn::wait("no-such-home", "p1");
        assert!(busy("no-such-home", "p1") && !busy("no-such-home", "p2"));
        drop(Turn::wait("no-such-home", "p1"));
        assert!(busy("no-such-home", "p1"), "the same hand goes on");
        let (tell, told) = std::sync::mpsc::channel();
        let other = std::thread::spawn(move || {
            assert!(Turn::free("no-such-home", "p1").is_none(), "victim: a seller whose window signs again what a command is putting on the board, two versions on sale at once");
            assert!(Turn::free("no-such-home", "p2").is_some());
            tell.send(()).expect("told");
            let _turn = Turn::wait("no-such-home", "p1");
        });
        told.recv().expect("asked");
        assert!(!other.is_finished());
        drop(mine);
        other.join().expect("then its turn");
        assert!(!busy("no-such-home", "p1"));
    }
}
