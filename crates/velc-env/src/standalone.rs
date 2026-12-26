#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod decisions;
use core::ffi::c_void;
use core::{
    mem::{align_of, size_of},
    ptr,
};
use vstd::prelude::Ghost;

unsafe extern "C" {
    static mut __environ: *mut *mut u8;
    fn __errno_location() -> *mut i32;
    fn malloc(size: usize) -> *mut c_void;
    fn realloc(base: *mut c_void, size: usize) -> *mut c_void;
    fn free(base: *mut c_void);
}
const EINVAL: i32 = 22;
const ENOMEM: i32 = 12;
#[repr(C)]
struct Owned {
    next: *mut Owned,
}
static mut OWNED: *mut Owned = ptr::null_mut();
static mut VECTOR: *mut *mut u8 = ptr::null_mut();

unsafe fn errno(e: i32) -> i32 {
    unsafe { __errno_location().write(e) };
    -1
}
unsafe fn vector_len(e: *mut *mut u8) -> usize {
    unsafe { decisions::vector_len(e, Ghost::assume_new()) }
}

unsafe fn snapshot() -> *mut *mut u8 {
    unsafe { __environ }
}
unsafe fn key(s: *const u8) -> Option<decisions::Name> {
    if s.is_null() {
        None
    } else {
        Some(unsafe { decisions::name(s, Ghost::assume_new()) })
    }
}
unsafe fn first(e: *mut *mut u8, s: *const u8, n: usize) -> Option<usize> {
    unsafe { decisions::first(e, s, n, Ghost::assume_new(), Ghost::assume_new()) }
}
/// Take the string that setenv allocated at `data` out of the list. A program may
/// keep any other string of ours, also when environ does not have it now.
unsafe fn unlink(data: *mut u8) -> *mut Owned {
    let mut link = &raw mut OWNED;
    loop {
        let record = unsafe { link.read() };
        if record.is_null() {
            return record;
        }
        if unsafe { record.add(1) }.cast::<u8>() == data {
            unsafe { link.write((*record).next) };
            return record;
        }
        link = unsafe { &raw mut (*record).next };
    }
}

/// Move a string of ours to `gone`. Its bytes may still be the key of the caller.
unsafe fn retire(gone: &mut *mut Owned, data: *mut u8) {
    let record = unsafe { unlink(data) };
    if !record.is_null() {
        unsafe { (*record).next = *gone };
        *gone = record;
    }
}
unsafe fn release(mut gone: *mut Owned) {
    while !gone.is_null() {
        let next = unsafe { (*gone).next };
        unsafe { free(gone.cast()) };
        gone = next;
    }
}

struct Transaction {
    owner: *mut Owned,
    data: *mut u8,
}
impl Transaction {
    unsafe fn borrowed(p: *mut u8) -> Self {
        Self {
            owner: ptr::null_mut(),
            data: p,
        }
    }
    unsafe fn allocated(name: *const u8, n: usize, value: *const u8, v: usize) -> Option<Self> {
        let size = decisions::allocation(n, v, size_of::<Owned>())?;
        let r = unsafe { malloc(size) }.cast::<Owned>();
        if r.is_null() {
            return None;
        }
        let data = unsafe { r.add(1).cast::<u8>() };
        unsafe {
            r.write(Owned {
                next: ptr::null_mut(),
            });
            ptr::copy_nonoverlapping(name, data, n);
            data.add(n).write(b'=');
            ptr::copy_nonoverlapping(value, data.add(n + 1), v + 1);
        }
        Some(Self { owner: r, data })
    }
    unsafe fn publish(self) {
        if !self.owner.is_null() {
            unsafe {
                (*self.owner).next = OWNED;
                OWNED = self.owner;
            }
        }
    }
    unsafe fn discard(self) {
        if !self.owner.is_null() {
            unsafe {
                free(self.owner.cast());
            }
        }
    }
}

