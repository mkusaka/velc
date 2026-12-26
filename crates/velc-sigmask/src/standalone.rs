#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::mem::{align_of, size_of};
use vstd::prelude::*;

#[repr(C)]
pub struct SigSet {
    words: [u64; 16],
}

const _: () = {
    assert!(size_of::<SigSet>() == 128);
    assert!(align_of::<SigSet>() == 8);
};

const SETMASK: usize = 2;
const KERNEL_BYTES: usize = 8;

verus! {
const RESERVED: u64 = 0x0000_0003_8000_0000;

#[inline(always)]
fn empty_word() -> (r: u64)
    ensures r == 0,
{
    0
}

#[inline(always)]
fn app_signals() -> (r: u64)
    ensures r == !RESERVED, r & RESERVED == 0, r | RESERVED == u64::MAX,
{
    let r = !RESERVED;
    assert(r & RESERVED == 0 && r | RESERVED == u64::MAX) by (bit_vector)
        requires r == !RESERVED;
    r
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn status_signal(sig: i32) -> (r: bool)
    ensures r <==> 1 <= sig <= 64,
{
    1 <= sig && sig <= 64
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn mutable_signal(sig: i32) -> (r: bool)
    ensures r <==> (1 <= sig <= 64 && !(32 <= sig <= 34)),
{
    (1 <= sig && sig <= 31) || (35 <= sig && sig <= 64)
}

#[inline(always)]
fn signal_index(sig: i32) -> (r: u32)
    requires 1 <= sig <= 64,
    ensures r < 64, r as int + 1 == sig as int,
{
    (sig - 1) as u32
}

#[inline(always)]
fn insert(word: u64, sig: i32) -> (r: u64)
    requires 1 <= sig <= 64 && !(32 <= sig <= 34),
    ensures r == word | (1u64 << ((sig - 1) as u32)),
{
    word | (1u64 << signal_index(sig))
}

#[inline(always)]
fn remove(word: u64, sig: i32) -> (r: u64)
    requires 1 <= sig <= 64 && !(32 <= sig <= 34),
    ensures r == word & !(1u64 << ((sig - 1) as u32)),
{
    word & !(1u64 << signal_index(sig))
}

#[inline(always)]
fn contains(word: u64, sig: i32) -> (r: bool)
    requires 1 <= sig <= 64,
    ensures r <==> (word & (1u64 << ((sig - 1) as u32))) != 0,
{
    (word & (1u64 << signal_index(sig))) != 0
}

#[inline(always)]
fn public_word(word: u64) -> (r: u64)
    ensures r == word & !RESERVED, r & RESERVED == 0,
{
    let r = word & app_signals();
    assert(r & RESERVED == 0) by (bit_vector) requires r == word & !RESERVED;
    r
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn valid_how(how: i32, has_set: bool) -> (r: bool)
    ensures r <==> (!has_set || 0 <= how <= 2),
{
    !has_set || (how >= 0 && how <= 2)
}

#[inline(always)]
fn unite(left: u64, right: u64) -> (result: u64)
    ensures result == left | right,
{
    left | right
}

#[inline(always)]
fn intersect(left: u64, right: u64) -> (result: u64)
    ensures result == left & right,
{
    left & right
}

#[inline(always)]
fn is_empty(word: u64) -> (result: i32)
    ensures result == if word == 0 { 1i32 } else { 0i32 },
{
    (word == 0) as i32
}

#[inline(always)]
fn status_code(error: i32) -> (result: i32)
    ensures result == if error == 0 { 0i32 } else { -1i32 },
{
    if error == 0 { 0 } else { -1 }
}

#[inline(always)]
fn errno_code(raw: usize) -> (r: i32)
    ensures if raw >= usize::MAX - 4094 {
        1 <= r <= 4095 && raw as int + r as int == usize::MAX as int + 1
    } else { r == 0 },
{
    if raw >= usize::MAX - 4094 { (usize::MAX - raw + 1) as i32 } else { 0 }
}
}

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}

#[inline(always)]
unsafe fn sys(num: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let ret;
    // SAFETY: Each wrapper supplies the syscall's calling contract and valid
    // buffer lengths. Syscalls may read or write memory; do not declare nomem.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax") num => ret, in("rdi") a, in("rsi") b,
             in("rdx") c, in("r10") d, lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            ret = crate::arch::syscall(
                crate::arch::Word::word(num),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                0,
                0,
            ) as _;
        }
    }
    ret
}

#[inline(always)]
unsafe fn word(set: *const SigSet) -> u64 {
    // C sigset operations on x86-64 only need the initialized low word.
    unsafe { set.cast::<u64>().read() }
}

