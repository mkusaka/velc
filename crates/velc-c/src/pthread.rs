//! Thread entries.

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
pub extern "C" fn __pthread_key_atfork(who: i32) {
    keys::atfork(who)
}

core::arch::global_asm!(
    r#"
    .hidden __pthread_key_create
    .hidden __pthread_key_delete
    .hidden __pthread_key_atfork
    .hidden __velc_tsd_get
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
use vstd::{
    prelude::*,
    raw_ptr::{IsExposed, PointsTo, ptr_mut_write, with_exposed_provenance},
};

// As for malloc, only zero-sized permissions may follow the C arguments (U3).
const _: () = {
    assert!(size_of::<Tracked<IsExposed>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<ThreadAttr>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<Attribute>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<u32>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<i32>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<usize>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<*mut u8>>>() == 0);
};

verus! {
// The store needs only the caller's slot, for any returned image.
#[inline(always)]
fn write_defaults(a: *mut ThreadAttr, image: ThreadAttr, Tracked(p): Tracked<&mut PointsTo<ThreadAttr>>) -> (r: i32)
    requires old(p).ptr() == a,
    ensures r == 0, final(p).ptr() == a, final(p).is_init(), final(p).value() == image,
{
    ptr_mut_write(a, Tracked(p), image);
    0
}

/// The caller lends exclusive storage at `a`, possibly uninitialized. The
/// startup environment supplies the exposed program-header address (E7).
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_attr_init")]
pub extern "C" fn pthread_attr_init(a: *mut ThreadAttr, Tracked(p): Tracked<&mut PointsTo<ThreadAttr>>,
    headers: Tracked<IsExposed>) -> (r: i32)
    requires old(p).ptr() == a,
    ensures r == 0, final(p).ptr() == a, final(p).is_init(),
            final(p).value().stack >= 131072, final(p).value().end == 0,
            final(p).value().detach == 0, final(p).value().inherit == 0,
            final(p).value().policy == 0, final(p).value().priority == 0,
            final(p).value().reserved@ == seq![0i32,0,0,0],
{
    write_defaults(a, live_defaults(headers), Tracked(p))
}
}
/// `pthread_attr_init` for `thrd_create`: a program of ISO C may have a function of that name.
/// # Safety
/// Input names a writable native attribute object.
#[allow(improper_ctypes_definitions)]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_attr_init(a: *mut ThreadAttr, headers: Tracked<IsExposed>) -> i32 {
    unsafe { a.write(live_defaults(headers)) };
    0
}
core::arch::global_asm!(".hidden __velc_attr_init");

