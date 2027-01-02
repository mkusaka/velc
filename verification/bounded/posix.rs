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

// musl src/unistd/readlink{,at}.c: a private byte for a zero-length request.
static mut LINK_PROBE: bool = false;

unsafe fn link_kernel(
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
        if LINK_PROBE && raw == 1 {
            #[cfg(target_arch = "aarch64")]
            let out = c;
            #[cfg(target_arch = "x86_64")]
            let out = if n == numbers::readlink { b } else { c };
            core::ptr::with_exposed_provenance_mut::<u8>(out).write(kani::any());
        }
        raw
    }
}

#[cfg(target_arch = "x86_64")]
fn link_native(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    unsafe { link_kernel(n, a, b, c, d, e, 0) }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, link_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(crate::posix::sys5, link_native))]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn link_target() {
    use calls::Argument;
    let (at, fd, n, before): (bool, i32, usize, i32) = kani::any();
    let path = Argument::free();
    let old: u8 = kani::any();
    let mut sentinel = old;
    let supplied = n == 0 && kani::any();
    let out = if supplied {
        (&raw mut sentinel).cast()
    } else {
        Argument::free()
    };
    unsafe {
        calls::ERRNO = before;
        LINK_PROBE = n == 0;
    }
    let result = unsafe {
        if at {
            readlinkat(fd, path, out, n)
        } else {
            readlink(path, out, n)
        }
    };
    let [_, a, b, c, d, _, _] = unsafe { calls::CALLS[0] };
    #[cfg(target_arch = "aarch64")]
    let (p, b, limit) = (b, c, d);
    #[cfg(target_arch = "x86_64")]
    let (p, b, limit) = if at { (b, c, d) } else { (a, b, c) };
    let _ = a;
    kani::assert(
        p == path.addr() && limit == n.max(1),
        "readlink forwards the path and effective capacity",
    );
    if n == 0 {
        kani::assert(
            b != 0 && (!supplied || b != out.addr()) && sentinel == old,
            "readlink isolates the caller from the private scratch write",
        );
    } else {
        assert!(b == out.addr());
    }
    let raw = unsafe { calls::ANSWERS[0] };
    kani::assume(calls::failed(raw) || raw <= n.max(1).min(i32::MAX as usize));
    #[cfg(target_arch = "aarch64")]
    let expected = calls::one_call(
        "call",
        numbers::readlinkat,
        &[
            if at { fd.register() } else { HERE.register() },
            path.addr(),
            b,
            n.max(1),
        ],
        before,
    );
    #[cfg(target_arch = "x86_64")]
    let expected = if at {
        calls::one_call(
            "call",
            numbers::readlinkat,
            &[fd.register(), path.addr(), b, n.max(1)],
            before,
        )
    } else {
        calls::one_call(
            "call",
            numbers::readlink,
            &[path.addr(), b, n.max(1)],
            before,
        )
    };
    assert!(
        result
            == if n == 0 && expected != usize::MAX {
                0
            } else {
                expected as isize
            }
    );
}

static mut UTC_CALL: Option<(i32, usize)> = None;
static mut UTC_REPLY: Option<i32> = None;
static mut UTC_TIME: (i64, i64) = (0, 0);
static mut UTC_BEFORE: i32 = 0;

unsafe extern "C" fn utc_clock(clock: i32, out: *mut Timespec) -> i32 {
    unsafe {
        let previous = UTC_CALL;
        assert!(previous.is_none());
        UTC_CALL = Some((clock, out.addr()));
        assert!(calls::ERRNO == UTC_BEFORE);
        if let Some(errno) = UTC_REPLY {
            calls::ERRNO = errno;
            -1
        } else {
            let (sec, nsec) = UTC_TIME;
            out.write(Timespec { sec, nsec });
            0
        }
    }
}

