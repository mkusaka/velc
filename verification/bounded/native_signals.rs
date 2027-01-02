//! Native signal adapters, following musl src/signal and src/thread/pthread_sigmask.c.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_base::arch::native_syscall, calls::kernel)
)]
#[cfg_attr(
    target_arch = "x86_64",
    kani::stub(velc_thread::mask::sys, calls::words4)
)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn group_signal() {
    let (group, sig, before): (i32, i32, i32) = kani::any();
    unsafe { calls::ERRNO = before };
    let result = killpg(group, sig);
    if group < 0 {
        assert!(result == -1 && unsafe { calls::COUNT == 0 && calls::ERRNO == 22 });
    } else {
        let [number, pid, signal, ..] = unsafe { calls::CALLS[0] };
        kani::assert(
            number == numbers::kill && pid == (-group) as usize && signal == sig as usize,
            "killpg selects the negated group and preserves the signal",
        );
        assert!(
            result
                == calls::one_call(
                    "status",
                    numbers::kill,
                    &[(-group) as usize, sig as usize],
                    before
                ) as i32
        );
    }
}

static mut KERNEL_MASK: u64 = 0;
static mut INPUT_MASK: Option<u64> = None;

unsafe fn mask_kernel(
    n: usize,
    how: usize,
    set: usize,
    old: usize,
    size: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        let raw = calls::kernel(n, how, set, old, size, e, f);
        if set != 0 {
            INPUT_MASK = Some(core::ptr::with_exposed_provenance::<u64>(set).read());
        }
        if old != 0 && raw == 0 {
            core::ptr::with_exposed_provenance_mut::<u64>(old).write(KERNEL_MASK);
        }
        raw
    }
}

#[cfg(target_arch = "x86_64")]
unsafe fn mask_x86(n: usize, how: usize, set: usize, old: usize, size: usize) -> usize {
    unsafe { mask_kernel(n, how, set, old, size, 0, 0) }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_base::arch::native_syscall, mask_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(velc_thread::mask::sys, mask_x86))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn change_mask() {
    use core::mem::MaybeUninit;
    let (pthread, have_set, have_old, initialized, how, before, image): (
        bool,
        bool,
        bool,
        bool,
        i32,
        i32,
        u64,
    ) = kani::any();
    let initial_set: [u64; 16] = kani::any();
    let source = initial_set;
    let at = usize::from(kani::any::<u8>() & 15);
    let original: u64 = kani::any();
    let mut out = [MaybeUninit::uninit(); 16];
    if initialized || at != 0 {
        out[at].write(original);
    }
    let set = if have_set {
        (&raw const source).cast()
    } else {
        core::ptr::null()
    };
    let prior = if have_old {
        (&raw mut out).cast()
    } else {
        core::ptr::null_mut()
    };
    unsafe {
        KERNEL_MASK = image;
        calls::ERRNO = before
    };
    let result = unsafe {
        if pthread {
            pthread_sigmask(how, set, prior)
        } else {
            sigprocmask(how, set, prior)
        }
    };
    let error = if have_set && !(0..=2).contains(&how) {
        assert!(unsafe { calls::COUNT == 0 });
        22
    } else {
        calls::one_request(
            "call",
            numbers::rt_sigprocmask,
            &[how as usize, set.addr(), prior.addr(), 8],
        );
        let (raw, got) = unsafe { (calls::ANSWERS[0], INPUT_MASK) };
        kani::assume(raw == 0 || calls::failed(raw));
        assert!(got == have_set.then_some(initial_set[0]));
        raw.wrapping_neg() as i32
    };
    let wrote = error == 0 && have_old;
    if wrote {
        kani::assert(
            unsafe { out[0].assume_init() } == image & !0x3_8000_0000,
            "signal mask output hides all three private signals",
        );
    }
    if at != 0 || (!wrote && initialized) {
        assert!(unsafe { out[at].assume_init() } == original);
    }
    assert!(
        result
            == if pthread {
                error
            } else if error == 0 {
                0
            } else {
                -1
            }
    );
    assert!(source[at] == initial_set[at]);
    assert!(unsafe { calls::ERRNO } == if pthread || error == 0 { before } else { error });
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_base::arch::native_syscall, mask_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(velc_thread::mask::sys, mask_x86))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn legacy_mask() {
    let (hold, sig, before): (bool, i32, i32) = kani::any();
    unsafe { calls::ERRNO = before };
    let result = if hold { sighold(sig) } else { sigrelse(sig) };
    if !(1..=64).contains(&sig) || (32..=34).contains(&sig) {
        assert!(result == -1 && unsafe { calls::COUNT == 0 && calls::ERRNO == 22 });
    } else {
        let [_, how, ptr, ..] = unsafe { calls::CALLS[0] };
        let got = unsafe { INPUT_MASK };
        kani::assert(
            how == usize::from(!hold) && got == Some(1u64 << (sig - 1)),
            "legacy signal mask selects one signal and the block direction",
        );
        assert!(
            result
                == calls::one_call(
                    "status",
                    numbers::rt_sigprocmask,
                    &[usize::from(!hold), ptr, 0, 8],
                    before
                ) as i32
        );
    }
}

