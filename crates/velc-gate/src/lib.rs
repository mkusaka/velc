//! A system call that is a cancellation point. The plain ones are in `velc_base::gate`; this
//! one needs the thread, so it goes to `velc-thread`. Until then it is included by path.

unsafe extern "C" {
    fn __velc_syscall_cp(
        n: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
}

/// Issue operation `n` as a cancellation point. While cancellation is enabled
/// it may not return; a masked request yields ECANCELED.
///
/// # Safety
/// As for `gate::raw`; the caller must also be ready to be unwound here.
#[inline(always)]
pub(crate) unsafe fn point(n: usize, a: [usize; 6]) -> usize {
    // SAFETY: forwarded from the caller.
    unsafe { __velc_syscall_cp(n, a[0], a[1], a[2], a[3], a[4], a[5]) }
}