#[kani::proof]
#[kani::stub(crate::posix::__clock_gettime, utc_clock)]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn utc_base() {
    let (base, before): (i32, i32) = kani::any();
    let reply = calls::possible_errno();
    let writes = base == 1 && reply.is_none();
    let (old, sample, guard): ((i64, i64), (i64, i64), (i64, i64)) = kani::any();
    let mut ts = [
        Timespec {
            sec: old.0,
            nsec: old.1,
        },
        Timespec {
            sec: guard.0,
            nsec: guard.1,
        },
    ];
    let out = if base == 1 || kani::any() {
        ts.as_mut_ptr()
    } else {
        core::ptr::without_provenance_mut(kani::any())
    };
    unsafe {
        UTC_REPLY = reply;
        UTC_TIME = sample;
        UTC_BEFORE = before;
        calls::ERRNO = before;
        let result = timespec_get(out, base);
        let called = UTC_CALL;
        kani::assert(
            called == (base == 1).then_some((0, out.addr())),
            "timespec_get requests realtime only for TIME_UTC",
        );
        assert!(result == i32::from(writes));
        assert!((ts[0].sec, ts[0].nsec) == if writes { sample } else { old });
        assert!((ts[1].sec, ts[1].nsec) == guard);
        assert!(
            calls::ERRNO
                == if base == 1 {
                    reply.unwrap_or(before)
                } else {
                    before
                }
        );
    }
}

// musl src/stat/__xstat.c ignores the version and calls the matching C entry.
static mut OLD_STAT: (u8, i32, usize, usize, i32) = (u8::MAX, 0, 0, 0, 0);
static mut STAT_RESULT: i32 = 0;
static mut STAT_ERRNO: i32 = 0;
static mut STAT_BEFORE: i32 = 0;
static mut STAT_BYTE: (usize, bool, bool, u8, u8) = (usize::MAX, false, false, 0, 0);

unsafe fn stat_reply(
    kind: u8,
    fd: i32,
    path: *const core::ffi::c_char,
    out: *mut Stat,
    flags: i32,
) -> i32 {
    unsafe {
        kani::assert(
            OLD_STAT.0 == u8::MAX && calls::ERRNO == STAT_BEFORE,
            "legacy stat delegate sees the caller errno",
        );
        OLD_STAT = (kind, fd, path.addr(), out.addr(), flags);
        let (at, initialized, writes, original, byte) = STAT_BYTE;
        if at < size_of::<Stat>() {
            let cell = out.cast::<u8>().add(at);
            if initialized {
                kani::assert(
                    cell.read() == original,
                    "legacy stat output reaches the delegate unchanged",
                );
            }
            if writes {
                cell.write(byte);
            }
        }
        calls::ERRNO = STAT_ERRNO;
        STAT_RESULT
    }
}

unsafe extern "C" fn stat_path(path: *const core::ffi::c_char, out: *mut Stat) -> i32 {
    unsafe { stat_reply(0, 0, path, out, 0) }
}
unsafe extern "C" fn stat_link(path: *const core::ffi::c_char, out: *mut Stat) -> i32 {
    unsafe { stat_reply(1, 0, path, out, 0) }
}
unsafe extern "C" fn stat_fd(fd: i32, out: *mut Stat) -> i32 {
    unsafe { stat_reply(2, fd, core::ptr::null(), out, 0) }
}
unsafe extern "C" fn stat_at(
    fd: i32,
    path: *const core::ffi::c_char,
    out: *mut Stat,
    flags: i32,
) -> i32 {
    unsafe { stat_reply(3, fd, path, out, flags) }
}

