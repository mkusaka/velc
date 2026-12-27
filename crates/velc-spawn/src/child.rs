//! What the child does between clone and exec. It shares the memory of the parent, which
//! waits, so it uses system calls only and changes nothing but its own stack.
use super::{
    CHDIR, CLOSE, DUP, OPEN, RESETIDS, SETPGROUP, SETSID, SETSIGDEF, SETSIGMASK,
    actions::{Order, Step, Walk},
    caller::Text,
    dup_kind, err, errno, inherit_flags, mask_value, preserve_pipe, raw, set_has, sigmask, wants,
};
use core::{
    ffi::c_char,
    mem::MaybeUninit,
    ptr::null_mut,
    sync::atomic::{AtomicU64, Ordering},
};
use vstd::prelude::*;

pub type Strings = *const *const c_char;
#[repr(C)]
struct KernelSigaction {
    handler: usize,
    flags: usize,
    restorer: usize,
    mask: u64,
}
unsafe extern "C" {
    static __velc_handled_signals: AtomicU64;
    fn __execvpe(p: *const c_char, argv: Strings, env: Strings) -> i32;
}

verus! {

/// System calls whose arguments are numbers only: close, dup2, fcntl with F_GETFD, F_SETFD
/// or F_DUPFD_CLOEXEC, fchdir, setpgid, setsid, and the ids of a user and a group. Call 103,
/// between these, is syslog, which writes to an address.
pub open spec fn numbers_only(n: usize, b: usize) -> bool {
    n == 3 || n == 33 || (n == 72 && (b == 1 || b == 2 || b == 1030)) || n == 81 || n == 109 || n == 112
        || n == 102 || 104 <= n <= 106
}

/// One of these calls. The answer may be anything.
#[verifier::external_body]
#[inline(always)]
fn ask(n: usize, a: usize, b: usize, c: usize) -> usize
    requires numbers_only(n, b),
{
    // SAFETY: the kernel gets no address of this process.
    unsafe { raw(n, a, b, c, 0) }
}

/// The signals for which the program may have installed a handler.
#[verifier::external_body]
#[inline(always)]
fn handled() -> u64 {
    // SAFETY: a static of the signal unit.
    unsafe { &__velc_handled_signals }.load(Ordering::SeqCst)
}

/// The handler of a signal, 0 for the default and 1 for none.
#[verifier::external_body]
#[inline(always)]
fn handler(signal: u32) -> Option<usize> {
    let mut now = MaybeUninit::<KernelSigaction>::uninit();
    // SAFETY: the record has the size that the kernel writes, and it did if there is
    // no error.
    unsafe {
        if err(raw(13, signal as usize, 0, now.as_mut_ptr() as usize, 8)) != 0 {
            return None;
        }
        Some(now.assume_init_ref().handler)
    }
}

/// Gives a signal its default action, or ignores it.
#[verifier::external_body]
#[inline(always)]
fn set_handler(signal: u32, ignore: bool) {
    let new = KernelSigaction { handler: usize::from(ignore), flags: 0, restorer: 0, mask: 0 };
    // SAFETY: the kernel reads this record, which names no function.
    let _ = unsafe { raw(13, signal as usize, &raw const new as usize, 0, 8) };
}

/// openat with this path in the current directory.
#[verifier::external_body]
#[inline(always)]
fn open(path: Text<'_, u8>, flags: i32, mode: u32) -> usize {
    // SAFETY: a string.
    unsafe { raw(257, (-100isize) as usize, path.place() as usize, flags as usize, mode as usize) }
}

#[verifier::external_body]
#[inline(always)]
fn chdir(path: Text<'_, u8>) -> usize {
    // SAFETY: a string.
    unsafe { raw(80, path.place() as usize, 0, 0, 0) }
}

/// Sets the signal mask of the child, or returns the error.
#[verifier::external_body]
#[inline(always)]
fn set_mask(mask: u64) -> i32 {
    // SAFETY: a word of this frame.
    unsafe { sigmask(2, &raw const mask, null_mut()) }
}

/// The program to start: its name, whether PATH is searched for it, and its vectors.
pub struct Program {
    pub file: *const c_char,
    pub search: bool,
    pub argv: Strings,
    pub env: Strings,
}

/// Starts the program from a directory of PATH. If that fails, `errno` says why.
///
/// # Safety
/// The name is a string, and both vectors are arrays of strings that end with null.
#[verifier::external_body]
#[inline(always)]
unsafe fn search(p: &Program) {
    // SAFETY: the contract.
    unsafe { __execvpe(p.file, p.argv, p.env) };
}

/// Starts the program with the kernel's answer if that fails.
///
/// # Safety
/// As for `search`.
#[verifier::external_body]
#[inline(always)]
unsafe fn execute(p: &Program) -> usize {
    // SAFETY: the contract.
    unsafe { raw(59, p.file as usize, p.argv as usize, p.env as usize, 0) }
}

/// Starts the program. Returns the error if that fails.
///
/// # Safety
/// As for `search`.
#[inline(always)]
unsafe fn replace(p: &Program) -> i32 {
    // Like the program's own exec functions, a failure also sets errno. The
    // caller sees that, because the memory is shared.
    if p.search {
        // SAFETY: the contract.
        unsafe { search(p) };
    } else {
        // SAFETY: the contract.
        errno::set_errno(err(unsafe { execute(p) }));
    }
    errno::errno()
}

#[inline(always)]
pub fn close(fd: i32) {
    let _ = ask(3, fd as usize, 0, 0);
}

/// No signal of the child has a handler of the parent, and those that the caller
/// asks for have their default action.
#[allow(clippy::manual_range_contains)]
fn sig_defaults(flags: i32, defaults: u64) {
    // The library installs handlers for its own three signals by itself.
    let handled = handled() | 0x380000000u64;
    let mut signal = 1u32;
    while signal <= 64
        invariant 1 <= signal <= 65,
        decreases 65 - signal,
    {
        let forced = wants(flags, SETSIGDEF) && set_has(defaults, signal);
        let caught = !forced && set_has(handled, signal) && match handler(signal) {
            Some(h) => h > 1,
            None => false,
        };
        if forced || caught {
            set_handler(signal, !forced && 32 <= signal && signal <= 34);
        }
        signal += 1;
    }
}

/// Moves the pipe out of the way of an action.
fn move_pipe(target: i32, write: &mut i32) -> i32 {
    if !preserve_pipe(target, *write) {
        return 0;
    }
    let next = ask(72, *write as usize, 1030, 0);  // F_DUPFD_CLOEXEC
    let e = err(next);
    if e != 0 {
        return e;
    }
    close(*write);
    *write = next as i32;
    0
}

fn act(step: &Step<'_>, order: Order, pipe: i32) -> i32
    requires order.kind == step.kind(),
{
    let to = order.fd as usize;
    if order.kind == CLOSE {
        close(order.fd);
        0
    } else if order.kind == DUP {
        let from = order.source as usize;
        let kind = dup_kind(order.source, order.fd, pipe);
        if kind == 0 {
            9
        } else if kind == 1 {
            let flags = ask(72, from, 1, 0);
            let e = err(flags);
            if e != 0 { e } else { err(ask(72, from, 2, inherit_flags(flags))) }
        } else {
            err(ask(33, from, to, 0))
        }
    } else if order.kind == OPEN {
        let fd = open(step.path(), order.flags, order.mode);
        let e = err(fd);
        if e != 0 {
            return e;
        }
        if fd == to {
            return 0;
        }
        let e = err(ask(33, fd, to, 0));
        close(fd as i32);
        e
    } else if order.kind == CHDIR {
        err(chdir(step.path()))
    } else {
        err(ask(81, to, 0, 0))
    }
}

/// What the caller asked for.
pub struct Wishes {
    pub flags: i32,
    pub pgroup: i32,
    pub defaults: u64,
    /// The mask of the attributes, and the one that the parent had.
    pub mask: u64,
    pub old: u64,
}

/// Does everything up to the start of the program. Returns the first error.
#[inline(always)]
fn prepare(w: &Wishes, actions: Option<Walk<'_>>, pipe: &mut i32) -> i32 {
    let flags = w.flags;
    sig_defaults(flags, w.defaults);
    if wants(flags, SETSID) {
        let e = err(ask(112, 0, 0, 0));
        if e != 0 {
            return e;
        }
    }
    if wants(flags, SETPGROUP) {
        let e = err(ask(109, 0, w.pgroup as usize, 0));
        if e != 0 {
            return e;
        }
    }
    if wants(flags, RESETIDS) {
        // Direct calls: the library functions would change every thread of the
        // parent, whose memory this process shares.
        let e = err(ask(106, ask(104, 0, 0, 0), 0, 0));
        if e != 0 {
            return e;
        }
        let e = err(ask(105, ask(102, 0, 0, 0), 0, 0));
        if e != 0 {
            return e;
        }
    }
    if let Some(mut actions) = actions {
        while let Some(step) = actions.next()
            decreases actions.left(),
        {
            let order = step.order();
            let e = move_pipe(order.fd, pipe);
            if e != 0 {
                return e;
            }
            let e = act(&step, order, *pipe);
            if e != 0 {
                return e;
            }
        }
    }
    set_mask(mask_value(wants(flags, SETSIGMASK), w.old, w.mask))
}

/// Becomes the program. Returns the error if that fails, and the pipe for it.
///
/// # Safety
/// As for `replace`.
#[inline(always)]
pub unsafe fn run(p: &Program, w: &Wishes, actions: Option<Walk<'_>>, pipe: [i32; 2]) -> (i32, i32) {
    close(pipe[0]);
    let mut out = pipe[1];
    let e = prepare(w, actions, &mut out);
    if e != 0 {
        return (e, out);
    }
    (unsafe { replace(p) }, out)
}

}
