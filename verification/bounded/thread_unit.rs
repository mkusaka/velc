//! Native musl src/thread/thrd_sleep.c and thrd_yield.c.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

static mut RECORD: *mut u8 = ptr::null_mut();
static mut RECORD_ERRNO: i32 = 0;

#[cfg(target_arch = "aarch64")]
unsafe fn thread_record_model() -> *mut u8 {
    model_record()
}

#[cfg(target_arch = "x86_64")]
fn thread_record_model() -> *mut u8 {
    model_record()
}

fn model_record() -> *mut u8 {
    unsafe {
        assert!(calls::ERRNO == RECORD_ERRNO);
        RECORD
    }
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
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn reads_self() {
    use calls::Argument;
    let p: *mut u8 = Argument::free();
    let before = kani::any();
    unsafe {
        RECORD = p;
        RECORD_ERRNO = before;
        calls::ERRNO = before;
    }
    kani::assert(
        __velc_self().addr() == p.addr(),
        "thread self returns the installed record",
    );
    assert!(unsafe { calls::ERRNO } == before);
}

#[repr(C)]
struct ThreadImage {
    prefix: [usize; 15],
    head: usize,
    tail: [usize; 24],
}
const _: () = assert!(size_of::<ThreadImage>() == 320 && offset_of!(ThreadImage, head) == 120);
type CleanupFn = unsafe extern "C" fn(*mut c_void);
static mut CALLBACK: Option<(usize, usize, usize)> = None;
static mut CALLBACK_ERRNO: Option<i32> = None;
static mut CALLBACK_ARG: Option<*mut c_void> = None;

// The wrong body substitutes a fixed address for the stored callback.
pub(super) unsafe extern "C" fn fixed_callback(_: *mut c_void) {
    unreachable!("the harness models invocation, not callback code");
}

pub(super) fn observe_dispatch(callback: CleanupFn, arg: *mut c_void) {
    unsafe {
        let before = CALLBACK;
        assert!(before.is_none());
        kani::assert(
            calls::ERRNO == RECORD_ERRNO,
            "cleanup callback sees the incoming errno",
        );
        CALLBACK = Some((
            callback as usize,
            arg.addr(),
            (*RECORD.cast::<ThreadImage>()).head,
        ));
        if let Some(value) = CALLBACK_ERRNO {
            calls::ERRNO = value;
        }
        if let Some(value) = CALLBACK_ARG {
            (*arg.cast::<Cleanup>()).arg = value;
        }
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
    // Treat the code address as opaque: the staged call observes the address
    // and arguments without jumping to a synthetic function pointer.
    let address: usize = kani::any();
    kani::assume(address != 0);
    let callback = unsafe { core::mem::transmute::<usize, CleanupFn>(address) };
    let mut thread = ThreadImage {
        prefix,
        head: previous,
        tail,
    };
    let mut object = MaybeUninit::<Cleanup>::uninit();
    let node = object.as_mut_ptr();
    let alias: bool = kani::any();
    let arg: *mut c_void = if alias { node.cast() } else { Argument::free() };
    let replacement: *mut c_void = Argument::free();
    let effect: Option<i32> = kani::any();
    unsafe {
        RECORD = (&raw mut thread).cast();
        RECORD_ERRNO = before;
        CALLBACK_ERRNO = effect;
        CALLBACK_ARG = alias.then_some(replacement);
        calls::ERRNO = before;
        _pthread_cleanup_push(node, callback, arg);
        kani::assert(
            thread.head == node.addr() && (*node).next == previous && (*node).arg == arg,
            "cleanup push links and records the argument",
        );
        assert!(core::ptr::fn_addr_eq((*node).run, callback));
        let at = usize::from(kani::any::<u8>() % 15);
        let end = usize::from(kani::any::<u8>() % 24);
        assert!(thread.prefix[at] == prefix[at] && thread.tail[end] == tail[end]);
        assert!(calls::ERRNO == before);
        _pthread_cleanup_pop(node, run);
        let actual = CALLBACK;
        kani::assert(
            thread.head == previous
                && actual.map(|(_, arg, head)| (arg, head))
                    == (run != 0).then_some((arg.addr(), previous)),
            "cleanup pop unlinks before calling exactly once",
        );
        kani::assert(
            actual == (run != 0).then_some((address, arg.addr(), previous)),
            "cleanup pop dispatches the stored callback",
        );
        assert!(thread.prefix[at] == prefix[at] && thread.tail[end] == tail[end]);
        assert!((*node).next == previous && core::ptr::fn_addr_eq((*node).run, callback));
        assert!((*node).arg == if alias && run != 0 { replacement } else { arg });
        kani::assert(
            calls::ERRNO
                == if run != 0 {
                    effect.unwrap_or(before)
                } else {
                    before
                },
            "cleanup pop preserves the callback errno effect",
        );
    }
}

static mut SLEEP_INPUT: Option<[u64; 2]> = None;
static mut SLEEP_BYTES: [u8; 16] = [0; 16];
static mut SLEEP_PREFIX: usize = 0;
static mut SLEEP_WRITTEN: usize = 0;

unsafe fn sleep_kernel(
    n: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        let raw = calls::kernel(n, a, b, c, d, e, f);
        SLEEP_INPUT = Some(ptr::with_exposed_provenance::<[u64; 2]>(a).read());
        if b != 0 && matches!(raw as isize, -4 | -14) {
            let bytes = SLEEP_BYTES;
            SLEEP_WRITTEN = SLEEP_PREFIX;
            ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                ptr::with_exposed_provenance_mut::<u8>(b),
                SLEEP_PREFIX,
            );
        }
        raw
    }
}

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(sleep_kernel);

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, sleep_kernel)
)]
#[kani::stub(velc_thread::cancel::syscall_cp, point)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn c11_sleep() {
    let (before, initialized, place): (i32, bool, u8) = kani::any();
    let old: [u64; 8] = kani::any();
    let mut init = old;
    let mut empty = [MaybeUninit::<u64>::uninit(); 8];
    empty[0].write(old[0]);
    empty[2].write(old[2]);
    empty[3].write(old[3]);
    empty[7].write(old[7]);
    let room = if initialized {
        init.as_mut_ptr()
    } else {
        empty.as_mut_ptr().cast()
    };
    let request: *const Timespec = room.wrapping_add(2).cast();
    let slot = match place & 7 {
        0 => None,
        1 => Some(1),
        2 => Some(2),
        3 => Some(3),
        _ => Some(5),
    };
    let left: *mut Timespec = slot.map_or(ptr::null_mut(), |i| room.wrapping_add(i).cast());
    let bytes: [u8; 16] = kani::any();
    calls::frame_raw_errno(before);
    unsafe {
        SLEEP_BYTES = bytes;
        SLEEP_PREFIX = usize::from(kani::any::<u8>() % 17);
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
    unsafe {
        let input = SLEEP_INPUT.unwrap();
        assert!(input[0] == old[2] && input[1] == old[3]);
        let at = usize::from(kani::any::<u8>() & 63);
        let offset = slot
            .and_then(|i| at.checked_sub(i * 8))
            .filter(|i| *i < SLEEP_WRITTEN);
        if let Some(i) = offset {
            kani::assert(
                room.cast::<u8>().add(at).read() == bytes[i],
                "thrd_sleep leaves the kernel remainder unchanged",
            );
        } else if initialized || matches!(at / 8, 0 | 2 | 3 | 7) {
            assert!(room.cast::<u8>().add(at).read() == old[at / 8].to_ne_bytes()[at % 8]);
        }
        assert!(calls::ERRNO == before);
    }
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
    calls::frame_raw_errno(before);
    thrd_yield();
    calls::one_request("plain", numbers::sched_yield, &[]);
    assert!(unsafe { calls::ERRNO } == before);
}