verus! {
/// As for pthread_attr_init, the caller lends the slot and startup exposes the headers.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_getattr_default_np")]
pub extern "C" fn pthread_getattr_default_np(a: *mut ThreadAttr, Tracked(p): Tracked<&mut PointsTo<ThreadAttr>>,
    headers: Tracked<IsExposed>) -> (r: i32)
    requires old(p).ptr() == a,
    ensures r == 0, final(p).ptr() == a, final(p).is_init(),
            final(p).value().stack >= 131072, final(p).value().end == 0,
            final(p).value().detach == 0, final(p).value().inherit == 0,
            final(p).value().policy == 0, final(p).value().priority == 0,
            final(p).value().reserved@ == seq![0i32,0,0,0],
{
    write_defaults(a, live_defaults(headers), Tracked(p))
}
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

verus! {
// The caller lends the initialized input and a separate writable slot. Only
// the erased permission is borrowed mutably: the slot need not have a value.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_getguardsize(a: &ThreadAttr, out: *mut usize, Tracked(p): Tracked<&mut PointsTo<usize>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.guard_size,
{
    let (value, result) = read_guard(a);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_getdetachstate(a: &ThreadAttr, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.detach,
{
    let (value, result) = read_int_attr(a, IntAttr::Detach);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_getinheritsched(a: &ThreadAttr, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.inherit,
{
    let (value, result) = read_int_attr(a, IntAttr::Inherit);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_getschedpolicy(a: &ThreadAttr, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.policy,
{
    let (value, result) = read_int_attr(a, IntAttr::Policy);
    ptr_mut_write(out, Tracked(p), value);
    result
}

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
            final(a).guard_size == if r == 0 { n } else { old(a).guard_size },
{
    set_guard(a, n)
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_getschedparam(a: &ThreadAttr, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.priority,
{
    let (value, result) = read_int_attr(a, IntAttr::Priority);
    ptr_mut_write(out, Tracked(p), value);
    result
}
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
    ensures (r == 0) == (n == 0), // PTHREAD_SCOPE_SYSTEM
        (r == 95) == (n == 1),   // ENOTSUP for PTHREAD_SCOPE_PROCESS
        (r == 22) == (n != 0 && n != 1), // EINVAL for an unknown scope
{
    scope_result(n)
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_getscope(_a: *const ThreadAttr, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == 0,
{
    let (value, result) = get_scope();
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_getstack(
    a: &ThreadAttr, addr: *mut *mut u8, size: *mut usize,
    Tracked(pa): Tracked<&mut PointsTo<*mut u8>>, Tracked(ps): Tracked<&mut PointsTo<usize>>,
) -> (r: i32)
    requires old(pa).ptr() == addr, old(ps).ptr() == size,
    ensures r == if a.end == 0 { 22i32 } else { 0i32 },
            final(pa).ptr() == addr, final(ps).ptr() == size,
            r != 0 ==> *final(pa) == *old(pa) && *final(ps) == *old(ps),
            r == 0 ==> final(ps).is_init() && final(ps).value() == a.stack && final(pa).is_init()
                && final(pa).value()@.addr as int == if a.end >= a.stack { a.end as int - a.stack as int }
                    else { a.end as int - a.stack as int + usize::MAX as int + 1 },
{
    let (status, base, n) = get_stack(a);
    if status == 0 {
        ptr_mut_write(size, Tracked(ps), n);
        proof { broadcast use vstd::raw_ptr::group_raw_ptr_axioms; }
        let stack = with_exposed_provenance::<u8>(base, Tracked(IsExposed::null()));
        ptr_mut_write(addr, Tracked(pa), stack);
    }
    status
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_getstacksize(a: &ThreadAttr, size: *mut usize, Tracked(p): Tracked<&mut PointsTo<usize>>) -> (r: i32)
    requires old(p).ptr() == size,
    ensures r == 0, final(p).ptr() == size, final(p).is_init(), final(p).value() == a.stack,
{
    let (value, result) = read_stack(a);
    ptr_mut_write(size, Tracked(p), value);
    result
}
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

verus! {
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutexattr_gettype(a: &u32, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() as int == *a % 4,
{
    let (value, result) = decode_mutex_type(*a);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutexattr_getrobust(a: &u32, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() as int == (*a / 4) % 2,
{
    let (value, result) = decode_mutex_robust(*a);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutexattr_getprotocol(a: &u32, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() as int == (*a / 8) % 2,
{
    let (value, result) = decode_mutex_protocol(*a);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutexattr_getpshared(a: &u32, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() as int == (*a / 128) % 2,
{
    let (value, result) = decode_mutex_shared(*a);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_condattr_getclock(a: &u32, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() as int == *a % 0x80000000,
{
    let (value, result) = decode_cond_clock(*a);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_condattr_getpshared(a: &u32, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() as int == *a / 0x80000000,
{
    let (value, result) = decode_cond_shared(*a);
    ptr_mut_write(out, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_barrierattr_getpshared(a: &u32, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == if *a == 0 { 0i32 } else { 1i32 },
{
    let (value, result) = decode_barrier_shared(*a);
    ptr_mut_write(out, Tracked(p), value);
    result
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_condattr_init")]
pub extern "C" fn pthread_condattr_init(a: *mut u32, Tracked(p): Tracked<&mut PointsTo<u32>>) -> (r: i32)
    requires old(p).ptr() == a,
    ensures r == 0, final(p).ptr() == a, final(p).is_init(), final(p).value() == 0,
{
    let (value, result) = init_word();
    ptr_mut_write(a, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_mutexattr_init")]
pub extern "C" fn pthread_mutexattr_init(a: *mut u32, Tracked(p): Tracked<&mut PointsTo<u32>>) -> (r: i32)
    requires old(p).ptr() == a,
    ensures r == 0, final(p).ptr() == a, final(p).is_init(), final(p).value() == 0,
{
    let (value, result) = init_word();
    ptr_mut_write(a, Tracked(p), value);
    result
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_barrierattr_init")]
pub extern "C" fn pthread_barrierattr_init(a: *mut u32, Tracked(p): Tracked<&mut PointsTo<u32>>) -> (r: i32)
    requires old(p).ptr() == a,
    ensures r == 0, final(p).ptr() == a, final(p).is_init(), final(p).value() == 0,
{
    let (value, result) = init_word();
    ptr_mut_write(a, Tracked(p), value);
    result
}
}

// As for setguardsize, the C caller supplies an initialized, exclusive attribute.
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutexattr_settype(a: &mut u32, n: i32) -> (r: i32)
    ensures r == if 0 <= n <= 2 { 0i32 } else { 22i32 },
            *final(a) == if r == 0 { (*old(a) & !3u32) | ((n as u32) & 3) } else { *old(a) },
{
    update_word(a, WordAttr::Kind, n, 0)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutexattr_setpshared(a: &mut u32, n: i32) -> (r: i32)
    ensures r == if 0 <= n <= 1 { 0i32 } else { 22i32 },
            *final(a) == if r == 0 { (*old(a) & !128u32) | (((n as u32) << 7) & 128) } else { *old(a) },
{
    update_word(a, WordAttr::Shared, n, 0)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_condattr_setclock(a: &mut u32, n: i32) -> (r: i32)
    ensures r == if n >= 0 && n != 2 && n != 3 { 0i32 } else { 22i32 },
            *final(a) == if r == 0 { (*old(a) & !0x7fff_ffffu32) | ((n as u32) & 0x7fff_ffff) } else { *old(a) },
{
    update_word(a, WordAttr::Clock, n, 0)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_condattr_setpshared(a: &mut u32, n: i32) -> (r: i32)
    ensures r == if 0 <= n <= 1 { 0i32 } else { 22i32 },
            *final(a) == if r == 0 { (*old(a) & !0x8000_0000u32) | (((n as u32) << 31) & 0x8000_0000) } else { *old(a) },
{
    update_word(a, WordAttr::CondShared, n, 0)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_barrierattr_setpshared(a: &mut u32, n: i32) -> (r: i32)
    ensures r == if 0 <= n <= 1 { 0i32 } else { 22i32 },
            *final(a) == if r == 0 { (n as u32) << 31 } else { *old(a) },
{
    update_word(a, WordAttr::BarrierShared, n, 0)
}
}

#[unsafe(no_mangle)]
/// The caller lends an initialized attribute. Only the private probe uses the kernel.
pub extern "C" fn pthread_mutexattr_setprotocol(a: &mut u32, n: i32) -> i32 {
    let probe = protocol_probe(n);
    update_word(a, WordAttr::Protocol, n, probe)
}
#[unsafe(no_mangle)]
/// The caller lends an initialized attribute, separate from the probe's local outputs.
pub extern "C" fn pthread_mutexattr_setrobust(a: &mut u32, n: i32) -> i32 {
    let probe = robust_probe(n);
    update_word(a, WordAttr::Robust, n, probe)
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

verus! {
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_rwlockattr_init(a: *mut Attribute, Tracked(p): Tracked<&mut PointsTo<Attribute>>) -> (r: i32)
    requires old(p).ptr() == a,
    ensures r == 0, final(p).ptr() == a, final(p).is_init(),
            final(p).value().shared == 0, final(p).value().reserved == 0,
{
    ptr_mut_write(a, Tracked(p), rwlock::fresh_attribute());
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_rwlockattr_setpshared(a: &mut Attribute, mode: i32) -> (r: i32)
    ensures r == if 0 <= mode <= 1 { 0i32 } else { 22i32 },
            final(a).reserved == old(a).reserved,
            final(a).shared == if r == 0 { mode as u32 } else { old(a).shared },
{
    rwlock::rwlockattr_setpshared(a, mode)
}
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_rwlockattr_getpshared(a: &Attribute, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(),
            final(p).value() as int == if a.shared <= 2147483647 { a.shared as int } else { a.shared as int - 4294967296 },
{
    ptr_mut_write(out, Tracked(p), rwlock::shared_value(a));
    0
}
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
