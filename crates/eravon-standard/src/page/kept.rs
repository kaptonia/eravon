use std::any::Any;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;

const HELD: usize = 64;

type Made = ((&'static str, [u8; 32]), Arc<dyn Any + Send + Sync>);

thread_local! {
    static WORKED: RefCell<VecDeque<Made>> = const { RefCell::new(VecDeque::new()) };
}

pub fn worked<T: Send + Sync + 'static>(what: &'static str, bytes: &[u8], make: impl FnOnce() -> T) -> Arc<T> {
    let key = (what, eravon_terms::derive::keccak(bytes));
    let held = WORKED.with(|w| w.borrow().iter().find(|(k, _)| *k == key).and_then(|(_, x)| x.clone().downcast::<T>().ok()));
    held.unwrap_or_else(|| {
        let made = Arc::new(make());
        WORKED.with(|w| {
            let mut w = w.borrow_mut();
            if w.len() == HELD {
                w.pop_front();
            }
            w.push_back((key, made.clone()));
        });
        made
    })
}
