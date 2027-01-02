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

#[repr(align(8))]
struct SleepRoom([MaybeUninit<u8>; 64]);

static mut SLEEP_INPUT: Option<u8> = None;
static mut SLEEP_INPUT_AT: usize = 0;
static mut SLEEP_OUTPUT_AT: Option<usize> = None;
static mut SLEEP_PREFIX: usize = 0;
static mut SLEEP_WRITTEN: Option<u8> = None;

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
        SLEEP_INPUT = Some(
            ptr::with_exposed_provenance::<u8>(a)
                .add(SLEEP_INPUT_AT)
                .read(),
        );
        if b != 0
            && matches!(raw as isize, -4 | -14)
            && let Some(at) = SLEEP_OUTPUT_AT
            && at < SLEEP_PREFIX
        {
            let byte = kani::any();
            ptr::with_exposed_provenance_mut::<u8>(b)
                .add(at)
                .write(byte);
            SLEEP_WRITTEN = Some(byte);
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
    let (before, initialized, place, index, input_at, old, front, back): (
        i32,
        bool,
        u8,
        u8,
        u8,
        u8,
        u8,
        u8,
    ) = kani::any();
    let at = usize::from(index & 63);
    let input_at = usize::from(input_at & 15);
    let input: [u8; 16] = kani::any();
    let mut frame = SleepRoom([MaybeUninit::uninit(); 64]);
    let room = frame.0.as_mut_ptr().cast::<u8>();
    let request: *const Timespec = room.wrapping_add(16).cast();
    let slot = match place & 7 {
        0 => None,
        1 => Some(8),
        2 => Some(16),
        3 => Some(24),
        _ => Some(40),
    };
    let left: *mut Timespec = slot.map_or(ptr::null_mut(), |i| room.wrapping_add(i).cast());
    let in_request = (16..32).contains(&at);
    let original = match at {
        0 => front,
        63 => back,
        16..=31 => input[at - 16],
        _ => old,
    };
    calls::frame_raw_errno(before);
    unsafe {
        room.add(16).cast::<[u8; 16]>().write(input);
        room.write(front);
        room.add(63).write(back);
        if initialized && !in_request {
            room.add(at).write(original);
        }
        SLEEP_INPUT_AT = input_at;
        SLEEP_OUTPUT_AT = slot.and_then(|start| at.checked_sub(start));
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
        assert!(SLEEP_INPUT == Some(input[input_at]));
        if let Some(byte) = SLEEP_WRITTEN {
            kani::assert(
                room.add(at).read() == byte,
                "thrd_sleep leaves the kernel remainder unchanged",
            );
        } else if initialized || in_request || at == 0 || at == 63 {
            assert!(room.add(at).read() == original);
        }
        assert!(room.read() == front && room.add(63).read() == back);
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
