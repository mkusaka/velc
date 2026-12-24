#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{CStr, c_char, c_void},
    ptr::null_mut,
    sync::atomic::{AtomicBool, AtomicPtr, Ordering},
};
use vstd::prelude::*;
unsafe extern "C" {
    static __velc_gettext_lock: AtomicBool;
    fn malloc(n: usize) -> *mut c_void;
    fn __errno_location() -> *mut i32;
    fn dgettext(domain: *const c_char, key: *const c_char) -> *mut c_char;
    fn dngettext(
        domain: *const c_char,
        key: *const c_char,
        plural: *const c_char,
        n: u64,
    ) -> *mut c_char;
}
static DOMAIN: AtomicPtr<c_char> = AtomicPtr::new(null_mut());
struct Gate;
impl Gate {
    fn enter() -> Self {
        while unsafe { &__velc_gettext_lock }
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        Self
    }
}
impl Drop for Gate {
    #[inline(always)]
    fn drop(&mut self) {
        unsafe { &__velc_gettext_lock }.store(false, Ordering::Release);
    }
}
verus! {
fn choose_domain<T:Copy>(published:Option<T>,fallback:T)->(r:T)
    ensures r==match published {Some(p)=>p,None=>fallback},
{match published {Some(p)=>p,None=>fallback}}
fn domain_count(len:usize)->(r:Option<usize>)
    ensures r.is_some()==(len<=255),
        r.is_some() ==> r.unwrap()==len as int+1 && r.unwrap()<=256,
{if len<=255 {Some(len+1)} else {None}}
}
#[unsafe(no_mangle)]
pub extern "C" fn __gettextdomain() -> *mut c_char {
    let p = DOMAIN.load(Ordering::Acquire);
    choose_domain(
        if p.is_null() { None } else { Some(p) },
        c"messages".as_ptr().cast_mut(),
    )
}
/// # Safety
/// A nonnull name is a readable terminated C string. Mutation is internally
/// serialized; callers must synchronize access through returned raw pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn textdomain(name: *const c_char) -> *mut c_char {
    let _guard = Gate::enter();
    if name.is_null() {
        return __gettextdomain();
    }
    let s = unsafe { CStr::from_ptr(name) };
    let Some(n) = domain_count(s.to_bytes().len()) else {
        unsafe {
            __errno_location().write(22);
        }
        return null_mut();
    };
    let p = DOMAIN.load(Ordering::Relaxed);
    let fresh = p.is_null();
    let dest = if fresh {
        unsafe { malloc(256) }.cast::<c_char>()
    } else {
        p
    };
    if dest.is_null() {
        return dest;
    }
    unsafe {
        core::ptr::copy(s.as_ptr(), dest, n);
    }
    if fresh {
        DOMAIN.store(dest, Ordering::Release);
    }
    dest
}
/// # Safety
/// The key is a caller-owned C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gettext(key: *const c_char) -> *mut c_char {
    unsafe { dgettext(core::ptr::null(), key) }
}
/// # Safety
/// The two keys must satisfy the native translation C string contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ngettext(
    key: *const c_char,
    plural: *const c_char,
    n: u64,
) -> *mut c_char {
    unsafe { dngettext(core::ptr::null(), key, plural, n) }
}
