//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words3 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { all, native => model, velc_base::errno::__errno_location:
    call flock(d, o) => flock [d, o];
    call setpriority(k, w, p) => setpriority [k, w, p];
}
static mut WAIT_ARGS: Option<(i32, usize, i32, usize)> = None;
static mut WAIT_REPLY: (i32, Option<i32>) = (0, None);
static mut WAIT_BEFORE: i32 = 0;

unsafe extern "C" fn wait_delegate(
    pid: i32,
    status: *mut i32,
    options: i32,
    usage: *mut c_void,
) -> i32 {
    unsafe {
        let previous = WAIT_ARGS;
        kani::assert(previous.is_none(), "wait3 delegates once");
        WAIT_ARGS = Some((pid, status.addr(), options, usage.addr()));
        assert!(calls::ERRNO == WAIT_BEFORE);
        let (result, error) = WAIT_REPLY;
        if let Some(errno) = error {
            calls::ERRNO = errno;
            -1
        } else {
            result
        }
    }
}

#[kani::proof]
#[kani::stub(super::wait4, wait_delegate)]
fn wait_any() {
    use calls::Argument;
    let status: *mut i32 = Argument::free();
    let usage: *mut c_void = Argument::free();
    let (options, before): (i32, i32) = kani::any();
    let result = kani::any::<i32>() & i32::MAX;
    let error = calls::possible_errno();
    unsafe {
        calls::ERRNO = before;
        WAIT_BEFORE = before;
        WAIT_REPLY = (result, error);
        let called = wait3(status, options, usage);
        let request = WAIT_ARGS;
        kani::assert(
            request == Some((-1, status.addr(), options, usage.addr())),
            "wait3 native wait4 operands",
        );
        assert!(called == if error.is_some() { -1 } else { result });
        assert!(calls::ERRNO == error.unwrap_or(before));
    }
}

flows! { [native = model, velc_base::errno::__errno_location = calls::errno]
    priority_from_kernel {
        let (which, who): (i32, u32) = (kani::any(), kani::any());
        // The kernel gives 1 to 40.
        let r = getpriority(which, who);
        kani::assume(calls::failed(calls::ANSWERS[0]) || (1..=40).contains(&calls::ANSWERS[0]));
        calls::same(r as isize, |m| {
            let r = m.call(numbers::getpriority, &[which.register(), who.register()]);
            match m.ret(r) {
                -1 => -1,
                r => 20 - r,
            }
        });
    }
}
