//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

calls! { all, crate::arch::native_syscall, crate::__errno_location:
    call getxattr(p, n, v, s) => getxattr [p, n, v, s];
    call lgetxattr(p, n, v, s) => lgetxattr [p, n, v, s];
    call fgetxattr(p, n, v, s) => fgetxattr [p, n, v, s];
    call listxattr(p, l, s) => listxattr [p, l, s];
    call llistxattr(p, l, s) => llistxattr [p, l, s];
    call flistxattr(p, l, s) => flistxattr [p, l, s];
    call setxattr(p, n, v, s, f) => setxattr [p, n, v, s, f];
    call lsetxattr(p, n, v, s, f) => lsetxattr [p, n, v, s, f];
    call fsetxattr(p, n, v, s, f) => fsetxattr [p, n, v, s, f];
    call removexattr(p, n) => removexattr [p, n];
    call lremovexattr(p, n) => lremovexattr [p, n];
    call fremovexattr(p, n) => fremovexattr [p, n];
}
