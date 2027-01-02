//! Native musl src/thread/thrd_sleep.c and thrd_yield.c.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

static mut RECORD: *mut u8 = ptr::null_mut();

#[cfg(target_arch = "aarch64")]
unsafe fn thread_record_model() -> *mut u8 {
    unsafe { RECORD }
}

#[cfg(target_arch = "x86_64")]
fn thread_record_model() -> *mut u8 {
    unsafe { RECORD }
}

// musl src/thread/{pthread_self,thrd_current}.c returns the installed record.
#[kani::proof]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::thread_record, thread_record_model)
)]
#[cfg_attr(
    target_arch = "x86_64",
    kani::stub(super::current_record, thread_record_model)
)]
fn reads_self() {
    use calls::Argument;
    let p: *mut u8 = Argument::free();
    unsafe {
        RECORD = p;
    }
    kani::assert(
        __velc_self().addr() == p.addr(),
        "thread self returns the installed record",
    );
}

#[repr(C)]
struct ThreadImage {
    prefix: [usize; 15],
    head: usize,
    tail: [usize; 24],
}
const _: () = assert!(size_of::<ThreadImage>() == 320 && offset_of!(ThreadImage, head) == 120);
static mut CALLBACK: Option<(usize, usize)> = None;

unsafe extern "C" fn cleanup_callback(arg: *mut c_void) {
    unsafe {
        let before = CALLBACK;
        assert!(before.is_none());
        CALLBACK = Some((arg.addr(), (*RECORD.cast::<ThreadImage>()).head));
    }
}

// musl src/thread/{pthread_cleanup_push,pthread_create}.c.
#[kani::proof]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::thread_record, thread_record_model)
)]
#[cfg_attr(
    target_arch = "x86_64",
    kani::stub(super::current_record, thread_record_model)
)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn cleanup_record() {
    use calls::Argument;
    let (prefix, previous, tail, run, before): ([usize; 15], usize, [usize; 24], i32, i32) =
        kani::any();
    let mut thread = ThreadImage {
        prefix,
        head: previous,
        tail,
    };
    let mut object = MaybeUninit::<Cleanup>::uninit();
    let node = object.as_mut_ptr();
    let arg: *mut c_void = Argument::free();
    unsafe {
        RECORD = (&raw mut thread).cast();
        calls::ERRNO = before;
        _pthread_cleanup_push(node, cleanup_callback, arg);
        kani::assert(
            thread.head == node.addr() && (*node).next == previous && (*node).arg == arg,
            "cleanup push links and records the argument",
        );
        assert!(core::ptr::fn_addr_eq(
            (*node).run,
            cleanup_callback as unsafe extern "C" fn(*mut c_void)
        ));
        let at = usize::from(kani::any::<u8>() % 15);
        let end = usize::from(kani::any::<u8>() % 24);
        assert!(thread.prefix[at] == prefix[at] && thread.tail[end] == tail[end]);
        assert!(calls::ERRNO == before);
        _pthread_cleanup_pop(node, run);
        let actual = CALLBACK;
        kani::assert(
            thread.head == previous && actual == (run != 0).then_some((arg.addr(), previous)),
            "cleanup pop unlinks before calling exactly once",
        );
        assert!(thread.prefix[at] == prefix[at] && thread.tail[end] == tail[end]);
        assert!(calls::ERRNO == before);
    }
}

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, calls::kernel)
)]
#[kani::stub(velc_thread::cancel::syscall_cp, point)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn c11_sleep() {
    use calls::Argument;
    let request: *const Timespec = Argument::free();
    let left: *mut Timespec = Argument::free();
    let before: i32 = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    let outcome = unsafe { thrd_sleep(request, left) };
    calls::one_request("point", numbers::nanosleep, &[request.addr(), left.addr()]);
    let raw = unsafe { calls::ANSWERS[0] } as isize;
    kani::assume(raw == 0 || (-4095..0).contains(&raw));
    kani::assert(
        outcome
            == match raw {
                0 => 0,
                -4 => -1,
                _ => -2,
            },
        "thrd_sleep maps interruption separately",
    );
    assert!(unsafe { calls::ERRNO } == before);
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, calls::kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, calls::array6))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn c11_yield() {
    let before: i32 = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    thrd_yield();
    calls::one_request("plain", numbers::sched_yield, &[]);
    assert!(unsafe { calls::ERRNO } == before);
}
