use crate::said::{self, Said};
use eravon_web_core::{Host, Web};
use std::cell::RefCell;

#[derive(Default)]
struct Desk {
    kept: Vec<(String, Vec<u8>)>,
    web: Option<Web>,
    out: Vec<u8>,
    held: Vec<Vec<u8>>,
}

thread_local! {
    static DESK: RefCell<Desk> = RefCell::default();
}

fn take(at: *mut u8, len: usize) -> Vec<u8> {
    if at.is_null() || len == 0 {
        return Vec::new();
    }
    // SAFETY: the host passes a block `room` gave out with this very length, whole and written, and gives it up with this call.
    unsafe { Vec::from_raw_parts(at, len, len) }
}

fn text(at: *mut u8, len: usize) -> String {
    String::from_utf8(take(at, len)).unwrap_or_default()
}

fn say(d: &mut Desk, s: Said) -> i32 {
    d.out = s.json;
    d.held = s.held;
    d.out.len() as i32
}

fn whole(n: f64) -> u64 {
    n as u64
}

fn with(run: impl FnOnce(&mut Web) -> Option<Said>) -> i32 {
    DESK.with_borrow_mut(|d| {
        let said = d.web.as_mut().and_then(run);
        said.map_or(-1, |s| say(d, s))
    })
}

// SAFETY: the name is this module's own and no other symbol of it is called so; the same holds for every export below.
#[unsafe(no_mangle)]
pub extern "C" fn room(len: usize) -> *mut u8 {
    let mut v = Vec::new();
    if len == 0 || v.try_reserve_exact(len).is_err() {
        return std::ptr::null_mut();
    }
    v.resize(len, 0u8);
    let mut v = v.into_boxed_slice();
    let at = v.as_mut_ptr();
    std::mem::forget(v);
    at
}

#[unsafe(no_mangle)]
pub extern "C" fn free(at: *mut u8, len: usize) {
    drop(take(at, len));
}

#[unsafe(no_mangle)]
pub extern "C" fn out() -> *const u8 {
    DESK.with_borrow(|d| d.out.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn kept(key: *mut u8, key_len: usize, at: *mut u8, len: usize) {
    let one = (text(key, key_len), take(at, len));
    DESK.with_borrow_mut(|d| d.kept.push(one));
}

#[unsafe(no_mangle)]
pub extern "C" fn boot() {
    DESK.with_borrow_mut(|d| d.web = Some(Web::new(std::mem::take(&mut d.kept), env!("CARGO_PKG_VERSION"), Host::real())));
}

#[unsafe(no_mangle)]
pub extern "C" fn file(name: *mut u8, name_len: usize, at: *mut u8, len: usize) -> f64 {
    let (name, bytes) = (text(name, name_len), take(at, len));
    DESK.with_borrow_mut(|d| d.web.as_mut().map_or(-1.0, |w| w.file(&name, bytes) as f64))
}

#[unsafe(no_mangle)]
pub extern "C" fn page(name: *mut u8, name_len: usize) -> i32 {
    let name = text(name, name_len);
    with(|w| w.page(&name).map(said::page))
}

#[unsafe(no_mangle)]
pub extern "C" fn step(name: *mut u8, name_len: usize, args: *mut u8, args_len: usize, now_ms: f64) -> i32 {
    let (name, args) = (text(name, name_len), eravon_galeed::vault::Zeroizing::new(take(args, args_len)));
    with(|w| {
        let s = w.step(&name, &args, whole(now_ms));
        Some(said::stepped(&s, w.lang()))
    })
}

fn beat(run: impl FnOnce(&mut Web) -> eravon_web_core::Turn) -> i32 {
    with(|w| {
        let t = run(w);
        Some(said::turn(t, w.lang()))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn tick(now_ms: f64) -> i32 {
    beat(|w| w.tick(whole(now_ms)))
}

#[unsafe(no_mangle)]
pub extern "C" fn answer(ticket: f64, came: u32, status: u32, at: *mut u8, len: usize, now_ms: f64) -> i32 {
    let body = take(at, len);
    beat(|w| w.answer(whole(ticket), came, status, body, whole(now_ms)))
}

#[unsafe(no_mangle)]
pub extern "C" fn heard(line: f64, what: u32, at: *mut u8, len: usize, now_ms: f64) -> i32 {
    let text = take(at, len);
    beat(|w| w.heard(whole(line), what, text, whole(now_ms)))
}

#[unsafe(no_mangle)]
pub extern "C" fn saved(id: f64, took: u32, now_ms: f64) -> i32 {
    beat(|w| w.saved(whole(id), took != 0, whole(now_ms)))
}

#[unsafe(no_mangle)]
pub extern "C" fn given(id: f64, took: u32, now_ms: f64) -> i32 {
    beat(|w| w.given(whole(id), took != 0, whole(now_ms)))
}
