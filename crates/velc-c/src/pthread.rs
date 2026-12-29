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
