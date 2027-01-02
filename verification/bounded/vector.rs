//! See `calls.rs`.
use crate::vector::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {crate::vector::raw as native, calls::words6 as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

calls! { all, native => model, crate::vector::__errno_location, velc_thread::cancel::syscall_cp:
    point readv(d, v, n) => readv [d, v, n];
    point writev(d, v, n) => writev [d, v, n];
    call __velc_writev_plain(d, v, n) => writev [d, v, n];
    point preadv(d, v, n, o) => preadv [d, v, n, o, o >> 32];
}

// musl src/select/{ppoll,pselect}.c copies a timespec and passes an 8-byte mask.
static mut POLL_TIME: Option<(i64, i64)> = None;
static mut POLL_MASK: (usize, usize) = (0, 0);

unsafe fn timed_kernel(
    n: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    let (time, mask) = if n == numbers::pselect6 {
        let [addr, size] = unsafe { core::ptr::with_exposed_provenance::<[usize; 2]>(f).read() };
        (e, (addr, size))
    } else {
        (c, (d, e))
    };
    unsafe {
        POLL_MASK = mask;
        let raw = calls::kernel(n, a, b, c, d, e, f);
        if time != 0 {
            let p = core::ptr::with_exposed_provenance_mut::<[i64; 2]>(time);
            let [sec, nsec] = p.read();
            POLL_TIME = Some((sec, nsec));
            // Some Linux returns leave the timeout unchanged.
            if kani::any() {
                p.write(kani::any());
            }
        }
        raw
    }
}

mod timed_gate {
    use super::calls;
    #[cfg(target_arch = "x86_64")]
    use super::timed_kernel;
    #[cfg(target_arch = "aarch64")]
    point!(crate::arch::syscall);
    #[cfg(target_arch = "x86_64")]
    point!(timed_kernel);
    pub(super) unsafe fn enter(
        n: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize {
        unsafe { point(n, a, b, c, d, e, f) }
    }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, timed_kernel)
)]
#[kani::stub(velc_thread::cancel::syscall_cp, timed_gate::enter)]
#[kani::stub(crate::vector::__errno_location, calls::errno)]
fn timed_waits() {
    use crate::checks::Timespec;
    use calls::Argument;
    let (select, has_time, n, count, before, sec, nsec): (bool, bool, i32, usize, i32, i64, i64) =
        kani::any();
    let (r, w, e): (*mut FdSet, *mut FdSet, *mut FdSet) =
        (Argument::free(), Argument::free(), Argument::free());
    let fds: *mut PollFd = Argument::free();
    let mask: *const SignalSet = Argument::free();
    let ts = Timespec { sec, nsec };
    let time = if has_time {
        &raw const ts
    } else {
        core::ptr::null()
    };
    unsafe { calls::ERRNO = before };
    let result = unsafe {
        if select {
            pselect(n, r, w, e, time, mask)
        } else {
            ppoll(fds, count, time, mask)
        }
    };
    let (observed, pack, words) = unsafe { (POLL_TIME, POLL_MASK, calls::CALLS[0]) };
    kani::assert(
        pack == (mask.addr(), 8),
        "timed wait passes the native signal mask and size",
    );
    assert!(observed == has_time.then_some((sec, nsec)) && ts.sec == sec && ts.nsec == nsec);
    let scratch = words[if select { 5 } else { 3 }];
    assert!(if has_time {
        scratch != time.addr() && scratch != 0
    } else {
        scratch == 0
    });
    let expected = if select {
        calls::one_call(
            "point",
            numbers::pselect6,
            &[
                n.register(),
                r.addr(),
                w.addr(),
                e.addr(),
                scratch,
                words[6],
            ],
            before,
        )
    } else {
        calls::one_call(
            "point",
            numbers::ppoll,
            &[fds.addr(), count, scratch, mask.addr(), 8],
            before,
        )
    };
    assert!(result == expected as i32);
}

flows! { [native = model, crate::vector::__errno_location = calls::errno,
          velc_thread::cancel::syscall_cp = point]
    write_at {
        let (fd, v, n, mut at): (i32, *const Iovec, i32, i64) = (kani::any(), Argument::free(), kani::any(), kani::any());
        let r = pwritev(fd, v, n, at);
        if at == -1 {
            at -= 1;
        }
        calls::same(r, |m| {
            let words = [fd.register(), v.addr(), n.register(), at as usize, (at >> 32) as usize, 0x20];
            let r = m.point(numbers::pwritev2, &words);
            if r != -95 && r != -38 {
                return m.ret(r);
            }
            let flags = m.call(numbers::fcntl, &[fd.register(), 3]);
            if m.ret(flags) & 0x400 != 0 {
                return m.ret(-95);
            }
            let r = m.point(numbers::pwritev, &words[..5]);
            m.ret(r)
        });
    }
    with_flags {
        let (fd, v, n, at, flags): (i32, *const Iovec, i32, i64, i32) =
            (kani::any(), Argument::free(), kani::any(), kani::any(), kani::any());
        let write: bool = kani::any();
        let r = if write { pwritev2(fd, v, n, at, flags) } else { preadv2(fd, v, n, at, flags) };
        calls::same(r, |m| {
            let pick = |a, b| if write { a } else { b };
            let words = [fd.register(), v.addr(), n.register(), at as usize, (at >> 32) as usize, flags.register()];
            let r = if flags != 0 {
                m.point(pick(numbers::pwritev2, numbers::preadv2), &words)
            } else if at == -1 {
                m.point(pick(numbers::writev, numbers::readv), &words[..3])
            } else {
                m.point(pick(numbers::pwritev, numbers::preadv), &words[..5])
            };
            m.ret(r)
        });
    }
}
