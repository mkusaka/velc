//! See `calls.rs`.
use super::*;
use vstd::prelude::Tracked;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words6 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);
static mut CONF: Option<i32> = None;
static mut CONF_REPLY: (i64, i32, i32) = (0, 0, 0);

extern "C" fn conf_reply(name: i32) -> i64 {
    unsafe {
        let prior = CONF;
        let (result, before, after) = CONF_REPLY;
        kani::assert(
            prior.is_none() && calls::ERRNO == before,
            "legacy capacity delegate sees caller errno",
        );
        CONF = Some(name);
        calls::ERRNO = after;
        result
    }
}

// musl 1.2.6 src/conf/legacy.c and the selector values in include/unistd.h.
#[kani::proof]
#[kani::stub(super::sysconf, conf_reply)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn legacy_capacity() {
    let (value, before, after, which): (i64, i32, i32, u8) = kani::any();
    unsafe {
        CONF_REPLY = (value, before, after);
        calls::ERRNO = before;
    }
    let (got, name, expected) = match which & 3 {
        0 => (i64::from(get_nprocs_conf()), 83, i64::from(value as i32)),
        1 => (i64::from(get_nprocs()), 84, i64::from(value as i32)),
        2 => (get_phys_pages(), 85, value),
        _ => (get_avphys_pages(), 86, value),
    };
    let query = unsafe { CONF };
    kani::assert(
        query == Some(name),
        "legacy capacity selects the matching sysconf query",
    );
    assert!(got == expected && unsafe { calls::ERRNO } == after);
}

static mut WAITS: usize = 0;
/// In place of the wait for the threads that use shared memory.
fn no_users(_: Tracked<crate::seen::Comer>) -> Tracked<crate::vm::guests::Empty> {
    unsafe {
        assert!(calls::COUNT == 0);
        WAITS += 1;
    }
    Tracked::assume_new()
}
static mut PAGE: usize = 4096;
fn vector(kind: usize) -> usize {
    assert!(kind == 6);
    unsafe { PAGE }
}
calls! { all, native => model, velc_base::errno::__errno_location, velc_thread::cancel::syscall_cp:
    call __lsysinfo(p) => sysinfo [p];
    call personality(p) => personality [p];
    call __velc_prctl(o, a, b, c, d) => prctl [o, a, b, c, d];
    #[cfg(target_arch = "aarch64")]
    point pause() => ppoll [0, 0, 0, 0, 8];
    #[cfg(target_arch = "x86_64")]
    point pause() => pause [];
}

/// musl defines PAGESIZE=4096 on x86-64, but not on AArch64.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
#[kani::stub(velc_base::auxv::value, vector)]
fn protect() {
    #[cfg(target_arch = "x86_64")]
    protect_pages(4096);
    #[cfg(target_arch = "aarch64")]
    match kani::any() {
        0 => protect_pages(4096),
        1 => protect_pages(16384),
        _ => protect_pages(65536),
    }
}
fn protect_pages(size: usize) {
    use calls::Argument;
    let (p, n, prot, before): (*mut core::ffi::c_void, usize, i32, i32) =
        (Argument::free(), kani::any(), kani::any(), kani::any());
    unsafe {
        PAGE = size;
        calls::ERRNO = before;
    }
    let r = unsafe { __mprotect(p, n, prot) };
    let start = p.addr() & !(size - 1);
    let end = p.addr().wrapping_add(n).wrapping_add(size - 1) & !(size - 1);
    let words = [start, end.wrapping_sub(start), prot.register()];
    assert!(r == calls::one_call("call", numbers::mprotect, &words, before) as i32);
}

#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
#[kani::stub(crate::vm::wait, no_users)]
fn unmap() {
    use calls::Argument;
    let (p, n, before): (*mut core::ffi::c_void, usize, i32) =
        (Argument::free(), kani::any(), kani::any());
    unsafe { calls::ERRNO = before };
    let r = unsafe { __munmap(p, n) };
    assert!(r == calls::one_call("call", numbers::munmap, &[p.addr(), n], before) as i32);
    assert!(unsafe { WAITS } == 1);
}

/// Rows with conditions that come before the call.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
#[kani::stub(crate::vm::wait, no_users)]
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
        assert!(unsafe { WAITS } == (flags & 2 != 0) as usize);
    } else {
        let r = unsafe { __mmap(p, n, prot, flags, fd, off) };
        // OFF_MASK of musl for pages of 4096 bytes and a `long` of 64 bits.
        if off & 4095 != 0 {
            return refused(r, 22);
        }
        if n >= isize::MAX as usize {
            return refused(r, 12);
        }
        assert!(unsafe { WAITS } == (flags & 0x10 != 0) as usize);
        let anonymous = p.is_null() && flags & 0x20 != 0 && flags & 0x10 == 0;
        let words = [
            p.addr(),
            n,
            prot.register(),
            flags.register(),
            fd.register(),
            off as usize,
        ];
        if anonymous && unsafe { calls::ANSWERS[0] } == 1usize.wrapping_neg() {
            calls::one_request("call", numbers::mmap, &words);
            assert!(r.addr() == usize::MAX && unsafe { calls::ERRNO } == 12);
        } else {
            assert!(r.addr() == calls::one_call("call", numbers::mmap, &words, before));
        }
    }
}

/// The commands that musl sends as they are; the others need several calls.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
#[kani::stub(velc_thread::cancel::syscall_cp, point)]
fn control() {
    use calls::Argument;
    let (fd, command, arg, before): (i32, i32, usize, i32) =
        (kani::any(), kani::any(), kani::any(), kani::any());
    kani::assume(command != 9 && command != 1030);
    unsafe { calls::ERRNO = before };
    let r = __velc_fcntl(fd, command, arg);
    // F_SETFL adds O_LARGEFILE, and F_SETLKW is a cancellation point.
    // x86-64 takes bits/fcntl.h from musl's generic architecture directory.
    let largefile = if cfg!(target_arch = "x86_64") {
        0o100000
    } else {
        0o400000
    };
    let sent = if command == 4 { arg | largefile } else { arg };
    let kind = if command == 7 { "point" } else { "call" };
    let words = [fd.register(), command.register(), sent];
    assert!(r == calls::one_call(kind, numbers::fcntl, &words, before) as i32);
}

/// What `ppoll` reads: the time, if there is one.
#[cfg(target_arch = "aarch64")]
static mut TIME: Option<(i64, i64)> = None;
#[cfg(target_arch = "aarch64")]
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
#[cfg(target_arch = "aarch64")]
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, waits)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
#[kani::stub(velc_thread::cancel::syscall_cp, point)]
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

/// musl calls SYS_poll directly when it exists.
#[cfg(target_arch = "x86_64")]
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
#[kani::stub(velc_thread::cancel::syscall_cp, point)]
fn polling() {
    use calls::Argument;
    let (fds, n, time, before): (*mut PollFd, usize, i32, i32) =
        (Argument::free(), kani::any(), kani::any(), kani::any());
    unsafe { calls::ERRNO = before };
    let r = unsafe { poll(fds, n, time) };
    let words = [fds.addr(), n, time.register()];
    assert!(r == calls::one_call("point", numbers::poll, &words, before) as i32);
}

flows! { [native = model, velc_base::errno::__errno_location = calls::errno]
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
flows! { [native = owners, velc_base::errno::__errno_location = calls::errno]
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
