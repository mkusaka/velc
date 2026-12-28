//! The list of the threads of the process, for a change that each of them has
//! to make (`velc-setxid`) and for one in the record of each (`pthread_key_delete`).
//! `pthread_create` adds a thread, `pthread_exit` takes it
//! out, and neither goes on while such a change holds the lock. The first
//! thread is there since the first `pthread_create`.
//!
//! No proof speaks of this lock. Who holds it has every signal blocked, or every one but 34,
//! which only a holder of the lock sends.
use core::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering::*};
use velc_base::gate::raw;

// They are public for velc-rt, which gives them their first values again in the child of a fork.
#[unsafe(no_mangle)]
pub static __velc_live_threads: AtomicU32 = AtomicU32::new(1);
#[unsafe(no_mangle)]
pub static __velc_threads_lock: AtomicI32 = AtomicI32::new(0);
#[unsafe(no_mangle)]
pub static __velc_threads_first: AtomicUsize = AtomicUsize::new(0);
/// Single-thread identity changes are serialized with native thread creation. A flag without
/// a protocol: no proof reads it.
#[unsafe(no_mangle)]
pub static __velc_xid_mode: AtomicU32 = AtomicU32::new(0);
core::arch::global_asm!(
    ".hidden __velc_live_threads",
    ".hidden __velc_threads_lock",
    ".hidden __velc_threads_first",
    ".hidden __velc_xid_mode"
);

// Offsets in the thread record of `velc-thread`.
pub const TID: usize = 48;
pub const NEXT: usize = 296;
pub const BACK: usize = 312;

#[inline]
fn word() -> &'static AtomicI32 {
    &__velc_threads_lock
}
#[inline]
pub fn first() -> &'static AtomicUsize {
    &__velc_threads_first
}
#[inline]
fn call(n: usize, a: [usize; 6]) {
    // SAFETY: the calls below read static words or live locals.
    unsafe { raw(n, a) };
}
#[inline]
fn mask(all: u64) {
    call(14, [2, (&raw const all).expose_provenance(), 0, 8, 0, 0]);
}

/// The caller has every signal blocked, or every one but 34. While it waits, signal 34 can come: the
/// holder may need this thread.
#[inline]
pub fn lock() {
    if word().compare_exchange(0, 1, Acquire, Relaxed).is_ok() {
        return;
    }
    mask(!(1 << 33));
    while word().swap(2, Acquire) != 0 {
        call(202, [word().as_ptr().expose_provenance(), 128, 2, 0, 0, 0]);
    }
    mask(u64::MAX);
}
#[inline]
pub fn unlock() {
    if word().swap(0, Release) == 2 {
        call(202, [word().as_ptr().expose_provenance(), 129, 1, 0, 0, 0]);
    }
}

/// A link of a thread record.
///
/// # Safety
/// The record is in the list or about to be, and the caller has the lock.
#[inline]
pub unsafe fn link(record: usize, at: usize) -> *mut usize {
    core::ptr::with_exposed_provenance_mut(record + at)
}

/// # Safety
/// The caller has the lock. The record is not in the list, and stays until `remove`.
#[inline]
pub unsafe fn insert(record: usize) {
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
#[inline]
pub unsafe fn remove(record: usize) {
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
