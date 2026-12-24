#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::{c_char, c_void},
    sync::atomic::{AtomicU32, Ordering},
};
use vstd::prelude::*;

unsafe extern "C" {
    static __velc_xid_mode: AtomicU32;
    fn __errno_location() -> *mut i32;
}

verus! {
fn number(op: u8) -> (r: usize)
    requires op <= 3
    ensures
        op == 0 ==> r == 105,
        op == 1 ==> r == 106,
        op == 2 ==> r == 116,
        op == 3 ==> r == 161,
{
    match op {
        0 => 105,
        1 => 106,
        2 => 116,
        _ => 161,
    }
}

#[derive(Clone, Copy)]
enum ReadId {
    User,
    Group,
}

#[inline(always)]
fn read_number(kind: ReadId) -> (r: usize)
    ensures
        r == match kind { ReadId::User => 118usize, ReadId::Group => 120usize },
{
    match kind {
        ReadId::User => 118,
        ReadId::Group => 120,
    }
}

enum CapabilityQuery {
    Read,
}

#[inline(always)]
fn capability_number(query: CapabilityQuery) -> (r: usize)
    ensures r == 125,
{
    match query {
        CapabilityQuery::Read => 125,
    }
}

fn outcome(raw: usize) -> (r: (i32,i32))
    ensures raw >= usize::MAX - 4094 ==> r.0 == -1 && 1 <= r.1 <= 4095 &&
            raw as int + r.1 as int == usize::MAX as int + 1,
            raw < usize::MAX - 4094 ==> r == (0i32,0i32),
{
    if raw >= usize::MAX - 4094 {
        (-1, (usize::MAX - raw + 1) as i32)
    } else {
        (0,0)
    }
}

fn acquire(mode: u32) -> (e:i32)
    ensures e == if mode == 0 {0i32} else if mode == 1 {11i32} else {95i32}
{
    if mode == 0 {0} else if mode == 1 {11} else {95}
}
}

fn raw(n: usize, a: usize, b: usize) -> usize {
    let result;
    unsafe {
        #[cfg(target_arch = "x86_64")] asm!("syscall", inlateout("rax") n => result,
             in("rdi") a, in("rsi") b, lateout("rcx") _, lateout("r11") _,
             options(nostack)); #[cfg(target_arch = "aarch64")] { result = crate::arch::syscall(crate::arch::Word::word(n), crate::arch::Word::word(a), crate::arch::Word::word(b), 0, 0, 0, 0) as _; }
    }
    result
}

fn result(call: usize) -> i32 {
    let (value, error) = outcome(call);
    if error != 0 {
        unsafe { __errno_location().write(error) }
    }
    value
}

fn identity(op: u8, first: usize, second: usize) -> i32 {
    // 0: still single-threaded; 1: OS command in progress;
    // 2: thread creation was attempted in this process. Never silently
    // apply a process-wide POSIX request to just the calling Linux task.
    let mode = unsafe { &__velc_xid_mode };
    if let Err(previous) = mode.compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire) {
        unsafe { __errno_location().write(acquire(previous)) }
        return -1;
    }
    let ret = raw(number(op), first, second);
    mode.store(0, Ordering::Release);
    result(ret)
}

#[unsafe(no_mangle)]
pub extern "C" fn setuid(uid: u32) -> i32 {
    identity(0, uid as usize, 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn setgid(gid: u32) -> i32 {
    identity(1, gid as usize, 0)
}

/// # Safety
/// With a valid count, the list denotes that many readable gid_t entries.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setgroups(count: usize, list: *const u32) -> i32 {
    identity(2, count, list.addr())
}

/// # Safety
/// The path is a readable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn chroot(path: *const c_char) -> i32 {
    // Library-managed native threads share the Linux fs context.
    result(raw(number(3), path.addr(), 0))
}

// One Linux snapshot syscall for all three IDs. The caller's pointers are
// never dereferenced in Rust; the kernel owns write order, partial failures
// and EFAULT. The read-only route is independent of the setter interlock.
#[inline(always)]
fn read_res_ids(kind: ReadId, real_out: *mut u32, effective: *mut u32, saved: *mut u32) -> i32 {
    let call;
    unsafe {
        #[cfg(target_arch = "x86_64")] asm!("syscall", inlateout("rax") read_number(kind) => call,
             in("rdi") real_out.addr(), in("rsi") effective.addr(), in("rdx") saved.addr(),
             lateout("rcx") _, lateout("r11") _, options(nostack)); #[cfg(target_arch = "aarch64")] { call = crate::arch::syscall(crate::arch::Word::word(read_number(kind)), crate::arch::Word::word(real_out.addr()), crate::arch::Word::word(effective.addr()), crate::arch::Word::word(saved.addr()), 0, 0, 0) as _; }
    }
    result(call)
}

/// # Safety
/// Nonnull output pointers must designate writable C uid_t objects for a
/// successful call. Outputs may alias; Linux handles ordering and EFAULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getresuid(
    real_out: *mut u32,
    effective: *mut u32,
    saved: *mut u32,
) -> i32 {
    read_res_ids(ReadId::User, real_out, effective, saved)
}

/// # Safety
/// Nonnull output pointers must designate writable C gid_t objects for a
/// successful call. Outputs may alias; Linux handles ordering and EFAULT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getresgid(
    real_out: *mut u32,
    effective: *mut u32,
    saved: *mut u32,
) -> i32 {
    read_res_ids(ReadId::Group, real_out, effective, saved)
}

// Linux owns version negotiation, pointer validation and record writes.
/// # Safety
/// Use Linux capability header/data objects of the chosen ABI version. All
/// pointer validation and partial output semantics belong to the kernel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn capget(header: *mut c_void, data: *mut c_void) -> i32 {
    result(raw(
        capability_number(CapabilityQuery::Read),
        header.addr(),
        data.addr(),
    ))
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
