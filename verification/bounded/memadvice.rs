//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

point!(crate::arch::syscall);

calls! { all, crate::arch::native_syscall, crate::__errno_location, velc_thread::cancel::syscall_cp:
    status __madvise(p,n,a) => madvise [p,n,a];
    status mincore(p,n,v) => mincore [p,n,v];
    status_point msync(p,n,f) => msync [p,n,f];
    status mlock(p,n) => mlock [p,n];
    status munlock(p,n) => munlock [p,n];
    status mlockall(f) => mlockall [f];
    status munlockall() => munlockall [];
    status remap_file_pages(p,n,r,o,f) => remap_file_pages [p,n,r,o,f];
}

#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, calls::kernel)]
#[kani::stub(crate::__errno_location, calls::errno)]
fn advice() {
    use calls::Argument;
    let (p, n, a, flags): (*mut c_void, usize, i32, u32) =
        (Argument::free(), kani::any(), kani::any(), kani::any());
    let before = kani::any();
    unsafe { calls::ERRNO = before };
    if kani::any() {
        let r = unsafe { posix_madvise(p, n, a) };
        // MADV_DONTNEED would lose data, which POSIX does not allow.
        if a == 4 {
            assert!(r == 0 && unsafe { calls::COUNT == 0 && calls::ERRNO == before });
        } else {
            assert!(
                r == calls::one_call(
                    "error",
                    numbers::madvise,
                    &[p.register(), n, a.register()],
                    before
                ) as i32
            );
        }
    } else {
        let r = unsafe { mlock2(p, n, flags) };
        let (number, words) = if flags == 0 {
            (numbers::mlock, 2)
        } else {
            (numbers::mlock2, 3)
        };
        assert!(
            r == calls::one_call(
                "status",
                number,
                &[p.register(), n, flags.register()][..words],
                before
            ) as i32
        );
    }
}
