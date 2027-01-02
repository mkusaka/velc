//! Native random syscall adapter (musl src/linux/getrandom.c).
use crate::tempfile::getrandom;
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
fn random_bytes() {
    use calls::Argument;
    let (buf, n, flags, before) = (Argument::free(), kani::any(), kani::any(), kani::any());
    unsafe { calls::ERRNO = before };
    let result = unsafe { getrandom(buf, n, flags) };
    let want = calls::one_call(
        "point",
        numbers::getrandom,
        &[buf.addr(), n, flags as usize],
        before,
    );
    kani::assert(
        result == want as isize,
        "getrandom returns the full native result",
    );
}
