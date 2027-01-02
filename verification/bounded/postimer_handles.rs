//! musl 1.2.6 src/time/timer_{gettime,settime,getoverrun,delete}.c, LP64.
use super::*;
use crate::{TimerTime, timer_delete, timer_getoverrun, timer_gettime, timer_settime};
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

static mut MARK: (*const AtomicI32, i32) = (ptr::null(), 0);
static mut INPUT_WORD: (usize, u64) = (0, 0);
static mut COPY_BYTE: (usize, bool, u8) = (usize::MAX, false, 0);
static mut COPIED: (bool, u8) = (false, 0);

#[repr(align(8))]
struct Output([MaybeUninit<u8>; 48]);

#[cfg(target_arch = "x86_64")]
use super::syscall as native;
#[cfg(target_arch = "aarch64")]
use crate::arch::native_syscall as native;

unsafe fn record(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        let (id, old) = MARK;
        if n == numbers::tkill && !id.is_null() {
            kani::assert(
                (*id).load(Relaxed) == (old | i32::MIN),
                "timer_delete marks the owner before waking it",
            );
        }
        let raw = calls::kernel(n, a, b, c, d, e, f);
        kani::assume(
            calls::failed(raw)
                || if n == numbers::timer_getoverrun {
                    raw <= i32::MAX as usize
                } else {
                    raw == 0
                },
        );
        let out = if n == numbers::timer_settime {
            let (at, word) = INPUT_WORD;
            kani::assert(
                ptr::with_exposed_provenance::<u64>(c).add(at).read() == word,
                "timer_settime passes the caller input unchanged",
            );
            d
        } else if n == numbers::timer_gettime {
            b
        } else {
            0
        };
        // Observe one arbitrary byte of any partial copy, including copy failure.
        let (at, initialized, old) = COPY_BYTE;
        if out != 0 && at < 32 {
            let cell = ptr::with_exposed_provenance_mut::<u8>(out).add(at);
            if initialized {
                kani::assert(
                    cell.read() == old,
                    "timer output reaches the kernel unchanged",
                );
            }
            if kani::any() {
                let byte = kani::any();
                cell.write(byte);
                COPIED = (true, byte);
            }
        }
        raw
    }
}
#[cfg(target_arch = "aarch64")]
use record as model;
#[cfg(target_arch = "x86_64")]
fn model(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { record(n, a, b, c, d, 0, 0) }
}

pub(super) unsafe extern "C" fn probe(_: Value) {
    kani::assert(false, "a timer query must not invoke the callback");
}

#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn handle_operations() {
    use calls::Argument;
    let (id, thread, before, flags, tagged): (i32, i32, i32, i32, bool) = kani::any();
    let (answer, stack): (i32, usize) = kani::any();
    let value = Argument::free();
    let code = kani::any::<usize>();
    let function: Function = if code == 0 {
        probe
    } else {
        // Opaque non-null code address; no timer handle operation invokes it.
        unsafe { core::mem::transmute(ptr::without_provenance::<()>(code)) }
    };
    let timer = Timer {
        id: AtomicI32::new(id),
        answer: AtomicI32::new(answer),
        thread,
        function,
        value,
        stack: AtomicUsize::new(stack),
    };
    let number = (id as u32 & 0x7fff_ffff) as usize;
    let address = (&raw const timer).expose_provenance();
    let handle = ptr::without_provenance_mut(if tagged {
        (address / 2) | (1usize << 63)
    } else {
        number
    });
    let (choice, index, input_at, old, present, initialized): (u8, u8, u8, u8, bool, bool) =
        kani::any();
    let at = usize::from(index % 48);
    let input_at = usize::from(input_at & 3);
    let mut input_words: [u64; 4] = kani::any();
    let word = input_words[input_at];
    let input: *const TimerTime = input_words.as_mut_ptr().cast();
    let mut output_frame = Output([MaybeUninit::uninit(); 48]);
    if initialized || !(8..40).contains(&at) {
        output_frame.0[at].write(old);
    }
    let output: *mut TimerTime = if present || choice & 3 == 1 {
        output_frame.0.as_mut_ptr().wrapping_add(8).cast()
    } else {
        ptr::null_mut()
    };
    calls::frame_raw_errno(before);
    unsafe {
        INPUT_WORD = (input_at, word);
        COPY_BYTE = (at.wrapping_sub(8), initialized, old);
        let result = match choice & 3 {
            0 => {
                let result = timer_getoverrun(handle);
                let expected =
                    calls::one_call("call", numbers::timer_getoverrun, &[number], before);
                (result, expected as i32, id)
            }
            1 => {
                let result = timer_gettime(handle, output);
                let expected = calls::one_call(
                    "call",
                    numbers::timer_gettime,
                    &[number, output.addr()],
                    before,
                );
                (result, expected as i32, id)
            }
            2 => {
                let result = timer_settime(handle, flags, input, output);
                let expected = calls::one_call(
                    "call",
                    numbers::timer_settime,
                    &[number, flags.register(), input.addr(), output.addr()],
                    before,
                );
                (result, expected as i32, id)
            }
            _ if tagged => {
                MARK = (&raw const timer.id, id);
                let result = timer_delete(handle);
                let _ = calls::one_call("plain", numbers::tkill, &[thread.register(), 32], before);
                (result, 0, id | i32::MIN)
            }
            _ => {
                let result = timer_delete(handle);
                let expected = calls::one_call("plain", numbers::timer_delete, &[number], before);
                (result, expected as i32, id)
            }
        };
        assert!(result.0 == result.1 && timer.id.load(Relaxed) == result.2);
        assert!(timer.thread == thread && timer.value == value);
        assert!(timer.answer.load(Relaxed) == answer && timer.stack.load(Relaxed) == stack);
        kani::assert(
            core::ptr::fn_addr_eq(timer.function, function),
            "timer handle operations keep the callback address",
        );
        assert!(input_words[input_at] == word);
        let (wrote, byte) = COPIED;
        if wrote || initialized || !(8..40).contains(&at) {
            kani::assert(
                output_frame.0[at].assume_init() == if wrote { byte } else { old },
                "timer handle operations leave the delegated output and caller frame unchanged",
            );
        }
    }
}