#[inline(always)]
unsafe fn write_word(set: *mut SigSet, value: u64) {
    unsafe { set.cast::<u64>().write(value) }
}

#[inline(always)]
fn posix_result(err: i32) -> i32 {
    if err != 0 {
        // SAFETY: startup owns and initialized the calling thread's errno.
        unsafe { __errno_location().write(err) };
    }
    status_code(err)
}

/// # Safety
/// Set must point to a writable public signal set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigemptyset(set: *mut SigSet) -> i32 {
    unsafe { write_word(set, empty_word()) };
    0
}

/// # Safety
/// Set must point to a writable public signal set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigfillset(set: *mut SigSet) -> i32 {
    unsafe { write_word(set, app_signals()) };
    0
}

/// # Safety
/// For a valid signal, set must point to a writable public signal set with its low word initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigaddset(set: *mut SigSet, sig: i32) -> i32 {
    if !mutable_signal(sig) {
        return posix_result(22);
    }
    unsafe { write_word(set, insert(word(set), sig)) };
    0
}

/// # Safety
/// For a valid signal, set must point to a writable public signal set with its low word initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigdelset(set: *mut SigSet, sig: i32) -> i32 {
    if !mutable_signal(sig) {
        return posix_result(22);
    }
    unsafe { write_word(set, remove(word(set), sig)) };
    0
}

/// # Safety
/// For an in-range signal, set must point to a readable public signal set with its low word initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigismember(set: *const SigSet, sig: i32) -> i32 {
    if status_signal(sig) {
        contains(unsafe { word(set) }, sig) as i32
    } else {
        0
    }
}

/// # Safety
/// Destination is writable and source low words must be initialized; exact
/// aliasing with either source is supported.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigorset(
    dest: *mut SigSet,
    left: *const SigSet,
    right: *const SigSet,
) -> i32 {
    unsafe {
        let result = unite(word(left), word(right));
        write_word(dest, result);
    }
    0
}

/// # Safety
/// Destination is writable and source low words must be initialized; exact
/// aliasing with either source is supported.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigandset(
    dest: *mut SigSet,
    left: *const SigSet,
    right: *const SigSet,
) -> i32 {
    unsafe {
        let result = intersect(word(left), word(right));
        write_word(dest, result);
    }
    0
}

/// # Safety
/// Source low word must be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigisemptyset(set: *const SigSet) -> i32 {
    is_empty(unsafe { word(set) })
}

/// # Safety
/// Set must identify a writable public signal set; Linux writes only its low word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigpending(set: *mut SigSet) -> i32 {
    posix_result(errno_code(unsafe {
        sys(127, set as usize, KERNEL_BYTES, 0, 0)
    }))
}

#[inline]
unsafe fn apply_mask(how: i32, set: *const SigSet, old: *mut SigSet) -> i32 {
    if !valid_how(how, !set.is_null()) {
        return 22;
    }
    let raw = unsafe { sys(14, how as usize, set as usize, old as usize, KERNEL_BYTES) };
    let error = errno_code(raw);
    if error == 0 && !old.is_null() {
        // Linux wrote exactly the low word; exclude POSIX-thread internals
        // from the public output of the wrapper without modifying any tail.
        unsafe { write_word(old, public_word(word(old))) };
    }
    error
}

/// # Safety
/// Nonnull buffers must be a readable initialized mask and writable old mask,
/// respectively, nonoverlapping as required by the C interface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_sigmask(how: i32, set: *const SigSet, old: *mut SigSet) -> i32 {
    unsafe { apply_mask(how, set, old) }
}

/// # Safety
/// Nonnull buffers must be a readable initialized mask and writable old mask,
/// respectively, nonoverlapping as required by the C interface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigprocmask(how: i32, set: *const SigSet, old: *mut SigSet) -> i32 {
    posix_result(unsafe { apply_mask(how, set, old) })
}

#[unsafe(no_mangle)]
pub extern "C" fn kill(pid: i32, sig: i32) -> i32 {
    // Kernel checks process selection, permission, and signal number, including
    // the special sig == 0 probe. Do not prefilter as in sigset manipulation.
    posix_result(errno_code(unsafe {
        sys(62, pid as usize, sig as usize, 0, 0)
    }))
}

