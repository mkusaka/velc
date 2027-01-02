//! Native musl src/thread/thrd_sleep.c and thrd_yield.c.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, calls::kernel)
)]
#[kani::stub(velc_thread::cancel::syscall_cp, point)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn c11_sleep() {
    use calls::Argument;
    let request: *const Timespec = Argument::free();
    let left: *mut Timespec = Argument::free();
    let before: i32 = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    let outcome = unsafe { thrd_sleep(request, left) };
    calls::one_request("point", numbers::nanosleep, &[request.addr(), left.addr()]);
    let raw = unsafe { calls::ANSWERS[0] } as isize;
    kani::assume(raw == 0 || (-4095..0).contains(&raw));
    kani::assert(
        outcome
            == match raw {
                0 => 0,
                -4 => -1,
                _ => -2,
            },
        "thrd_sleep maps interruption separately",
    );
    assert!(unsafe { calls::ERRNO } == before);
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, calls::kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, calls::array6))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn c11_yield() {
    let before: i32 = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    thrd_yield();
    calls::one_request("plain", numbers::sched_yield, &[]);
    assert!(unsafe { calls::ERRNO } == before);
}
