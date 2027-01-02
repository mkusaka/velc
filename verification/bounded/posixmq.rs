//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::native_call as native, calls::u64_words5 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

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

// musl src/mq/mq_unlink.c examines only the first byte and remaps EPERM.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(crate::__errno_location, calls::errno)]
fn unlink_name() {
    let (first, next, before): (u8, u8, i32) = kani::any();
    let mut name = [first, next, 0];
    let p = name.as_mut_ptr().cast::<c_char>().cast_const();
    calls::frame_raw_errno(before);
    let result = unsafe { mq_unlink(p) };
    calls::one_request(
        "call",
        numbers::mq_unlink,
        &[p.addr() + usize::from(first == b'/')],
    );
    let answer = unsafe { calls::ANSWERS[0] };
    kani::assume(answer == 0 || calls::failed(answer));
    assert!(result == if answer == 0 { 0 } else { -1 });
    let want = match answer as isize {
        0 => before,
        -1 => 13,
        error => -error as i32,
    };
    kani::assert(
        unsafe { calls::ERRNO } == want,
        "mq_unlink maps EPERM to EACCES",
    );
    assert!(name[0] == first && name[1] == next && name[2] == 0);
}
