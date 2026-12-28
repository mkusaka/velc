//! See `calls.rs`.
use super::*;
// Kani takes `crate::errno` for the function of this name.
use crate::errno::__errno_location as errno_place;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::arch::native_syscall, errno_place:
    call prlimit(p,r,n,o) => prlimit64 [p,r,n,o];
    call getrusage(w,u) => getrusage [w,u];
}
