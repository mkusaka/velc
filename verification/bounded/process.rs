//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words5 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

calls! { all, native => model, crate::__errno_location, velc_thread::cancel::syscall_cp:
    call wait4(p,s,o,u) => wait4 [p,s,o,u];
    point waitpid(p,s,o) => wait4 [p,s,o,0usize];
    point wait(s) => wait4 [(-1i32),s,0i32,0usize];
    point waitid(k,i,f,o) => waitid [k,i,f,o,0usize];
    call execve(p,a,e) => execve [p,a,e];
}
