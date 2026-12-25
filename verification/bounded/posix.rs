//! See `calls.rs`.
use crate::posix::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;


const HERE: i32 = -100;
calls! { all, crate::arch::native_syscall, crate::posix::__errno_location:
    call access(p, m) => faccessat [HERE, p, m, 0i32];
    call chdir(p) => chdir [p];
    call mkdir(p, m) => mkdirat [HERE, p, m];
    call mkdirat(d, p, m) => mkdirat [d, p, m];
    call rmdir(p) => unlinkat [HERE, p, 0x200i32];
    call rename(o, n) => renameat [HERE, o, HERE, n];
    call renameat(d, o, e, n) => renameat [d, o, e, n];
    call link(o, n) => linkat [HERE, o, HERE, n, 0i32];
    call linkat(d, o, e, n, f) => linkat [d, o, e, n, f];
    call symlink(o, n) => symlinkat [o, HERE, n];
    call symlinkat(o, d, n) => symlinkat [o, d, n];
    call truncate(p, n) => truncate [p, n];
    call ftruncate(d, n) => ftruncate [d, n];
    call chmod(p, m) => fchmodat [HERE, p, m];
    plain umask(m) => umask [m];
}
