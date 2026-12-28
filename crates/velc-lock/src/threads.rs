//! The list of the threads of the process, for a change that each of them has
//! to make (`velc-setxid`) and for one in the record of each (`pthread_key_delete`).
//! `pthread_create` adds a thread, `pthread_exit` takes it
//! out, and neither goes on while such a change holds the lock. The first
//! thread is there since the first `pthread_create`.
//!
//! The component has a function `raw` for system calls. Who holds the lock has
//! every signal blocked, or every one but 34, which only a holder of the lock sends.
use core::sync::atomic::{AtomicI32, AtomicUsize, Ordering::*};

unsafe extern "C" {
    // In velc-rt, because a fork has to clear them.
    static __velc_threads_lock: AtomicI32;
    static __velc_threads_first: AtomicUsize;
}
core::arch::global_asm!(
    ".hidden __velc_threads_lock",
    ".hidden __velc_threads_first"
);

// Offsets in the thread record of `velc-thread`.
pub(crate) const TID: usize = 48;
pub(crate) const NEXT: usize = 296;
pub(crate) const BACK: usize = 312;

fn word() -> &'static AtomicI32 {
    // SAFETY: a static of the runtime.
    unsafe { &__velc_threads_lock }
}
pub(crate) fn first() -> &'static AtomicUsize {
    // SAFETY: as above.
    unsafe { &__velc_threads_first }
}
#[allow(unused_unsafe)] // It is no unsafe function everywhere.
fn call(n: usize, a: [usize; 6]) {
    // SAFETY: the calls below read static words or live locals.
    unsafe { super::raw(n, a) };
}
fn mask(all: u64) {
    call(14, [2, (&raw const all).expose_provenance(), 0, 8, 0, 0]);
}

/// The caller has every signal blocked, or every one but 34. While it waits, signal 34 can come: the
/// holder may need this thread.
pub(crate) fn lock() {
    if word().compare_exchange(0, 1, Acquire, Relaxed).is_ok() {
        return;
    }
    mask(!(1 << 33));
    while word().swap(2, Acquire) != 0 {
        call(202, [word().as_ptr().expose_provenance(), 128, 2, 0, 0, 0]);
    }
    mask(u64::MAX);
}
pub(crate) fn unlock() {
    if word().swap(0, Release) == 2 {
        call(202, [word().as_ptr().expose_provenance(), 129, 1, 0, 0, 0]);
    }
}

/// A link of a thread record.
///
/// # Safety
/// The record is in the list or about to be, and the caller has the lock.
pub(crate) unsafe fn link(record: usize, at: usize) -> *mut usize {
    core::ptr::with_exposed_provenance_mut(record + at)
}

/// # Safety
/// The caller has the lock. The record is not in the list, and stays until `remove`.
#[allow(dead_code)] // The change only reads.
pub(crate) unsafe fn insert(record: usize) {
    let next = first().load(Relaxed);
    // SAFETY: as promised.
    unsafe {
        link(record, NEXT).write(next);
        link(record, BACK).write(0);
        if next != 0 {
            link(next, BACK).write(record);
        }
    }
    first().store(record, Relaxed);
}
/// # Safety
/// The caller has the lock, and the record is in the list.
#[allow(dead_code)]
pub(crate) unsafe fn remove(record: usize) {
    // SAFETY: as promised.
    unsafe {
        let (next, back) = (link(record, NEXT).read(), link(record, BACK).read());
        if next != 0 {
            link(next, BACK).write(back);
        }
        if back != 0 {
            link(back, NEXT).write(next);
        } else {
            first().store(next, Relaxed);
        }
    }
}