unsafe fn install(e: *mut *mut u8, idx: Option<usize>, txn: Transaction) -> i32 {
    if let Some(i) = idx {
        unsafe {
            let old = e.add(i).read();
            let gone = if old == txn.data {
                ptr::null_mut()
            } else {
                unlink(old)
            };
            decisions::replace_entry(e, i, txn.data, Ghost::assume_new());
            txn.publish();
            free(gone.cast());
        }
        return 0;
    }
    let n = unsafe { vector_len(e) };
    let Some(size) = decisions::append_size(n) else {
        unsafe {
            txn.discard();
            return errno(ENOMEM);
        }
    };
    let original = unsafe { VECTOR };
    let grows_same = e == original;
    let fresh = if grows_same {
        unsafe { realloc(original.cast(), size) }.cast::<*mut u8>()
    } else {
        unsafe { malloc(size) }.cast::<*mut u8>()
    };
    if fresh.is_null() {
        unsafe {
            txn.discard();
            return errno(ENOMEM);
        }
    }
    unsafe {
        decisions::prepare_append(e, fresh, n, txn.data, grows_same, Ghost::assume_new());
        VECTOR = fresh;
        __environ = fresh;
        txn.publish();
        if !grows_same && !original.is_null() {
            free(original.cast());
        }
    }
    0
}

#[unsafe(no_mangle)]
/// # Safety
/// The caller must serialize access to the environment and keep all supplied C storage live.
pub unsafe extern "C" fn setenv(name: *const u8, value: *const u8, overwrite: i32) -> i32 {
    let Some(k) = (unsafe { key(name) }) else {
        return unsafe { errno(EINVAL) };
    };
    if k.len == 0 || k.eq {
        return unsafe { errno(EINVAL) };
    }
    let e = unsafe { snapshot() };
    let i = unsafe { first(e, name, k.len) };
    if decisions::keep(i, overwrite) {
        return 0;
    }
    let v = unsafe { decisions::length(value, Ghost::assume_new()) };
    let Some(txn) = (unsafe { Transaction::allocated(name, k.len, value, v) }) else {
        return unsafe { errno(ENOMEM) };
    };
    unsafe { install(e, i, txn) }
}

#[unsafe(no_mangle)]
/// # Safety
/// The caller must serialize access to the environment and keep all supplied C storage live.
pub unsafe extern "C" fn putenv(s: *mut u8) -> i32 {
    let Some(k) = (unsafe { key(s) }) else {
        return unsafe { errno(EINVAL) };
    };
    if k.len == 0 {
        return unsafe { errno(EINVAL) };
    }
    if !k.eq {
        return unsafe { remove(s, k.len) };
    }
    let e = unsafe { snapshot() };
    let i = unsafe { first(e, s, k.len) };
    unsafe { install(e, i, Transaction::borrowed(s)) }
}

unsafe fn remove(name: *const u8, n: usize) -> i32 {
    let e = unsafe { snapshot() };
    let mut gone: *mut Owned = ptr::null_mut();
    let mut at = e;
    unsafe {
        while let Some(i) = first(at, name, n) {
            at = at.add(i);
            retire(&mut gone, at.read());
            at = at.add(1);
        }
        decisions::compact(e, name, n, Ghost::assume_new(), Ghost::assume_new());
        release(gone);
    }
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// The caller must serialize access to the environment and keep all supplied C storage live.
pub unsafe extern "C" fn unsetenv(name: *const u8) -> i32 {
    let Some(k) = (unsafe { key(name) }) else {
        return unsafe { errno(EINVAL) };
    };
    if k.len == 0 || k.eq {
        return unsafe { errno(EINVAL) };
    }
    unsafe { remove(name, k.len) }
}
#[unsafe(no_mangle)]
/// # Safety
/// The caller must serialize access to the environment and keep all supplied C storage live.
pub unsafe extern "C" fn clearenv() -> i32 {
    // Keep an old allocated pointer vector until the next growth. It is no
    // longer the active vector; this is compatible with caller replacement.
    unsafe {
        let e = snapshot();
        __environ = ptr::null_mut();
        let mut gone: *mut Owned = ptr::null_mut();
        for i in 0..vector_len(e) {
            retire(&mut gone, e.add(i).read());
        }
        release(gone);
    }
    0
}

const _: () = assert!(size_of::<Owned>() == 8 && align_of::<Owned>() == 8);
