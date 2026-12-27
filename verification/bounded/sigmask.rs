//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::arch::native_syscall, crate::errno::__errno_location:
    status kill(p,s) => kill [p,s];
    status sigpending(s) => rt_sigpending [s,8usize];
}