#[kani::proof]
#[kani::stub(crate::posix::stat, stat_path)]
#[kani::stub(crate::posix::lstat, stat_link)]
#[kani::stub(crate::posix::__fstat, stat_fd)]
#[kani::stub(crate::posix::__fstatat, stat_at)]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn stat_compat() {
    let (fd, flags, version, before): (i32, i32, i32, i32) = kani::any();
    let kind = kani::any::<u8>() & 3;
    let (failure, initialized, alias, changes_errno): (bool, bool, bool, bool) = kani::any();
    let retval = if failure { -1 } else { 0 };
    let after = if changes_errno { kani::any() } else { before };
    let (sample, byte, old, path_byte, next, path_at): (u8, u8, u8, u8, u8, u8) = kani::any();
    let mut name = [path_byte, next, 0];
    let at = usize::from(sample) % 160;
    let path_at = usize::from(path_at) % 159;
    let mut bytes = core::mem::MaybeUninit::<[u64; 20]>::uninit();
    const _: () = assert!(size_of::<Stat>() <= 144 && align_of::<Stat>() <= 8);
    unsafe {
        let p = bytes.as_mut_ptr().cast::<u8>();
        let out = p.add(8).cast::<Stat>();
        let path: *const core::ffi::c_char = if alias {
            p.add(path_at).cast()
        } else {
            name.as_mut_ptr().cast()
        };
        if alias {
            p.add(path_at).write(path_byte);
            p.add(path_at + 1).write(0);
        }
        let in_out = (8..8 + size_of::<Stat>()).contains(&at);
        let path_byte_at = alias && at == path_at;
        let path_end_at = alias && at == path_at + 1;
        let has_old = initialized || !in_out || path_byte_at || path_end_at;
        let original = if path_byte_at {
            path_byte
        } else if path_end_at {
            0
        } else {
            old
        };
        if has_old {
            p.add(at).write(original);
        }
        let written = in_out && kani::any();
        STAT_RESULT = retval;
        STAT_ERRNO = after;
        STAT_BEFORE = before;
        STAT_BYTE = (at.wrapping_sub(8), has_old, written, original, byte);
        calls::ERRNO = before;
        let result = match kind {
            0 => __xstat(version, path, out),
            1 => __lxstat(version, path, out),
            2 => __fxstat(version, fd, out),
            _ => __fxstatat(version, fd, path, out, flags),
        };
        let got = OLD_STAT;
        let descriptor = if kind < 2 { 0 } else { fd };
        let pathname = if kind == 2 { 0 } else { path.addr() };
        let options = if kind == 3 { flags } else { 0 };
        kani::assert(
            got == (kind, descriptor, pathname, out.addr(), options),
            "legacy stat forwards to the matching C entry",
        );
        if written || has_old {
            kani::assert(
                p.add(at).read() == if written { byte } else { original },
                "legacy stat leaves the delegate's output and caller frame unchanged",
            );
        }
        assert!(result == retval);
        kani::assert(
            calls::ERRNO == after,
            "legacy stat retains the delegate errno",
        );
        assert!(name[0] == path_byte && name[1] == next && name[2] == 0);
    }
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

static mut DELAY_REQUEST: Option<(i64, i64)> = None;
static mut DELAY_LEFT: Option<i64> = None;

unsafe fn delay_kernel(
    n: usize,
    req: usize,
    rem: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
) -> usize {
    unsafe {
        let res = calls::kernel(n, req, rem, a, b, c, d);
        if n == numbers::nanosleep {
            let time = core::ptr::with_exposed_provenance::<Timespec>(req);
            DELAY_REQUEST = Some(((*time).sec, (*time).nsec));
            if res == 4usize.wrapping_neg() && kani::any() {
                let seconds = (kani::any::<u64>() >> 1) as i64;
                let nanos = i64::from(kani::any::<u32>() % 1_000_000_000);
                core::ptr::with_exposed_provenance_mut::<Timespec>(rem).write(Timespec {
                    sec: seconds,
                    nsec: nanos,
                });
                DELAY_LEFT = Some(seconds);
            }
        }
        res
    }
}

