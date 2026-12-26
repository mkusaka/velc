//! `statfs` and `fstatfs` clear the object, call the kernel once and give its
//! answer, as musl 1.2.6 does, for all arguments and answers.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

/// The kernel may fill the object, which has to be clear before.
unsafe fn kernel(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        let words: *mut u64 = (&raw mut OBJECT).cast();
        let at: usize = kani::any();
        kani::assume(at < 15);
        assert!(words.add(at).read() == 0 && words.addr() == b);
        words.add(at).write(WRITTEN);
        calls::kernel(n, a, b, c, d, e, f)
    }
}
static mut OBJECT: [u64; 16] = [0; 16];
static mut WRITTEN: u64 = 0;

#[kani::proof]
#[kani::unwind(17)]
#[kani::stub(crate::arch::native_syscall, kernel)]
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
    assert!(unsafe { OBJECT[15] } == after);
}
