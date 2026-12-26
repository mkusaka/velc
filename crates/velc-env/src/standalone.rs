#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(unused_braces)] // `global` puts them there.
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod decisions;
#[path = "../../velc-regex/src/heap.rs"]
mod heap;
use caller::Text;
use core::{
    ffi::c_void,
    mem::{align_of, size_of},
    ptr,
};
use decisions::{Name, Vector};

unsafe extern "C" {
    static mut __environ: *mut *mut u8;
    fn __errno_location() -> *mut i32;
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
/// The environment. A call takes it once and uses nothing else for its vector.
unsafe fn snapshot<'a>() -> Vector<'a> {
    unsafe { Vector::new(__environ) }
}
/// The string of the caller, and its name.
unsafe fn key<'a>(s: *const u8) -> Option<(Text<'a, u8>, Name)> {
    if s.is_null() {
        return None;
    }
    let s = unsafe { Text::bytes(s) };
    let name = decisions::name(s.again());
    Some((s, name))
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
    fn borrowed(p: *mut u8) -> Self {
        Self {
            owner: ptr::null_mut(),
            data: p,
        }
    }
    fn allocated(name: &[u8], value: &[u8]) -> Option<Self> {
        let owner = decisions::assemble(name, value)?.publish().cast::<Owned>();
        Some(Self {
            owner,
            data: owner.wrapping_add(1).cast(),
        })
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

unsafe fn install(mut e: Vector<'_>, idx: Option<usize>, txn: Transaction) -> i32 {
    if let Some(i) = idx {
        unsafe {
            let old = e.get(i);
            let gone = if old == txn.data {
                ptr::null_mut()
            } else {
                unlink(old)
            };
            e.replace(i, txn.data);
            txn.publish();
            free(gone.cast());
        }
        return 0;
    }
    let n = e.count();
    let original = unsafe { VECTOR };
    let grows_same = unsafe { __environ } == original;
    // SAFETY: VECTOR is null or a block that an earlier call got.
    let Some(fresh) = (unsafe { e.append(n, txn.data, grows_same) }) else {
        unsafe {
            txn.discard();
            return errno(ENOMEM);
        }
    };
    let fresh = fresh.publish();
    unsafe {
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
    let Some((name, k)) = (unsafe { key(name) }) else {
        return unsafe { errno(EINVAL) };
    };
    if k.len == 0 || k.eq {
        return unsafe { errno(EINVAL) };
    }
    let e = unsafe { snapshot() };
    let i = e.first(0, &name, k.len);
    if decisions::keep(i, overwrite) {
        return 0;
    }
    let value = unsafe { Text::bytes(value) };
    let Some(txn) = Transaction::allocated(name.slice(), value.slice()) else {
        return unsafe { errno(ENOMEM) };
    };
    unsafe { install(e, i, txn) }
}

#[unsafe(no_mangle)]
/// # Safety
/// The caller must serialize access to the environment and keep all supplied C storage live.
pub unsafe extern "C" fn putenv(s: *mut u8) -> i32 {
    let Some((name, k)) = (unsafe { key(s) }) else {
        return unsafe { errno(EINVAL) };
    };
    if k.len == 0 {
        return unsafe { errno(EINVAL) };
    }
    if !k.eq {
        return unsafe { remove(&name, k.len) };
    }
    let e = unsafe { snapshot() };
    let i = e.first(0, &name, k.len);
    unsafe { install(e, i, Transaction::borrowed(s)) }
}

unsafe fn remove(name: &Text<'_, u8>, n: usize) -> i32 {
    let mut e = unsafe { snapshot() };
    let mut gone: *mut Owned = ptr::null_mut();
    let mut at = 0;
    unsafe {
        while let Some(i) = e.first(at, name, n) {
            retire(&mut gone, e.get(i));
            at = i + 1;
        }
        e.compact(name, n);
        release(gone);
    }
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// The caller must serialize access to the environment and keep all supplied C storage live.
pub unsafe extern "C" fn unsetenv(name: *const u8) -> i32 {
    let Some((name, k)) = (unsafe { key(name) }) else {
        return unsafe { errno(EINVAL) };
    };
    if k.len == 0 || k.eq {
        return unsafe { errno(EINVAL) };
    }
    unsafe { remove(&name, k.len) }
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
        for i in 0..e.count() {
            retire(&mut gone, e.get(i));
        }
        release(gone);
    }
    0
}

const _: () = assert!(size_of::<Owned>() == 8 && align_of::<Owned>() == 8);
