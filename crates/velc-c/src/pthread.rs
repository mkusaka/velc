//! Thread entries and the private bridge for unmoved cancellation points.

core::arch::global_asm!(".hidden __velc_syscall_cp");

/// # Safety
/// The operation's arguments must be valid and the caller must tolerate cancellation.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_syscall_cp(
    op: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    // SAFETY: the caller supplies the operation's arguments and accepts cancellation.
    unsafe { velc_thread::cancel::syscall_cp(op, a, b, c, d, e, f) }
}

use core::ffi::c_void;
use velc_thread::keys::{self, Dtor, Key};

const EAGAIN: i32 = 11;

/// # Safety
/// The caller supplies writable key storage and a valid optional destructor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_key_create(out: *mut Key, dtor: Option<Dtor>) -> i32 {
    match keys::key_create(dtor) {
        Some(key) => {
            // SAFETY: the promise of the C caller.
            unsafe { out.write(key) };
            0
        }
        None => EAGAIN,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_delete(key: Key) -> i32 {
    keys::key_delete(key)
}

#[unsafe(no_mangle)]
pub extern "C" fn __velc_tsd_get(key: Key) -> *mut c_void {
    keys::key_get(key)
}

#[unsafe(no_mangle)]
pub extern "C" fn pthread_setspecific(key: Key, value: *const c_void) -> i32 {
    keys::key_set(key, value)
}

#[unsafe(no_mangle)]
pub extern "C" fn __velc_tsd_destructors() {
    keys::destructors()
}

#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_atfork(who: i32) {
    keys::atfork(who)
}

core::arch::global_asm!(
    r#"
    .hidden __pthread_key_create
    .hidden __pthread_key_delete
    .hidden __pthread_key_atfork
    .hidden __velc_tsd_get
    .hidden __velc_tsd_destructors
    .weak pthread_key_create
    .set pthread_key_create, __pthread_key_create
    .weak pthread_key_delete
    .set pthread_key_delete, __pthread_key_delete
    .weak pthread_getspecific
    .set pthread_getspecific, __velc_tsd_get
    .weak tss_get
    .set tss_get, __velc_tsd_get
"#
);

use velc_thread::attributes::{
    IntAttr, ThreadAttr, WordAttr, decode_barrier_shared, decode_cond_clock, decode_cond_shared,
    decode_mutex_protocol, decode_mutex_robust, decode_mutex_shared, decode_mutex_type, get_scope,
    get_stack, init_word, live_defaults, protocol_probe, read_guard, read_int_attr, read_stack,
    robust_probe, scope_result, set_defaults, set_guard, set_int_attr, set_stack, update_word,
};
use vstd::prelude::*;

#[unsafe(no_mangle)]
/// # Safety
/// Input names a writable native attribute object.
#[unsafe(link_section = ".text.velc.pthread_attr_init")]
pub unsafe extern "C" fn pthread_attr_init(a: *mut ThreadAttr) -> i32 {
    unsafe { a.write(live_defaults()) };
    0
}
/// `pthread_attr_init` for `thrd_create`: a program of ISO C may have a function of that name.
/// # Safety
/// Input names a writable native attribute object.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_attr_init(a: *mut ThreadAttr) -> i32 {
    unsafe { a.write(live_defaults()) };
    0
}
core::arch::global_asm!(".hidden __velc_attr_init");
/// # Safety
/// Input names a writable native attribute object.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_getattr_default_np")]
pub unsafe extern "C" fn pthread_getattr_default_np(a: *mut ThreadAttr) -> i32 {
    unsafe {
        a.write(live_defaults());
    }
    0
}
/// # Safety
/// Input names a complete readable initialized native attribute object,
/// not mutated concurrently by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setattr_default_np(a: *const ThreadAttr) -> i32 {
    let a = unsafe { &*a };
    set_defaults(a)
}

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_attr_destroy")]
pub extern "C" fn pthread_attr_destroy(_a: *mut ThreadAttr) -> (r:i32)
    ensures r==0
{0}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_mutexattr_destroy")]
pub extern "C" fn pthread_mutexattr_destroy(_a: *mut u32) -> (r:i32)
    ensures r==0
{0}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_condattr_destroy")]
pub extern "C" fn pthread_condattr_destroy(_a: *mut u32) -> (r:i32)
    ensures r==0
{0}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_barrierattr_destroy")]
pub extern "C" fn pthread_barrierattr_destroy(_a: *mut u32) -> (r:i32)
    ensures r==0
{0}
}