#[repr(C)]
pub union SigVal {
    integer: i32,
    pointer: *mut core::ffi::c_void,
}
// The ABI union is passed/copied as a union, not evaluated as a u64. A
// caller who initializes only the int need not initialize pointer padding.
#[repr(C)]
struct QueueInfo {
    head: QueueHead,
    value: SigVal,
    tail: [u64; 12],
}
const _: () = assert!(
    size_of::<SigVal>() == 8
        && align_of::<SigVal>() == 8
        && size_of::<QueueInfo>() == 128
        && align_of::<QueueInfo>() == 8
        && core::mem::offset_of!(QueueInfo, value) == 24
        && core::mem::offset_of!(QueueInfo, tail) == 32
);

verus! {
#[repr(C)]
struct QueueHead {
    signo:i32,
    errno:i32,
    action:i32,
    align:i32,
    sender:i32,
    uid:u32,
}
fn queue_head(signal:i32,pid:i32,uid:u32)->(h:QueueHead)
    ensures h.signo==signal && h.errno==0 && h.action==-1 &&
            h.align==0 && h.sender==pid && h.uid==uid
{QueueHead{signo:signal,errno:0,action:-1,align:0,sender:pid,uid}}

fn queue_word(value:i32)->(r:usize)
    ensures r as int==if value>=0 {value as int}else{usize::MAX as int+value as int+1}
{if value>=0{value as usize}else{usize::MAX-((-1i64-value as i64) as usize)}}

fn queue_args(pid:i32,sig:i32,record:usize)->(r:[usize;4])
    ensures r[0] as int==if pid>=0{pid as int}else{usize::MAX as int+pid as int+1},
        r[1] as int==if sig>=0{sig as int}else{usize::MAX as int+sig as int+1},
        r[2]==record && r[3]==0
{[queue_word(pid),queue_word(sig),record,0]}
}

#[unsafe(no_mangle)]
pub extern "C" fn sigqueue(pid: i32, sig: i32, value: SigVal) -> i32 {
    // As with raise, the snapshot is the exact kernel word, including
    // implementation-reserved signals. A failed snapshot never sends.
    let uid = unsafe { sys(102, 0, 0, 0, 0) } as u32;
    let mut saved = 0u64;
    let app = app_signals();
    let error = errno_code(unsafe {
        sys(
            14,
            0,
            (&raw const app).expose_provenance(),
            (&raw mut saved).expose_provenance(),
            KERNEL_BYTES,
        )
    });
    if error != 0 {
        return posix_result(error);
    }
    let sender = unsafe { sys(39, 0, 0, 0, 0) } as i32;
    let info = QueueInfo {
        head: queue_head(sig, sender, uid),
        value,
        tail: [0; 12],
    };
    let [a, b, c, d] = queue_args(pid, sig, (&raw const info).expose_provenance());
    let result = posix_result(errno_code(unsafe { sys(129, a, b, c, d) }));
    let _ = unsafe {
        sys(
            14,
            SETMASK,
            (&raw const saved).expose_provenance(),
            0,
            KERNEL_BYTES,
        )
    };
    result
}

#[unsafe(no_mangle)]
pub extern "C" fn raise(sig: i32) -> i32 {
    // Save and restore the exact kernel mask, not its filtered public view.
    // The temporary app mask defers delivery until the original mask returns.
    let mut old = 0_u64;
    let app = app_signals();
    let saved = errno_code(unsafe {
        sys(
            14,
            0,
            (&app as *const u64) as usize,
            (&mut old as *mut u64) as usize,
            KERNEL_BYTES,
        )
    });
    if saved != 0 {
        return posix_result(saved);
    }
    let tid = unsafe { sys(186, 0, 0, 0, 0) };
    let result = posix_result(errno_code(unsafe { sys(200, tid, sig as usize, 0, 0) }));
    let _ = unsafe { sys(14, SETMASK, (&old as *const u64) as usize, 0, KERNEL_BYTES) };
    result
}

verus! {
// The lowest three kernel real-time numbers are private to this ABI, not
// application slots. Keep the public bounds on the actual call path.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __libc_current_sigrtmin() -> (r:i32)
    ensures r==35, r==32+3, 1<=r<=64, !(32<=r<=34),
{35}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __libc_current_sigrtmax() -> (r:i32)
    ensures r==64, 1<=r<=64, r as int-35+1==30, !(32<=r<=34),
{64}
}

verus! {
fn group_target(pgrp:i32)->(r:Option<i32>)
    ensures r.is_some() <==> pgrp>=0,
            r.is_some() ==> r.unwrap() as int == -(pgrp as int)
{
    if pgrp<0 {None} else {Some(-pgrp)}
}
}

#[unsafe(no_mangle)]
pub extern "C" fn killpg(pgrp: i32, sig: i32) -> i32 {
    match group_target(pgrp) {
        Some(pid) => kill(pid, sig),
        None => posix_result(22),
    }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/sigmask.rs"]
mod bounded;
