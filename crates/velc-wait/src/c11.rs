//! The C11 native objects have the same storage as private POSIX locks.
//! Live-object validity, exclusivity and the kernel wait are required;
//! these proofs check translation, not a fairness or memory model.
use super::{Cond, Mutex, Timespec};
use core::{ptr, sync::atomic::AtomicU32};
use vstd::{prelude::*, raw_ptr::PointsTo};

verus! {
#[inline(always)]
pub(super) fn flavor(flags:i32)->(r:u32)
    ensures r<=1, r as int==(flags & 1i32) as int
{assert((flags & 1i32)==0 || (flags & 1i32)==1) by(bit_vector); if flags&1==0 {0} else {1}}

#[inline(always)]
pub(super) fn result(code:i32,attempt:bool,timed:bool)->(r:i32)
    ensures
        (r==0)==(code==0),
        (r==1)==(attempt && code==16),
        (r==4)==(timed && code==110),
        r==0 || r==1 || r==2 || r==4
{
    if code==0 {0} else if attempt && code==16 {1} else if timed && code==110 {4} else {2}
}
#[allow(improper_ctypes_definitions)] // The last argument is erased.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.mtx_destroy")]
extern "C" fn mtx_destroy(_p: *mut Mutex, Tracked(end): Tracked<&mut Option<super::normal::Retirement>>)
    requires super::normal::ending_at(*old(end), _p),
    ensures super::normal::retired(*old(end), *final(end)),
{
    super::normal::destroy(Tracked(end));
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.cnd_destroy")]
pub extern "C" fn cnd_destroy(_c:*mut [u64;6]) {}
}
unsafe extern "C" {
    fn __pthread_once(flag: *mut AtomicU32, run: unsafe extern "C" fn()) -> i32;
}
#[unsafe(no_mangle)]
unsafe extern "C" fn call_once(flag: *mut AtomicU32, run: unsafe extern "C" fn()) {
    unsafe {
        __pthread_once(flag, run);
    }
}
verus! {
/// # Safety
/// Lend a writable native mutex with no concurrent users.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.mtx_init")]
unsafe extern "C" fn mtx_init(m: *mut [u32; 10], flags: i32,
    Tracked(slot): Tracked<&mut PointsTo<[u32; 10]>>) -> (r: i32)
    requires old(slot).ptr() == m,
    ensures r == 0, final(slot).ptr() == m, final(slot).is_init(),
        final(slot).value() == super::mutex_init_image((flags & 1i32) as u32),
{
    super::init_mutex(m, flavor(flags), Tracked(slot));
    0
}
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mtx_lock(m: *mut Mutex) -> i32 {
    result(unsafe { super::__pthread_mutex_lock(m) }, false, false)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mtx_trylock(m: *mut Mutex) -> i32 {
    result(unsafe { super::__pthread_mutex_trylock(m) }, true, false)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mtx_timedlock(m: *mut Mutex, time: *const Timespec) -> i32 {
    result(
        unsafe { super::__pthread_mutex_timedlock(m, time) },
        false,
        true,
    )
}
verus! {
#[allow(improper_ctypes_definitions)] // Same erased arguments as __pthread_mutex_unlock.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.mtx_unlock")]
extern "C" fn mtx_unlock(p: *mut Mutex, held: Tracked<super::normal::Held>, other: Tracked<Option<&super::normal::Last>>, comer: Tracked<super::Comer>) -> (r: i32)
    requires super::came(comer@), super::normal::access(p, Ok(held@), other@),
        super::normal::allowed(Ok(held@), comer@.body, &super::normal::room(Ok(held@), other@).value()),
    ensures r == 0 || r == 2, super::normal::room(Ok(held@), other@).value().kind == 0 ==> r == 0,
{
    let Tracked(h) = held;
    result(super::__pthread_mutex_unlock(p, Tracked(Ok(h)), other, comer), false, false)
}
}
#[unsafe(no_mangle)]
unsafe extern "C" fn cnd_init(c: *mut Cond) -> i32 {
    result(
        unsafe { super::pthread_cond_init(c, ptr::null()) },
        false,
        false,
    )
}
// Sections of their own: the compiler would merge these two with
// pthread_cond_signal and pthread_cond_broadcast, and a program could no
// longer replace one without the other.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.cnd_signal")]
unsafe extern "C" fn cnd_signal(c: *mut Cond) -> i32 {
    result(unsafe { super::pthread_cond_signal(c) }, false, false)
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.cnd_broadcast")]
unsafe extern "C" fn cnd_broadcast(c: *mut Cond) -> i32 {
    result(unsafe { super::pthread_cond_broadcast(c) }, false, false)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn cnd_timedwait(c: *mut Cond, m: *mut Mutex, time: *const Timespec) -> i32 {
    result(
        unsafe { super::__pthread_cond_timedwait(c, m, time) },
        false,
        true,
    )
}
#[unsafe(no_mangle)]
unsafe extern "C" fn cnd_wait(c: *mut Cond, m: *mut Mutex) -> i32 {
    result(unsafe { super::pthread_cond_wait(c, m) }, false, false)
}
