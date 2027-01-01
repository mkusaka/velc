//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {super::native_call as native, calls::u64_words5 as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);
calls! { all, native => model, crate::__errno_location, velc_thread::cancel::syscall_cp:
    call mq_close(d) => close [d];
    call mq_setattr(d, n, o) => mq_getsetattr [d, n, o];
    call mq_getattr(d, o) => mq_getsetattr [d, 0, o];
    point mq_timedsend(d, m, n, p, t) => mq_timedsend [d, m, n, p, t];
    point mq_send(d, m, n, p) => mq_timedsend [d, m, n, p, 0];
    point mq_timedreceive(d, m, n, p, t) => mq_timedreceive [d, m, n, p, t];
    point mq_receive(d, m, n, p) => mq_timedreceive [d, m, n, p, 0];
}