macro_rules! thread_attr_getter {
    ($get:ident,$read:ident,$ty:ty) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nThe attribute is initialized and the separate output is writable."]
        pub unsafe extern "C" fn $get(a: *const ThreadAttr, out: *mut $ty) -> i32 {
            let (value, result) = $read(unsafe { &*a });
            unsafe { out.write(value) };
            result
        }
    };
}
thread_attr_getter!(pthread_attr_getguardsize, read_guard, usize);
macro_rules! thread_int_getter {
    ($get:ident,$kind:ident) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nThe native attribute is initialized and a separate output slot is writable."]
        pub unsafe extern "C" fn $get(a:*const ThreadAttr,out:*mut i32)->i32{
            let (v,r)=read_int_attr(unsafe{&*a},IntAttr::$kind);
            unsafe {out.write(v)};
            r
        }
    };
}
thread_int_getter!(pthread_attr_getdetachstate, Detach);
thread_int_getter!(pthread_attr_getinheritsched, Inherit);
thread_int_getter!(pthread_attr_getschedpolicy, Policy);
verus! {
// The caller lends an initialized, exclusive attribute to each setter.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setdetachstate(a: &mut ThreadAttr, n: i32) -> (r: i32)
    ensures r == if 0 <= n <= 1 { 0i32 } else { 22i32 },
            final(a).detach == if r == 0 { n } else { old(a).detach },
{
    set_int_attr(a, IntAttr::Detach, n)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setinheritsched(a: &mut ThreadAttr, n: i32) -> (r: i32)
    ensures r == if 0 <= n <= 1 { 0i32 } else { 22i32 },
            final(a).inherit == if r == 0 { n } else { old(a).inherit },
{
    set_int_attr(a, IntAttr::Inherit, n)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setschedpolicy(a: &mut ThreadAttr, n: i32) -> (r: i32)
    ensures r == 0, final(a).policy == n,
{
    set_int_attr(a, IntAttr::Policy, n)
}
/// The C caller provides an initialized, exclusively writable attribute.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setguardsize(a: &mut ThreadAttr, n: usize) -> (r: i32)
    ensures r == if n <= usize::MAX / 8 { 0i32 } else { 22i32 },
            final(a).guard == if r == 0 { n } else { old(a).guard },
{
    set_guard(a, n)
}
}
#[unsafe(no_mangle)]
/// # Safety
/// Both operands point to valid native objects, with writable sched_param.
pub unsafe extern "C" fn pthread_attr_getschedparam(a: *const ThreadAttr, out: *mut i32) -> i32 {
    let (value, result) = read_int_attr(unsafe { &*a }, IntAttr::Priority);
    unsafe { out.write(value) };
    result
}
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setschedparam(a: &mut ThreadAttr, param: &i32) -> (r: i32)
    ensures r == 0, final(a).priority == *param,
{
    set_int_attr(a, IntAttr::Priority, *param)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setscope(_a: *mut ThreadAttr, n: i32) -> (r: i32)
    ensures r == if n == 0 { 0i32 } else if n == 1 { 95i32 } else { 22i32 },
{
    scope_result(n)
}
}
#[unsafe(no_mangle)]
/// # Safety
/// Scope output must be writable.
pub unsafe extern "C" fn pthread_attr_getscope(_a: *const ThreadAttr, out: *mut i32) -> i32 {
    let (value, result) = get_scope();
    unsafe { out.write(value) };
    result
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized attribute and all writable outputs are valid native objects.
pub unsafe extern "C" fn pthread_attr_getstack(
    a: *const ThreadAttr,
    addr: *mut *mut u8,
    size: *mut usize,
) -> i32 {
    let (status, base, n) = get_stack(unsafe { &*a });
    if status == 0 {
        unsafe {
            size.write(n);
            addr.write(core::ptr::with_exposed_provenance_mut(base));
        }
    }
    status
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized attribute and the writable output must be valid native objects.
pub unsafe extern "C" fn pthread_attr_getstacksize(a: *const ThreadAttr, size: *mut usize) -> i32 {
    let (value, result) = read_stack(unsafe { &*a });
    unsafe { size.write(value) };
    result
}
verus! {
// The stack pointer is exposed as an address, never dereferenced here.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setstack(a: &mut ThreadAttr, addr: *mut u8, n: usize) -> (r: i32)
    ensures r == if 2048 <= n && n as int <= 2048 + (usize::MAX / 4) as int { 0i32 } else { 22i32 },
            r == 0 ==> final(a).stack == n && final(a).end as int == velc_thread::attributes::wrap_add(addr@.addr, n),
{
    set_stack(a, Some(addr as usize), n)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setstacksize(a: &mut ThreadAttr, n: usize) -> (r: i32)
    ensures r == if 2048 <= n && n as int <= 2048 + (usize::MAX / 4) as int { 0i32 } else { 22i32 },
            r == 0 ==> final(a).stack == n && final(a).end == 0,
{
    set_stack(a, None, n)
}
}

macro_rules! word_init {
    ($fn:ident, $own_section:literal) => {
        #[unsafe(no_mangle)]
        #[unsafe(link_section = $own_section)]
        #[doc = "# Safety\nThe output must name a writable 4-byte attribute."]
        pub unsafe extern "C" fn $fn(a: *mut u32) -> i32 {
            let (value, result) = init_word();
            unsafe { a.write(value) };
            result
        }
    };
}
word_init!(pthread_condattr_init, ".text.velc.pthread_condattr_init");
word_init!(pthread_mutexattr_init, ".text.velc.pthread_mutexattr_init");
word_init!(
    pthread_barrierattr_init,
    ".text.velc.pthread_barrierattr_init"
);

macro_rules! getter {
    ($fn:ident,$extract:expr) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nBoth operands must name valid native objects, with writable output."]
        pub unsafe extern "C" fn $fn(a: *const u32, out: *mut i32) -> i32 {
            let (value, result) = ($extract)(unsafe { a.read() });
            unsafe { out.write(value) };
            result
        }
    };
}
getter!(pthread_mutexattr_gettype, decode_mutex_type);
getter!(pthread_mutexattr_getrobust, decode_mutex_robust);
getter!(pthread_mutexattr_getprotocol, decode_mutex_protocol);
getter!(pthread_mutexattr_getpshared, decode_mutex_shared);
getter!(pthread_condattr_getclock, decode_cond_clock);
getter!(pthread_condattr_getpshared, decode_cond_shared);
getter!(pthread_barrierattr_getpshared, decode_barrier_shared);

// As for setguardsize, the C caller supplies an initialized, exclusive attribute.
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutexattr_settype(a: &mut u32, n: i32) -> (r: i32)
    ensures r != 0 ==> *final(a) == *old(a),
{
    update_word(a, WordAttr::Kind, n, 0)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutexattr_setpshared(a: &mut u32, n: i32) -> (r: i32)
    ensures r != 0 ==> *final(a) == *old(a),
{
    update_word(a, WordAttr::Shared, n, 0)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_condattr_setclock(a: &mut u32, n: i32) -> (r: i32)
    ensures r != 0 ==> *final(a) == *old(a),
{
    update_word(a, WordAttr::Clock, n, 0)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_condattr_setpshared(a: &mut u32, n: i32) -> (r: i32)
    ensures r != 0 ==> *final(a) == *old(a),
{
    update_word(a, WordAttr::CondShared, n, 0)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_barrierattr_setpshared(a: &mut u32, n: i32) -> (r: i32)
    ensures r != 0 ==> *final(a) == *old(a),
{
    update_word(a, WordAttr::BarrierShared, n, 0)
}
}

#[unsafe(no_mangle)]
/// # Safety
/// The attribute must be initialized and writable. PI capability is probed on a private futex.
pub unsafe extern "C" fn pthread_mutexattr_setprotocol(a: *mut u32, n: i32) -> i32 {
    let probe = protocol_probe(n);
    update_word(unsafe { &mut *a }, WordAttr::Protocol, n, probe)
}
#[unsafe(no_mangle)]
/// # Safety
/// The attribute must be initialized and exclusively writable.
pub unsafe extern "C" fn pthread_mutexattr_setrobust(a: *mut u32, n: i32) -> i32 {
    let probe = robust_probe(n);
    update_word(unsafe { &mut *a }, WordAttr::Robust, n, probe)
}

use core::ptr;
use velc_thread::rwlock::{self, Attribute, Deadline, RwLock, take};

verus! {
// For this ABI destruction is exactly a successful no-op: it is not a
// check that the application has released every live reader or waiter.
// Neither opaque object is dereferenced; raw pointer argument width and the
// named exports are checked by the independently compiled C clients.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_rwlockattr_destroy")]
pub unsafe extern "C" fn pthread_rwlockattr_destroy(_a:*mut Attribute)->(rc:i32)
    ensures rc==0
{
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_rwlock_destroy")]
pub unsafe extern "C" fn pthread_rwlock_destroy(_lock:*mut u8)->(rc:i32)
    ensures rc==0
{
    0
}

}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_init(a: *mut Attribute) -> i32 {
    // SAFETY: the caller supplies the objects required by this operation.
    unsafe { rwlock::rwlockattr_init(a) }
}

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_rwlockattr_setpshared(a: &mut Attribute, mode: i32) -> (r: i32)
    ensures r == if 0 <= mode <= 1 { 0i32 } else { 22i32 },
            final(a).reserved == old(a).reserved,
            final(a).shared == if r == 0 { mode as u32 } else { old(a).shared },
{
    rwlock::rwlockattr_setpshared(a, mode)
}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_getpshared(a: *const Attribute, out: *mut i32) -> i32 {
    // SAFETY: the caller supplies the objects required by this operation.
    unsafe { rwlock::rwlockattr_getpshared(a, out) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_init(rw: *mut RwLock, a: *const Attribute) -> i32 {
    // SAFETY: the caller supplies the objects required by this operation.
    unsafe { rwlock::rwlock_init(rw, a) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_unlock(ptr: *mut RwLock) -> i32 {
    // SAFETY: the caller supplies the objects required by this operation.
    unsafe { rwlock::rwlock_unlock(ptr) }
}

macro_rules! basic {
    ($name:ident,$write:expr,$blocking:expr) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(lock: *mut RwLock) -> i32 {
            // SAFETY: the caller gives a live lock.
            unsafe { take(lock, $write, $blocking, ptr::null()) }
        }
    };
}
basic!(__pthread_rwlock_tryrdlock, false, false);
basic!(__pthread_rwlock_trywrlock, true, false);
basic!(__pthread_rwlock_rdlock, false, true);
basic!(__pthread_rwlock_wrlock, true, true);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_timedrdlock(
    rw: *mut RwLock,
    until: *const Deadline,
) -> i32 {
    // SAFETY: the caller gives a live lock and null or a readable deadline.
    unsafe { take(rw, false, true, until) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_timedwrlock(
    rw: *mut RwLock,
    until: *const Deadline,
) -> i32 {
    // SAFETY: the caller gives a live lock and null or a readable deadline.
    unsafe { take(rw, true, true, until) }
}
core::arch::global_asm!(
    ".macro weak_rw name",
    ".hidden __pthread_rwlock_\\name",
    ".weak pthread_rwlock_\\name",
    ".set pthread_rwlock_\\name, __pthread_rwlock_\\name",
    ".endm",
    "weak_rw rdlock",
    "weak_rw wrlock",
    "weak_rw tryrdlock",
    "weak_rw trywrlock",
    "weak_rw timedrdlock",
    "weak_rw timedwrlock",
    "weak_rw unlock"
);
