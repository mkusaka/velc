//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words2 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { all, native => model, crate::__errno_location:
    #[cfg_attr(target_arch = "x86_64", kani::stub(super::native_read, calls::words3))]
    status chroot(p) => chroot [p];
    status getresuid(r,e,s) => getresuid [r,e,s];
    status getresgid(r,e,s) => getresgid [r,e,s];
    status capget(h,d) => capget [h,d];
}
