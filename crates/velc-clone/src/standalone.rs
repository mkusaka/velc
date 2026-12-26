#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! The public `clone` wrapper. A child with its own memory gets a consistent
//! single-threaded runtime state, like `_Fork`. With CLONE_VM the child runs
//! in the restricted context that `vfork` would provide.
use core::ffi::c_void;
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;

#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(include_str!("clone_aarch64.S"));
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("clone.S"));
core::arch::global_asm!(".hidden __velc_after_fork, __velc_abort_fork_gate");

type Start = unsafe extern "C" fn(*mut c_void) -> i32;
unsafe extern "C" {
    fn __velc_clone_raw(
        start: Start,
        stack: *mut c_void,
        flags: i32,
        arg: *mut c_void,
        parent: usize,
        tls: usize,
        child: usize,
    ) -> usize;
    /// Rebuild the calling task's runtime record as the only thread.
    fn __velc_after_fork();
    /// Hold or release the lock of `abort`; every signal is blocked.
    fn __velc_abort_fork_gate(before: bool);
}

verus! {
/// Which optional variadic words the flags make meaningful: the first one
/// (CLONE_PIDFD, PARENT_SETTID or CHILD_SETTID) and the last two
/// (CLONE_CHILD_SETTID). None rejects flags that need a libc thread record
/// (CLONE_THREAD, SETTLS or CHILD_CLEARTID) and a null stack.
fn plan(flags: u32, stack: usize) -> (r: Option<(bool, bool)>)
    ensures
        r.is_none() == (flags & 0x0029_0000 != 0 || stack == 0),
        r.is_some() ==> r.unwrap().0 == (flags & 0x0110_1000 != 0)
            && r.unwrap().1 == (flags & 0x0100_0000 != 0),
{
    if flags & 0x0029_0000 != 0 || stack == 0 {
        None
    } else {
        Some((flags & 0x0110_1000 != 0, flags & 0x0100_0000 != 0))
    }
}
fn shares_memory(flags: u32) -> (r: bool)
    ensures r == (flags & 0x100 != 0),
{
    flags & 0x100 != 0
}
}

struct Child {
    start: Start,
    arg: *mut c_void,
    mask: u64,
}
unsafe extern "C" fn begin(p: *mut c_void) -> i32 {
    // SAFETY: the copied parent frame still holds the record; this task owns
    // a private copy of the memory and all signals are blocked.
    unsafe {
        let c = &*p.cast::<Child>();
        __velc_after_fork();
        __velc_abort_fork_gate(false);
        gate::restore(c.mask);
        (c.start)(c.arg)
    }
}

/// The C prototype is variadic after `arg`. The three optional words use the
/// positions of named arguments in both supported ABIs; words that `flags`
/// does not announce are never forwarded.
///
/// # Safety
/// `stack` is the exclusive top of a writable child stack and `start` obeys
/// the restrictions of the selected flags.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn clone(
    start: Start,
    stack: *mut c_void,
    flags: i32,
    arg: *mut c_void,
    parent: usize,
    tls: usize,
    child: usize,
) -> i32 {
    let Some((first, rest)) = plan(flags as u32, stack.addr()) else {
        gate::set_errno(22);
        return -1;
    };
    let parent = if first { parent } else { 0 };
    let (tls, child) = if rest { (tls, child) } else { (0, 0) };
    if shares_memory(flags as u32) {
        // SAFETY: the caller's contract.
        let r = unsafe { __velc_clone_raw(start, stack, flags, arg, parent, tls, child) };
        return gate::publish(r) as i32;
    }
    let record = Child {
        start,
        arg,
        mask: gate::block(u64::MAX),
    };
    let p = (&raw const record).cast_mut().cast();
    // SAFETY: the child reads its copy of `record`. No other thread holds the
    // lock of `abort` while the child copies it.
    let r = unsafe {
        __velc_abort_fork_gate(true);
        let r = __velc_clone_raw(begin, stack, flags, p, parent, tls, child);
        __velc_abort_fork_gate(false);
        r
    };
    gate::restore(record.mask);
    gate::publish(r) as i32
}
