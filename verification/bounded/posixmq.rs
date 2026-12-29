//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

point!(crate::arch::syscall);
calls! { all, crate::arch::native_syscall, crate::__errno_location, velc_thread::cancel::syscall_cp:
    call mq_close(d) => close [d];
    call mq_setattr(d, n, o) => mq_getsetattr [d, n, o];
    call mq_getattr(d, o) => mq_getsetattr [d, 0, o];
    point mq_timedsend(d, m, n, p, t) => mq_timedsend [d, m, n, p, t];
    point mq_send(d, m, n, p) => mq_timedsend [d, m, n, p, 0];
    point mq_timedreceive(d, m, n, p, t) => mq_timedreceive [d, m, n, p, t];
    point mq_receive(d, m, n, p) => mq_timedreceive [d, m, n, p, 0];
}
