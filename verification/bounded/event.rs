//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

point!(crate::arch::syscall);

calls! { all, crate::arch::native_syscall, crate::__errno_location, velc_thread::cancel::syscall_cp:
    call epoll_create1(f) => epoll_create1 [f];
    call epoll_ctl(d,o,w,e) => epoll_ctl [d,o,w,e];
    point epoll_pwait(d,e,n,t,m) => epoll_pwait [d,e,n,t,m,8usize];
    point epoll_wait(d,e,n,t) => epoll_pwait [d,e,n,t,0usize,8usize];
    call eventfd(n,f) => eventfd2 [n,f];
    call timerfd_create(c,f) => timerfd_create [c,f];
    call timerfd_settime(d,f,n,o) => timerfd_settime [d,f,n,o];
    call timerfd_gettime(d,o) => timerfd_gettime [d,o];
    call signalfd(d,m,f) => signalfd4 [d,m,8usize,f];
}

/// The size has no meaning for the kernel, but C has to refuse some.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, calls::kernel)]
#[kani::stub(crate::__errno_location, calls::errno)]
fn size() {
    let (n, before): (i32, i32) = (kani::any(), kani::any());
    unsafe { calls::ERRNO = before };
    let r = epoll_create(n);
    if n <= 0 {
        assert!(r == -1 && unsafe { calls::COUNT == 0 && calls::ERRNO == 22 });
    } else {
        assert!(r == calls::one_call("call", numbers::epoll_create1, &[0], before) as i32);
    }
}