#[cfg(target_arch = "x86_64")]
unsafe fn delay_point(
    n: usize,
    req: usize,
    rem: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
) -> usize {
    unsafe {
        calls::POINTS += 1;
        calls::NEXT = true;
        delay_kernel(n, req, rem, a, b, c, d)
    }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, delay_kernel)
)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(velc_thread::cancel::syscall_cp, point)
)]
#[cfg_attr(
    target_arch = "x86_64",
    kani::stub(velc_thread::cancel::syscall_cp, delay_point)
)]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn delays() {
    let (n, before): (u32, i32) = (kani::any(), kani::any());
    let micro: bool = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    let result = if micro { usleep(n) as u32 } else { sleep(n) };
    let request = if micro {
        ((n / 1_000_000) as i64, ((n % 1_000_000) * 1000) as i64)
    } else {
        (n as i64, 0)
    };
    let status = calls::one_call("point", numbers::nanosleep, &[], before) as i32;
    unsafe {
        let seen = DELAY_REQUEST;
        kani::assert(
            seen == Some(request) && calls::CALLS[0][1] == calls::CALLS[0][2],
            "delay request and remainder alias",
        );
        let remaining = DELAY_LEFT.unwrap_or(request.0) as u32;
        assert!(
            result
                == if micro {
                    status as u32
                } else if status == 0 {
                    0
                } else {
                    remaining
                }
        );
    }
}

static mut TIMER_INPUT: Option<[i64; 4]> = None;
static mut TIMER_OLD: [i64; 4] = [0; 4];

unsafe fn interval_kernel(
    n: usize,
    which: usize,
    new: usize,
    old: usize,
    a: usize,
    b: usize,
    c: usize,
) -> usize {
    unsafe {
        let at = calls::COUNT;
        calls::kernel(n, which, new, old, a, b, c);
        let res = (calls::possible_errno().unwrap_or(0) as usize).wrapping_neg();
        calls::ANSWERS[at] = res;
        kani::assert(new != old, "alarm input and output are disjoint");
        TIMER_INPUT = Some(core::ptr::with_exposed_provenance::<[i64; 4]>(new).read());
        if res == 0 {
            core::ptr::with_exposed_provenance_mut::<[i64; 4]>(old).write(TIMER_OLD);
        }
        res
    }
}

#[cfg(target_arch = "x86_64")]
fn interval_native(n: usize, which: usize, new: usize, old: usize, a: usize, b: usize) -> usize {
    unsafe { interval_kernel(n, which, new, old, a, b, 0) }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, interval_kernel)
)]
#[cfg_attr(
    target_arch = "x86_64",
    kani::stub(crate::posix::sys5, interval_native)
)]
#[kani::stub(crate::posix::__errno_location, calls::errno)]
fn alarms() {
    let (n, interval, before): (u32, u32, i32) = kani::any();
    let fine: bool = kani::any();
    let old_sec = (kani::any::<u64>() >> 1) as i64;
    let old_us = i64::from(kani::any::<u32>() % 1_000_000);
    unsafe {
        calls::ERRNO = before;
        TIMER_OLD = [
            (kani::any::<u64>() >> 1) as i64,
            i64::from(kani::any::<u32>() % 1_000_000),
            old_sec,
            old_us,
        ];
    }
    let result = if fine { ualarm(n, interval) } else { alarm(n) };
    let expected = if fine {
        [0, interval as i64, 0, n as i64]
    } else {
        [0, 0, n as i64, 0]
    };
    let status = calls::one_call("call", numbers::setitimer, &[0], before) as i32;
    let same = unsafe { TIMER_INPUT }.is_some_and(|[is, iu, vs, vu]| {
        is == expected[0] && iu == expected[1] && vs == expected[2] && vu == expected[3]
    });
    kani::assert(same, "alarm installs the requested timer");
    let want = match (fine, status) {
        (false, 0) => (old_sec as u32).wrapping_add(u32::from(old_us != 0)),
        (true, 0) => (old_sec as u32)
            .wrapping_mul(1_000_000)
            .wrapping_add(old_us as u32),
        (false, _) => 0,
        // musl does not initialize the old timer on a failing ualarm.
        (true, _) => u32::MAX,
    };
    assert!(result == want);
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
