//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::arch::native_syscall, crate::__errno_location:
    status chroot(p) => chroot [p];
    status getresuid(r,e,s) => getresuid [r,e,s];
    status getresgid(r,e,s) => getresgid [r,e,s];
    status capget(h,d) => capget [h,d];
}