#[cfg(target_arch = "aarch64")]
point!(velc_base::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_base::arch::native_syscall, calls::kernel)
)]
#[kani::stub(velc_thread::cancel::syscall_cp, point)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn suspend() {
    use calls::Argument;
    let mask: *const sigwait::SigSet = Argument::free();
    let before: i32 = kani::any();
    unsafe { calls::ERRNO = before };
    let result = unsafe { sigsuspend(mask) };
    assert!(
        result
            == calls::one_call("point", numbers::rt_sigsuspend, &[mask.addr(), 8], before) as i32
    );
}

static mut SIGNAL_FRAME: usize = 0;
fn frame_size(key: usize) -> usize {
    assert!(key == 51);
    unsafe { SIGNAL_FRAME }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_base::arch::native_syscall, calls::kernel)
)]
#[cfg_attr(
    target_arch = "x86_64",
    kani::stub(velc_thread::signal::sys, calls::words4)
)]
#[kani::stub(velc_base::auxv::value, frame_size)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn alt_stack() {
    use calls::Argument;
    use core::mem::MaybeUninit;
    let (has_input, use_room, initialized, frame, before): (bool, bool, bool, usize, i32) =
        kani::any();
    let initial: [usize; 3] = kani::any();
    let words = initial;
    let input = if has_input {
        (&raw const words).cast()
    } else {
        core::ptr::null()
    };
    let old: [usize; 3] = kani::any();
    let mut room = if initialized {
        MaybeUninit::new(old)
    } else {
        MaybeUninit::uninit()
    };
    let output: *mut AltStack = if use_room {
        room.as_mut_ptr().cast()
    } else {
        Argument::free()
    };
    unsafe {
        SIGNAL_FRAME = frame;
        calls::ERRNO = before;
    }
    let result = unsafe { sigaltstack(input, output) };
    #[cfg(target_arch = "aarch64")]
    let traditional = 6144;
    #[cfg(target_arch = "x86_64")]
    let traditional = 2048;
    let min = (frame.max(traditional - 1024) as u32).wrapping_add(1024) as usize;
    let at = usize::from(kani::any::<u8>() % 3);
    assert!(words[at] == initial[at]);
    if use_room && initialized {
        assert!(unsafe { room.assume_init() }[at] == old[at]);
    }
    let (flags, len) = (initial[1] as u32, initial[2]);
    let rejection = if !has_input {
        0
    } else if flags & 2 == 0 && len < min {
        12
    } else if flags & 1 != 0 {
        22
    } else {
        0
    };
    kani::assert(
        (unsafe { calls::COUNT } == 0) == (rejection != 0),
        "sigaltstack validates the native minimum before calling Linux",
    );
    if rejection != 0 {
        assert!(result == -1 && unsafe { calls::ERRNO } == rejection);
    } else {
        assert!(
            result
                == calls::one_call(
                    "status",
                    numbers::sigaltstack,
                    &[input.addr(), output.addr()],
                    before
                ) as i32
        );
    }
}
