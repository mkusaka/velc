//! Linux AArch64 syscall gate.
//!
//! Components and their proofs name kernel operations by the x86_64 number.
//! With a constant operation the match below folds to a single `svc`.
//! Operations that AArch64 never had are expressed through their `*at`,
//! timed or flag-taking successors, as musl does.
use super::aarch64_numbers::native;
use core::arch::asm;

const AT_FDCWD: usize = -100isize as usize;
const AT_REMOVEDIR: usize = 0x200;
const AT_SYMLINK_NOFOLLOW: usize = 0x100;
const SIGSET_BYTES: usize = 8;
const ENOSYS: usize = 38;
const EINVAL: usize = 22;

/// One syscall register operand.
pub(crate) trait Word {
    fn word(self) -> usize;
}
macro_rules! integer_word {
    ($($t:ty),*) => { $(impl Word for $t {
        #[inline(always)]
        fn word(self) -> usize { self as usize }
    })* };
}
integer_word!(usize, isize, u64, i64, u32, i32);
impl<T> Word for *const T {
    #[inline(always)]
    fn word(self) -> usize {
        self.expose_provenance()
    }
}
impl<T> Word for *mut T {
    #[inline(always)]
    fn word(self) -> usize {
        self.expose_provenance()
    }
}

/// Issue a syscall by its native AArch64 number.
///
/// # Safety
/// The arguments must satisfy the memory contract of the selected operation.
#[inline(always)]
pub(crate) unsafe fn native_syscall(
    number: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    let out;
    // SAFETY: memory effects are the kernel's; not marked nomem or pure.
    unsafe {
        asm!("svc 0", in("x8") number, inlateout("x0") a => out, in("x1") b,
             in("x2") c, in("x3") d, in("x4") e, in("x5") f, options(nostack));
    }
    out
}

/// Issue the kernel operation whose x86_64 number is `op`.
///
/// # Safety
/// The arguments must satisfy the memory contract of the selected operation.
#[inline(always)]
pub(crate) unsafe fn syscall(
    op: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    // SAFETY: the caller supplies arguments valid for this operation.
    unsafe {
        syscall_through(
            |n, a, b, c, d, e, f| native_syscall(n, a, b, c, d, e, f),
            op,
            a,
            b,
            c,
            d,
            e,
            f,
        )
    }
}

/// Translate `op` and hand the native number and arguments to `run`.
///
/// # Safety
/// The arguments must satisfy the memory contract of the selected operation,
/// and `run` must issue exactly the syscall it is given.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub(crate) unsafe fn syscall_through(
    run: impl Fn(usize, usize, usize, usize, usize, usize, usize) -> usize,
    op: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    let number = native(op);
    if number != usize::MAX {
        run(number, a, b, c, d, e, f)
    } else {
        legacy(run, op, a, b, c, d, e)
    }
}

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}

#[inline(always)]
fn legacy(
    run: impl Fn(usize, usize, usize, usize, usize, usize, usize) -> usize,
    op: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
) -> usize {
    // The translated calls keep the caller's pointers and sizes; the
    // temporary structures outlive the call that reads them.
    match op {
        2 => run(56, AT_FDCWD, a, b, c, 0, 0), // open -> openat
        4 => run(79, AT_FDCWD, a, b, 0, 0, 0), // stat -> newfstatat
        6 => run(79, AT_FDCWD, a, b, AT_SYMLINK_NOFOLLOW, 0, 0), // lstat
        7 => {
            // poll -> ppoll; a negative timeout blocks.
            let ms = c as i32;
            let limit = Timespec {
                sec: (ms / 1000) as i64,
                nsec: (ms % 1000) as i64 * 1_000_000,
            };
            let limit = if ms < 0 { 0 } else { (&raw const limit).word() };
            run(73, a, b, limit, 0, SIGSET_BYTES, 0)
        }
        21 => run(48, AT_FDCWD, a, b, 0, 0, 0), // access -> faccessat
        22 => run(59, a, 0, 0, 0, 0, 0),        // pipe -> pipe2
        23 => {
            // select -> pselect6, which takes nanoseconds and keeps the mask.
            let limit;
            let limit = if e == 0 {
                0
            } else {
                // SAFETY: a nonzero operand is the caller's readable timeval.
                let [sec, usec] =
                    unsafe { core::ptr::with_exposed_provenance::<[i64; 2]>(e).read() };
                limit = Timespec {
                    sec,
                    nsec: usec * 1000,
                };
                (&raw const limit).word()
            };
            run(72, a, b, c, d, limit, 0)
        }
        33 => {
            // dup2 -> dup3, which rejects equal descriptors.
            if a as i32 == b as i32 {
                let r = run(25, a, 1, 0, 0, 0, 0);
                if (r as isize) < 0 { r } else { a }
            } else {
                run(24, a, b, 0, 0, 0, 0)
            }
        }
        34 => run(73, 0, 0, 0, 0, SIGSET_BYTES, 0), // pause -> ppoll
        57 => run(220, 17, 0, 0, 0, 0, 0),          // fork -> clone(SIGCHLD)
        82 => run(38, AT_FDCWD, a, AT_FDCWD, b, 0, 0), // rename -> renameat
        83 => run(34, AT_FDCWD, a, b, 0, 0, 0),     // mkdir -> mkdirat
        84 => run(35, AT_FDCWD, a, AT_REMOVEDIR, 0, 0, 0), // rmdir -> unlinkat
        86 => run(37, AT_FDCWD, a, AT_FDCWD, b, 0, 0), // link -> linkat
        87 => run(35, AT_FDCWD, a, 0, 0, 0, 0),     // unlink -> unlinkat
        88 => run(36, a, AT_FDCWD, b, 0, 0, 0),     // symlink -> symlinkat
        89 => run(78, AT_FDCWD, a, b, c, 0, 0),     // readlink -> readlinkat
        90 => run(53, AT_FDCWD, a, b, 0, 0, 0),     // chmod -> fchmodat
        92 => run(54, AT_FDCWD, a, b, c, 0, 0),     // chown -> fchownat
        94 => run(54, AT_FDCWD, a, b, c, AT_SYMLINK_NOFOLLOW, 0), // lchown
        111 => run(155, 0, 0, 0, 0, 0, 0),          // getpgrp -> getpgid(0)
        133 => run(33, AT_FDCWD, a, b, c, 0, 0),    // mknod -> mknodat
        213 => {
            // epoll_create -> epoll_create1, keeping the size check.
            if a as i32 <= 0 {
                return 0usize.wrapping_sub(EINVAL);
            }
            run(20, 0, 0, 0, 0, 0, 0)
        }
        232 => run(22, a, b, c, d, 0, SIGSET_BYTES), // epoll_wait -> epoll_pwait
        253 => run(26, 0, 0, 0, 0, 0, 0),            // inotify_init -> init1
        282 => run(74, a, b, c, 0, 0, 0),            // signalfd -> signalfd4
        284 => run(19, a, 0, 0, 0, 0, 0),            // eventfd -> eventfd2
        _ => 0usize.wrapping_sub(ENOSYS),
    }
}
