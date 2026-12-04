use std::ffi::{c_void, CStr};
use std::sync::OnceLock;

pub const BEGIN: &CStr = c"eravon_frame_disk_begin";
pub const END: &CStr = c"eravon_frame_disk_end";

type Begin = unsafe extern "C" fn();
type End = unsafe extern "C" fn() -> u64;

#[derive(Clone, Copy)]
struct Probe {
    begin: Begin,
    end: End,
}

fn probe() -> Option<Probe> {
    static P: OnceLock<Option<Probe>> = OnceLock::new();
    *P.get_or_init(find)
}

#[cfg(unix)]
fn lookup(name: &CStr) -> *mut c_void {
    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const std::ffi::c_char) -> *mut c_void;
    }
    #[cfg(target_os = "macos")]
    let every = -2isize as *mut c_void;
    #[cfg(not(target_os = "macos"))]
    let every = std::ptr::null_mut::<c_void>();
    // SAFETY: dlsym over the default search order with a NUL-terminated name only looks the name up and returns null when absent.
    unsafe { dlsym(every, name.as_ptr()) }
}

#[cfg(not(unix))]
fn lookup(_name: &CStr) -> *mut c_void {
    std::ptr::null_mut()
}

fn find() -> Option<Probe> {
    let (b, e) = (lookup(BEGIN), lookup(END));
    if b.is_null() || e.is_null() {
        return None;
    }
    // SAFETY: both names are the frame-disk probe's C entry points with exactly these signatures, and neither pointer is null.
    let (begin, end) = unsafe { (std::mem::transmute::<*mut c_void, Begin>(b), std::mem::transmute::<*mut c_void, End>(e)) };
    Some(Probe { begin, end })
}

pub fn watched() -> bool {
    probe().is_some()
}

pub fn painted<T>(f: impl FnOnce() -> T) -> (T, u64) {
    painted_by(probe(), f)
}

fn painted_by<T>(p: Option<Probe>, f: impl FnOnce() -> T) -> (T, u64) {
    let Some(p) = p else { return (f(), 0) };
    // SAFETY: the probe's begin takes nothing and only starts counting on this thread.
    unsafe { (p.begin)() };
    let out = f();
    // SAFETY: the probe's end takes nothing and answers how many disk calls this thread made since begin.
    let n = unsafe { (p.end)() };
    (out, n)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    static ON: AtomicBool = AtomicBool::new(false);
    static SEEN: AtomicU64 = AtomicU64::new(0);

    extern "C" fn begin() {
        SEEN.store(0, Ordering::SeqCst);
        ON.store(true, Ordering::SeqCst);
    }

    extern "C" fn end() -> u64 {
        ON.store(false, Ordering::SeqCst);
        SEEN.load(Ordering::SeqCst)
    }

    fn touch() {
        if ON.load(Ordering::SeqCst) {
            SEEN.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn a_probe_counts_what_a_frame_touches_and_nothing_outside_it_and_with_none_loaded_the_count_is_not_claimed() {
        #[cfg(unix)]
        assert!(!super::lookup(c"getpid").is_null(), "the lookup finds a name the process has loaded");
        assert!(!super::watched(), "victim: whoever reads the door; with no probe loaded the door answers null, never a zero it did not count");
        let p = Some(super::Probe { begin, end });
        touch();
        let ((), inside) = super::painted_by(p, || {
            touch();
            touch();
        });
        touch();
        assert_eq!(inside, 2, "two touches inside the frame, none of those before or after");
        let ((), clean) = super::painted_by(p, || ());
        assert_eq!(clean, 0, "a frame that touches nothing answers zero");
        let ((), unwatched) = super::painted_by(None, touch);
        assert_eq!(unwatched, 0);
    }
}
