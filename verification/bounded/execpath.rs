//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::arch::native_syscall, velc_base::errno::__errno_location:
    call prlimit(p,r,n,o) => prlimit64 [p,r,n,o];
    call getrusage(w,u) => getrusage [w,u];
}
