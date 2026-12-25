//! See `calls.rs`.
use crate::vector::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

point!(crate::arch::syscall);
calls! { all, crate::arch::native_syscall, crate::vector::__errno_location, crate::vector::__velc_syscall_cp:
    point readv(d, v, n) => readv [d, v, n];
    point writev(d, v, n) => writev [d, v, n];
    point preadv(d, v, n, o) => preadv [d, v, n, o, o >> 32];
}
