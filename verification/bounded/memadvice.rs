//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::issue as native, model_issue as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

#[cfg(target_arch = "x86_64")]
fn model_issue(r: &mut u64, start: usize, len: usize, x: u64) {
    *r = calls::words3(*r as usize, start, len, x as usize) as u64;
}
#[cfg(target_arch = "x86_64")]
fn model_remap(r: u64, start: usize, len: usize, prot: u64, offset: usize, flags: u64) -> u64 {
    calls::words5(
        r as usize,
        start,
        len,
        prot as usize,
        offset,
        flags as usize,
    ) as u64
}

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

calls! { all, native => model, crate::__errno_location, velc_thread::cancel::syscall_cp;
    cfg_attr(target_arch = "x86_64", kani::stub(super::native_remap, model_remap)):
    status __madvise(p,n,a) => madvise [p,n,a];
    status mincore(p,n,v) => mincore [p,n,v];
    status_point msync(p,n,f) => msync [p,n,f];
    status mlock(p,n) => mlock [p,n];
    status munlock(p,n) => munlock [p,n];
    status mlockall(f) => mlockall [f];
    status munlockall() => munlockall [];
    status remap_file_pages(p,n,r,o,f) => remap_file_pages [p,n,r,o,f];
}

// musl src/mman/posix_madvise.c and src/linux/mlock2.c. Linux supplies
// zero or a negative errno for madvise, mlock and mlock2.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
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
        let want = calls::one_call(
            "status", number, &[p.register(), n, flags.register()][..words], before,
        );
        kani::assert(r == want as i32, "mlock2 uses the native status and errno convention");
    }
}
