//! See `calls.rs`.
use crate::runtime::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

const HERE: i32 = -100;

point!(crate::arch::syscall);

calls! { all, crate::arch::native_syscall, crate::runtime::errno_pointer, crate::runtime::__velc_syscall_cp:
    point read(d,b,n) => read [d,b,n];
    point write(d,b,n) => write [d,b,n];
    point pread(d,b,n,o) => pread64 [d,b,n,o];
    call lseek(d,o,w) => lseek [d,o,w];
    plain getpid() => getpid [];
    plain getppid() => getppid [];
    call dup(d) => dup [d];
    call unlinkat(d,p,f) => unlinkat [d,p,f];
    call unlink(p) => unlinkat [HERE,p,0i32];
    call pipe(p) => pipe2 [p,0i32];
    point fsync(d) => fsync [d];
}
