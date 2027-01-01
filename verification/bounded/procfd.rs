//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words3 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { all, native => model, velc_base::errno::__errno_location:
    call flock(d, o) => flock [d, o];
    call setpriority(k, w, p) => setpriority [k, w, p];
}
flows! { [native = model, velc_base::errno::__errno_location = calls::errno]
    priority_from_kernel {
        let (which, who): (i32, u32) = (kani::any(), kani::any());
        // The kernel gives 1 to 40.
        let r = getpriority(which, who);
        kani::assume(calls::failed(calls::ANSWERS[0]) || (1..=40).contains(&calls::ANSWERS[0]));
        calls::same(r as isize, |m| {
            let r = m.call(numbers::getpriority, &[which.register(), who.register()]);
            match m.ret(r) {
                -1 => -1,
                r => 20 - r,
            }
        });
    }
}
