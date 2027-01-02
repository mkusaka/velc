//! See `calls.rs`.
use crate::posix::*;
use velc_base::clock::Timespec;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {crate::posix::sys5 as native, calls::words5 as model};

const HERE: i32 = -100;
calls! { all, native => model, crate::posix::__errno_location:
    #[cfg(target_arch = "aarch64")]
    call access(p, m) => faccessat [HERE, p, m, 0i32];
    #[cfg(target_arch = "x86_64")]
    call access(p, m) => access [p, m];
    call chdir(p) => chdir [p];
    #[cfg(target_arch = "aarch64")]
    call mkdir(p, m) => mkdirat [HERE, p, m];
    #[cfg(target_arch = "x86_64")]
    call mkdir(p, m) => mkdir [p, m];
    call mkdirat(d, p, m) => mkdirat [d, p, m];
    #[cfg(target_arch = "aarch64")]
    call rmdir(p) => unlinkat [HERE, p, 0x200i32];
    #[cfg(target_arch = "x86_64")]
    call rmdir(p) => rmdir [p];
    #[cfg(target_arch = "aarch64")]
    call rename(o, n) => renameat [HERE, o, HERE, n];
    #[cfg(target_arch = "x86_64")]
    call rename(o, n) => rename [o, n];
    call renameat(d, o, e, n) => renameat [d, o, e, n];
    #[cfg(target_arch = "aarch64")]
    call link(o, n) => linkat [HERE, o, HERE, n, 0i32];
    #[cfg(target_arch = "x86_64")]
    call link(o, n) => link [o, n];
    call linkat(d, o, e, n, f) => linkat [d, o, e, n, f];
    #[cfg(target_arch = "aarch64")]
    call symlink(o, n) => symlinkat [o, HERE, n];
    #[cfg(target_arch = "x86_64")]
    call symlink(o, n) => symlink [o, n];
    call symlinkat(o, d, n) => symlinkat [o, d, n];
    call truncate(p, n) => truncate [p, n];
    call ftruncate(d, n) => ftruncate [d, n];
    #[cfg(target_arch = "aarch64")]
    call chmod(p, m) => fchmodat [HERE, p, m];
    #[cfg(target_arch = "x86_64")]
    call chmod(p, m) => chmod [p, m];
    call uname(o) => uname [o];
    call clock_getres(c, t) => clock_getres [c, t];
    call clock_settime(c, t) => clock_settime [c, t];
    call adjtimex(t) => adjtimex [t];
    call getitimer(w, o) => getitimer [w, o];
    call setitimer(w, n, o) => setitimer [w, n, o];
    plain umask(m) => umask [m];
}

/// The older call takes no flags.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn rename_with_flags() {
    use calls::Argument;
    let (d, e, flags, before): (i32, i32, u32, i32) =
        (kani::any(), kani::any(), kani::any(), kani::any());
    let (o, n): (*const core::ffi::c_char, *const core::ffi::c_char) =
        (Argument::free(), Argument::free());
    unsafe { calls::ERRNO = before };
    let r = unsafe { renameat2(d, o, e, n, flags) };
    let (number, words) = if flags == 0 {
        (numbers::renameat, 4)
    } else {
        (numbers::renameat2, 5)
    };
    let all = [
        d.register(),
        o.register(),
        e.register(),
        n.register(),
        flags.register(),
    ];
    assert!(r == calls::one_call("call", number, &all[..words], before) as i32);
}

/// CLOCK_REALTIME has its own call.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn adjusted_clock() {
    use calls::Argument;
    let (clock, before, t): (i32, i32, *mut core::ffi::c_void) =
        (kani::any(), kani::any(), Argument::free());
    unsafe { calls::ERRNO = before };
    let r = unsafe { clock_adjtime(clock, t) };
    let want = if clock == 0 {
        calls::one_call("call", numbers::adjtimex, &[t.addr()], before)
    } else {
        calls::one_call(
            "call",
            numbers::clock_adjtime,
            &[clock.register(), t.addr()],
            before,
        )
    };
    assert!(r == want as i32);
}

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);
flows! { [native = model, crate::posix::__errno_location = calls::errno,
          velc_thread::cancel::syscall_cp = point]
    waiting {
        let (clock, flags): (i32, i32) = (kani::any(), kani::any());
        let (time, left): (*const Timespec, *mut Timespec) = (Argument::free(), Argument::free());
        let (time_word, left_word) = (time.register(), left.register());
        // The kernel answers zero or an error.
        let slept = |answer: isize| {
            kani::assume(answer <= 0);
            -answer
        };
        let short = |m: &mut calls::Musl| slept(m.point(numbers::nanosleep, &[time_word, left_word]));
        if kani::any() {
            calls::same(__clock_nanosleep(clock, flags, time, left) as isize, |m| match (clock, flags) {
                (3, _) => 22,
                (0, 0) => short(m),
                _ => slept(m.point(numbers::clock_nanosleep, &[clock.register(), flags.register(), time_word, left_word])),
            });
        } else {
            calls::same(nanosleep(time, left) as isize, |m| {
                let e = short(m);
                m.ret(-e)
            });
        }
    }
}

