//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[path = "numbers.rs"]
mod numbers;

point!(crate::arch::syscall);
fn page(address: usize) -> usize {
    address & !4095
}
calls! { all, crate::arch::native_syscall, crate::linux::__errno_location, crate::linux::__velc_syscall_cp:
    call __munmap(a, n) => munmap [a, n];
    call __mprotect(a, n, p) => mprotect [page(a.addr()), page(a.addr().wrapping_add(n).wrapping_add(4095)).wrapping_sub(page(a.addr())), p];
    call __lsysinfo(p) => sysinfo [p];
    call personality(p) => personality [p];
    call __velc_prctl(o, a, b, c, d) => prctl [o, a, b, c, d];
    point pause() => ppoll [0, 0, 0, 0, 8];
}

/// Rows with conditions that come before the call.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, calls::kernel)]
#[kani::stub(crate::linux::__errno_location, calls::errno)]
fn mappings() {
    use calls::Argument;
    let (p, n, m, prot, flags, fd): (*mut core::ffi::c_void, usize, usize, i32, i32, i32) = (
        Argument::free(),
        kani::any(),
        kani::any(),
        kani::any(),
        kani::any(),
        kani::any(),
    );
    let (fifth, off, before): (usize, i64, i32) = (kani::any(), kani::any(), kani::any());
    unsafe { calls::ERRNO = before };
    let refused = |r: *mut core::ffi::c_void, e: i32| unsafe {
        assert!(r.addr() == usize::MAX && calls::ERRNO == e && calls::COUNT == 0);
    };
    if kani::any() {
        let r = __velc_mremap(p.addr(), n, m, flags, fifth);
        if m >= isize::MAX as usize {
            return refused(r, 12);
        }
        let new = if flags & 2 != 0 { fifth } else { 0 };
        let want = calls::one_call(
            "call",
            numbers::mremap,
            &[p.addr(), n, m, flags.register(), new],
            before,
        );
        assert!(r.addr() == want);
    } else {
        let r = unsafe { __mmap(p, n, prot, flags, fd, off) };
        // OFF_MASK of musl for pages of 4096 bytes and a `long` of 64 bits.
        if off & 4095 != 0 {
            return refused(r, 22);
        }
        if n >= isize::MAX as usize {
            return refused(r, 12);
        }
        let anonymous = p.is_null() && flags & 0x20 != 0 && flags & 0x10 == 0;
        if anonymous && unsafe { calls::ANSWERS[0] } == 1usize.wrapping_neg() {
            assert!(r.addr() == usize::MAX && unsafe { calls::ERRNO } == 12);
            return;
        }
        let words = [
            p.addr(),
            n,
            prot.register(),
            flags.register(),
            fd.register(),
            off as usize,
        ];
        assert!(r.addr() == calls::one_call("call", numbers::mmap, &words, before));
    }
}

/// The commands that musl sends as they are; the others need several calls.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, calls::kernel)]
#[kani::stub(crate::linux::__errno_location, calls::errno)]
#[kani::stub(crate::linux::__velc_syscall_cp, point)]
fn control() {
    use calls::Argument;
    let (fd, command, arg, before): (i32, i32, usize, i32) =
        (kani::any(), kani::any(), kani::any(), kani::any());
    kani::assume(command != 9 && command != 1030);
    unsafe { calls::ERRNO = before };
    let r = __velc_fcntl(fd, command, arg);
    // F_SETFL adds O_LARGEFILE, and F_SETLKW is a cancellation point.
    let sent = if command == 4 { arg | 0x20000 } else { arg };
    let kind = if command == 7 { "point" } else { "call" };
    let words = [fd.register(), command.register(), sent];
    assert!(r == calls::one_call(kind, numbers::fcntl, &words, before) as i32);
}

/// What `ppoll` reads: the time, if there is one.
static mut TIME: Option<(i64, i64)> = None;
unsafe fn waits(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let time: *const (i64, i64) = core::ptr::with_exposed_provenance(c);
    unsafe {
        TIME = if time.is_null() {
            None
        } else {
            Some(time.read())
        };
        calls::kernel(n, a, b, c, d, e, f)
    }
}
/// AArch64 has only `ppoll`.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, waits)]
#[kani::stub(crate::linux::__errno_location, calls::errno)]
#[kani::stub(crate::linux::__velc_syscall_cp, point)]
fn polling() {
    use calls::Argument;
    let (fds, n, time, before): (*mut PollFd, usize, i32, i32) =
        (Argument::free(), kani::any(), kani::any(), kani::any());
    unsafe { calls::ERRNO = before };
    let r = unsafe { poll(fds, n, time) };
    let want = calls::one_call("point", numbers::ppoll, &[fds.addr(), n], before);
    assert!(r == want as i32 && unsafe { calls::CALLS[0][4] == 0 && calls::CALLS[0][5] == 8 });
    let long = i64::from(time);
    assert!(
        unsafe { TIME }
            == if time < 0 {
                None
            } else {
                Some((long / 1000, long % 1000 * 1_000_000))
            }
    );
}

flows! { [crate::arch::native_syscall = calls::kernel, crate::linux::__errno_location = calls::errno]
    duplicate_closed_on_exec {
        let (fd, arg): (i32, usize) = (kani::any(), kani::any());
        calls::same(__velc_fcntl(fd, 1030, arg) as isize, |m| {
            let n = numbers::fcntl;
            let r = m.call(n, &[fd.register(), 1030, arg]);
            if r != -22 {
                if r >= 0 {
                    m.call(n, &[r as usize, 2, 1]);
                }
                return m.ret(r);
            }
            let r = m.call(n, &[fd.register(), 1030, 0]);
            if r != -22 {
                if r >= 0 {
                    m.call(numbers::close, &[r as usize]);
                }
                return m.ret(-22);
            }
            let r = m.call(n, &[fd.register(), 0, arg]);
            if r >= 0 {
                m.call(n, &[r as usize, 2, 1]);
            }
            m.ret(r)
        });
    }
}

/// The kind and the number that `F_GETOWN_EX` gives.
static mut OWNER: [i32; 2] = [0; 2];
unsafe fn owners(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        let answer = calls::kernel(n, a, b, c, d, e, f);
        if b == 16 && answer == 0 {
            OWNER = kani::any();
            core::ptr::with_exposed_provenance_mut::<[i32; 2]>(c).write(OWNER);
        }
        answer
    }
}
flows! { [crate::arch::native_syscall = owners, crate::linux::__errno_location = calls::errno]
    owner {
        let (fd, arg): (i32, usize) = (kani::any(), kani::any());
        calls::same(__velc_fcntl(fd, 9, arg) as isize, |m| {
            let r = m.call(numbers::fcntl, &[fd.register(), 16]);
            if r == -22 {
                return m.call(numbers::fcntl, &[fd.register(), 9, arg]);
            }
            if r != 0 {
                return m.ret(r);
            }
            let [kind, id] = OWNER;
            (if kind == 2 { id.wrapping_neg() } else { id }) as isize
        });
    }
}
