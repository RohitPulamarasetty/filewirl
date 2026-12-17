//! A ceiling on the memory one process may allocate, for programs that handle
//! one request and exit. A crafted file of a few hundred bytes can make a
//! parser ask for tens of gigabytes; past the ceiling the request fails
//! instead of exhausting the computer.
//!
//! A program opts in with `#[global_allocator]` and [`limit`]. Without that
//! every function here does nothing, so library users are not affected.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

static USED: AtomicUsize = AtomicUsize::new(0);
static CEILING: AtomicUsize = AtomicUsize::new(usize::MAX);
static ON_EXCEEDED: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// The system allocator, counting what is live.
pub struct Capped;

/// Records `bytes` more. False when that passes the ceiling.
fn take(bytes: usize) -> bool {
    let before = USED.fetch_add(bytes, Relaxed);
    if before.saturating_add(bytes) <= CEILING.load(Relaxed) {
        return true;
    }
    USED.fetch_sub(bytes, Relaxed);
    if let Some(report) = ON_EXCEEDED.get() {
        // Lifted first: reporting may itself allocate.
        CEILING.store(usize::MAX, Relaxed);
        report();
    }
    false
}

// SAFETY: every call goes to the system allocator unchanged; a null return is
// how the allocator contract reports that no memory is available.
unsafe impl GlobalAlloc for Capped {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !take(layout.size()) {
            return std::ptr::null_mut();
        }
        let p = unsafe { System.alloc(layout) };
        if p.is_null() {
            USED.fetch_sub(layout.size(), Relaxed);
        }
        p
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !take(layout.size()) {
            return std::ptr::null_mut();
        }
        let p = unsafe { System.alloc_zeroed(layout) };
        if p.is_null() {
            USED.fetch_sub(layout.size(), Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) };
        USED.fetch_sub(layout.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let old = layout.size();
        if new_size > old && !take(new_size - old) {
            return std::ptr::null_mut();
        }
        let q = unsafe { System.realloc(p, layout, new_size) };
        if q.is_null() {
            if new_size > old {
                USED.fetch_sub(new_size - old, Relaxed);
            }
        } else if new_size < old {
            USED.fetch_sub(old - new_size, Relaxed);
        }
        q
    }
}

/// Sets the ceiling for the rest of the process. `report` runs once, on the
/// allocation that would pass it; it is expected to say so and exit.
pub fn limit(bytes: usize, report: fn()) {
    let _ = ON_EXCEEDED.set(report);
    CEILING.store(bytes, Relaxed);
}

/// Runs `work` allowing it at most `extra` bytes more than are live now. The
/// lower of this and the process ceiling applies. Not for concurrent use.
pub(crate) fn scoped<T>(extra: usize, work: impl FnOnce() -> T) -> T {
    if ON_EXCEEDED.get().is_none() {
        return work();
    }
    let previous = CEILING.load(Relaxed);
    CEILING.store(
        previous.min(USED.load(Relaxed).saturating_add(extra)),
        Relaxed,
    );
    let result = work();
    CEILING.store(previous, Relaxed);
    result
}
