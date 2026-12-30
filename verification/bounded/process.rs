//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

point!(crate::arch::syscall);

calls! { all, crate::arch::native_syscall, crate::__errno_location, velc_thread::cancel::syscall_cp:
    call wait4(p,s,o,u) => wait4 [p,s,o,u];
    point waitpid(p,s,o) => wait4 [p,s,o,0usize];
    point wait(s) => wait4 [(-1i32),s,0i32,0usize];
    point waitid(k,i,f,o) => waitid [k,i,f,o,0usize];
    call execve(p,a,e) => execve [p,a,e];
}
