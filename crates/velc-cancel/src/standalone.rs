#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Cancellable syscall entry shared by every cancellation point.
//!
//! This member stays free of the thread runtime so that a program which never
//! creates or cancels a thread does not link it. The runtime publishes its
//! exit routine in `__velc_cancel_exit` before it can post any request.
//!
//! Trust boundary: the interruption protocol between the gate, the signal
//! handler and the kernel is machine and ABI behaviour, not a proved fact.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    sync::atomic::{AtomicU8, AtomicU32, AtomicUsize, Ordering::*},
};
use vstd::prelude::*;

const PENDING: usize = 60;
const DISABLE: usize = 64;
const ASYNCHRONOUS: usize = 65;
const CLOSE: usize = 3;

verus! {
/// Disabled threads never act; close in a masked thread must not either,
/// because its descriptor would be left in an unknown state.
#[inline(always)]
fn bypass(mode:u8,close:bool)->(r:bool)
    ensures r==(mode==1 || (mode!=0 && close)),
{ mode==1 || (mode!=0 && close) }

/// An interrupted wait is cancelled even when the signal arrived outside the
/// gate. A close that was interrupted has already released its descriptor.
#[inline(always)]
fn interrupted(result:usize,close:bool,pending:u32,mode:u8)->(r:bool)
    ensures r==(result as int==usize::MAX as int-3 && !close && pending!=0 && mode!=1),
{ result==usize::MAX-3 && !close && pending!=0 && mode!=1 }

/// Whether a due request ends the thread. A masked thread instead gets one
/// ECANCELED result and is disabled from then on.
#[inline(always)]
fn terminates(mode:u8,asynchronous:u8)->(r:bool)
    ensures r==(mode==0 || asynchronous!=0),
{ mode==0 || asynchronous!=0 }
}

#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("gate_x86_64.S"));
#[cfg(target_arch = "aarch64")]
global_asm!(include_str!("gate_aarch64.S"));
global_asm!(
    ".hidden __velc_syscall_cp",
    ".hidden __velc_cancel",
    ".hidden __velc_cancel_exit"
);

unsafe extern "C" {
    fn __velc_cp_gate(
        pending: *const AtomicU32,
        number: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
}

/// Address of the runtime's `fn(usize) -> !`, or zero while no request exists.
#[unsafe(no_mangle)]
static __velc_cancel_exit: AtomicUsize = AtomicUsize::new(0);

struct State {
    pending: &'static AtomicU32,
    disable: &'static AtomicU8,
    asynchronous: &'static AtomicU8,
}
#[inline(always)]
fn state() -> State {
    // SAFETY: the calling thread's own record outlives every use here.
    unsafe {
        let record: *mut u8;
        #[cfg(target_arch = "x86_64")]
        asm!("mov {}, fs:[0]", out(reg) record, options(nostack, readonly, preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            record = arch::thread_record();
        }
        State {
            pending: &*record.add(PENDING).cast(),
            disable: &*record.add(DISABLE).cast(),
            asynchronous: &*record.add(ASYNCHRONOUS).cast(),
        }
    }
}

/// # Safety
/// The arguments satisfy the memory contract of the selected operation.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn direct(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let out;
    // SAFETY: forwarded from the caller.
    unsafe {
        asm!("syscall", inlateout("rax") n => out, in("rdi") a, in("rsi") b, in("rdx") c,
             in("r10") d, in("r8") e, in("r9") f, lateout("rcx") _, lateout("r11") _,
             options(nostack));
    }
    out
}

/// Issue an operation, named by its x86_64 number, as a cancellation point.
///
/// # Safety
/// The arguments satisfy the memory contract of the selected operation, and
/// the caller tolerates its frame being abandoned by a cancelled thread.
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
    let own = state();
    let close = op == CLOSE;
    if bypass(own.disable.load(Relaxed), close) {
        // SAFETY: forwarded from the caller.
        #[cfg(target_arch = "x86_64")]
        return unsafe { direct(op, a, b, c, d, e, f) };
        // SAFETY: forwarded from the caller.
        #[cfg(target_arch = "aarch64")]
        return unsafe { arch::syscall(op, a, b, c, d, e, f) };
    }
    // SAFETY: forwarded from the caller; the pending word is our own record.
    #[cfg(target_arch = "x86_64")]
    let result = unsafe { __velc_cp_gate(own.pending, op, a, b, c, d, e, f) };
    // SAFETY: as above.
    #[cfg(target_arch = "aarch64")]
    let result = unsafe {
        arch::syscall_through(
            |n, a, b, c, d, e, f| __velc_cp_gate(own.pending, n, a, b, c, d, e, f),
            op,
            a,
            b,
            c,
            d,
            e,
            f,
        )
    };
    if interrupted(
        result,
        close,
        own.pending.load(SeqCst),
        own.disable.load(Relaxed),
    ) {
        return __velc_cancel();
    }
    result
}

/// Act on a due request of the calling thread.
#[unsafe(no_mangle)]
extern "C" fn __velc_cancel() -> usize {
    let own = state();
    if terminates(own.disable.load(Relaxed), own.asynchronous.load(Relaxed)) {
        let exit = __velc_cancel_exit.load(Acquire);
        if exit != 0 {
            // SAFETY: only the thread runtime stores here, always this type.
            let exit: extern "C" fn(usize) -> ! = unsafe { core::mem::transmute(exit) };
            exit(usize::MAX);
        }
    }
    own.disable.store(1, Relaxed);
    0usize.wrapping_sub(125)
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