#[cfg(target_arch = "aarch64")]
flows! { [native = model, crate::posix::__errno_location = calls::errno]
    file_times {
        let (fd, flags, path): (i32, i32, *const core::ffi::c_char) = (kani::any(), kani::any(), Argument::free());
        // Seconds and nanoseconds, twice.
        let times: [i64; 4] = kani::any();
        let given = if kani::any() { times.as_ptr().cast() } else { core::ptr::null() };
        calls::same(utimensat(fd, path, given, flags) as isize, |m| {
            const NOW: i64 = 0x3fffffff;
            let now = !given.is_null() && times[1] == NOW && times[3] == NOW;
            let sent = if now { 0 } else { given.addr() };
            let r = m.call(numbers::utimensat, &[fd.register(), path.addr(), sent, flags.register()]);
            m.ret(r)
        });
    }
}

#[cfg(target_arch = "x86_64")]
static mut OLD_TIMES: [Option<[i64; 4]>; 2] = [None; 2];
#[cfg(target_arch = "x86_64")]
fn old_times_kernel(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    let slot = match n {
        numbers::futimesat => Some((0, c)),
        numbers::utimes => Some((1, b)),
        _ => None,
    };
    if let Some((i, addr)) = slot {
        // Observe the live pair at the call, not after its stack frame returns.
        unsafe {
            OLD_TIMES[i] = core::ptr::with_exposed_provenance::<[i64; 4]>(addr)
                .as_ref()
                .copied()
        };
    }
    model(n, a, b, c, d, e)
}

#[cfg(target_arch = "x86_64")]
fn same_timeval(i: usize, want: Option<[i64; 4]>) {
    match (unsafe { OLD_TIMES[i] }, want) {
        (Some([a, b, c, d]), Some([w, x, y, z])) => assert!(a == w && b == x && c == y && d == z),
        (None, None) => (),
        _ => assert!(false, "timeval pointer nullness differs"),
    }
}

// src/stat/utimensat.c selects these old LP64 calls only when SYS_futimesat exists.
#[cfg(target_arch = "x86_64")]
flows! { [native = old_times_kernel, crate::posix::__errno_location = calls::errno]
    file_times {
        let (fd, flags, path): (i32, i32, *const core::ffi::c_char) = (kani::any(), kani::any(), Argument::free());
        let times: [i64; 4] = kani::any();
        let given = if kani::any() { times.as_ptr().cast() } else { core::ptr::null() };
        calls::same(utimensat(fd, path, given, flags) as isize, |m| {
            const NOW: i64 = 0x3fffffff;
            const OMIT: i64 = 0x3ffffffe;
            let absent = given.is_null() || times[1] == NOW && times[3] == NOW;
            let sent = if absent { 0 } else { given.addr() };
            let r = m.call(numbers::utimensat, &[fd.register(), path.addr(), sent, flags.register()]);
            if r != -38 || flags != 0 { return m.ret(r); }
            let want = if absent {
                None
            } else {
                for ns in [times[1], times[3]] {
                    if ns as u64 >= 1_000_000_000 {
                        return m.ret(if ns == NOW || ns == OMIT { -38 } else { -22 });
                    }
                }
                Some([times[0], times[1] / 1000, times[2], times[3] / 1000])
            };
            let ptr = calls::CALLS[1][3];
            same_timeval(0, want);
            assert!((ptr == 0) == absent);
            let r = m.call(numbers::futimesat, &[fd.register(), path.addr(), ptr]);
            let r = if r == -38 && fd == HERE {
                same_timeval(1, want);
                m.call(numbers::utimes, &[path.addr(), ptr])
            } else { r };
            m.ret(r)
        });
    }
}
