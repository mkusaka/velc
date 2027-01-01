//! `statfs` and `fstatfs` clear the object, call the kernel once and give its
//! answer, as musl 1.2.6 does, for all arguments and answers.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

// x86-64 uses musl's generic bits/statfs.h (120 bytes), not bits/stat.h.
#[cfg(target_arch = "x86_64")]
fn kernel_x86(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { kernel(n, a, b, c, d, 0, 0) }
}

/// The kernel may fill the object, which has to be clear before.
unsafe fn kernel(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        let words: *mut u64 = (&raw mut OBJECT).cast();
        let at: usize = kani::any();
        kani::assume(at < 15);
        assert!(words.add(at).read() == 0 && words.addr() == b);
        words.cast::<[u64; 15]>().write(WRITTEN);
        calls::kernel(n, a, b, c, d, e, f)
    }
}
static mut OBJECT: [u64; 16] = [0; 16];
static mut WRITTEN: [u64; 15] = [0; 15];

#[kani::proof]
#[kani::unwind(17)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, kernel_x86))]
#[kani::stub(crate::__errno_location, calls::errno)]
fn native() {
    use calls::Argument;
    let (path, fd, before): (*const c_char, i32, i32) =
        (Argument::free(), kani::any(), kani::any());
    let after = unsafe {
        OBJECT = kani::any();
        WRITTEN = kani::any();
        calls::ERRNO = before;
        OBJECT[15]
    };
    let out = &raw mut OBJECT;
    let (result, number, first) = if kani::any() {
        (
            unsafe { stat_native(path, out.cast()) },
            numbers::statfs,
            path.register(),
        )
    } else {
        (
            unsafe { fstat_native(fd, out.cast()) },
            numbers::fstatfs,
            fd.register(),
        )
    };
    assert!(result == calls::one_call("call", number, &[first, out.addr()], before) as i32);
    let at: usize = kani::any();
    kani::assume(at < 15);
    assert!(unsafe { OBJECT[at] == WRITTEN[at] && OBJECT[15] == after });
}
