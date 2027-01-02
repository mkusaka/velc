//! musl 1.2.6 src/time/timer_{gettime,settime,getoverrun,delete}.c, LP64.
use super::*;
use crate::{TimerTime, timer_delete, timer_getoverrun, timer_gettime, timer_settime};
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

static mut MARK: Option<(*const AtomicI32, i32)> = None;

#[cfg(target_arch = "x86_64")]
use super::syscall as native;
#[cfg(target_arch = "aarch64")]
use crate::arch::native_syscall as native;

unsafe fn record(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        if n == numbers::tkill
            && let Some((id, old)) = MARK
        {
            kani::assert(
                (*id).load(Relaxed) == (old | i32::MIN),
                "timer_delete marks the owner before waking it",
            );
        }
        calls::kernel(n, a, b, c, d, e, f)
    }
}
#[cfg(target_arch = "aarch64")]
use record as model;
#[cfg(target_arch = "x86_64")]
fn model(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { record(n, a, b, c, d, 0, 0) }
}

unsafe extern "C" fn unused(_: Value) {
    assert!(false, "a timer query must not invoke the callback");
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
    let timer = Timer {
        id: AtomicI32::new(id),
        answer: AtomicI32::new(answer),
        thread,
        function: unused,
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
    let input: *const TimerTime = Argument::free();
    let output: *mut TimerTime = Argument::free();
    unsafe {
        calls::ERRNO = before;
        let result = match kani::any::<u8>() & 3 {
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
                MARK = Some((&raw const timer.id, id));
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
    }
}
