//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::arch::native_syscall, velc_base::errno::__errno_location:
    plain times(p) => times [p];
}
