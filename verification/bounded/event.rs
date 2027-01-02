//! See `calls.rs`.
use super::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::syscall as native, calls::array6 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

calls! { all, native => model, crate::__errno_location, velc_thread::cancel::syscall_cp:
    #[cfg(target_arch = "aarch64")]
    call epoll_create1(f) => epoll_create1 [f];
    call epoll_ctl(d,o,w,e) => epoll_ctl [d,o,w,e];
    #[cfg(target_arch = "aarch64")]
    point epoll_pwait(d,e,n,t,m) => epoll_pwait [d,e,n,t,m,8usize];
    #[cfg(target_arch = "aarch64")]
    point epoll_wait(d,e,n,t) => epoll_pwait [d,e,n,t,0usize,8usize];
    #[cfg(target_arch = "aarch64")]
    call eventfd(n,f) => eventfd2 [n,f];
    call timerfd_create(c,f) => timerfd_create [c,f];
    call timerfd_settime(d,f,n,o) => timerfd_settime [d,f,n,o];
    call timerfd_gettime(d,o) => timerfd_gettime [d,o];
    #[cfg(target_arch = "aarch64")]
    call signalfd(d,m,f) => signalfd4 [d,m,8usize,f];
}

/// The size has no meaning for the kernel, but C has to refuse some.
#[cfg(target_arch = "aarch64")]
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(crate::arch::native_syscall, calls::kernel)]
#[kani::stub(crate::__errno_location, calls::errno)]
fn size() {
    let (n, before): (i32, i32) = (kani::any(), kani::any());
    unsafe { calls::ERRNO = before };
    let r = epoll_create(n);
    if n <= 0 {
        assert!(r == -1 && unsafe { calls::COUNT == 0 && calls::ERRNO == 22 });
    } else {
        assert!(r == calls::one_call("call", numbers::epoll_create1, &[0], before) as i32);
    }
}

static mut TRANSFER: Option<(bool, i32, usize, usize)> = None;
static mut IO_RESULT: isize = 0;
static mut IO_ERRNO: Option<i32> = None;
static mut IO_BEFORE: i32 = 0;
static mut IO_WORD: u64 = 0;
static mut IO_AT: usize = 0;

unsafe extern "C" fn read_word(fd: i32, out: *mut c_void, n: usize) -> isize {
    unsafe {
        let previous = TRANSFER;
        kani::assert(previous.is_none(), "eventfd makes one I/O call");
        TRANSFER = Some((false, fd, out.addr(), n));
        assert!(calls::ERRNO == IO_BEFORE);
        if let Some(errno) = IO_ERRNO {
            calls::ERRNO = errno;
            return -1;
        }
        let at = IO_AT;
        if at < IO_RESULT as usize {
            out.cast::<u8>().add(at).write(IO_WORD.to_le_bytes()[at]);
        }
        IO_RESULT
    }
}

unsafe extern "C" fn write_word(fd: i32, input: *const c_void, n: usize) -> isize {
    unsafe {
        let previous = TRANSFER;
        kani::assert(previous.is_none(), "eventfd makes one I/O call");
        TRANSFER = Some((true, fd, input.addr(), n));
        kani::assert(
            input.cast::<u64>().read() == IO_WORD,
            "eventfd write operands",
        );
        assert!(calls::ERRNO == IO_BEFORE);
        if let Some(errno) = IO_ERRNO {
            calls::ERRNO = errno;
            -1
        } else {
            IO_RESULT
        }
    }
}

#[kani::proof]
#[kani::stub(super::read, read_word)]
#[kani::stub(super::write, write_word)]
fn word_io() {
    // musl linux/eventfd_{read,write}.c call the same interposable C I/O entry.
    let (fd, value, received, before): (i32, u64, u64, i32) = kani::any();
    let count = kani::any::<u8>() % 9;
    let error = calls::possible_errno();
    let old: [u64; 3] = kani::any();
    let mut words = old.map(core::mem::MaybeUninit::new);
    let initialized: bool = kani::any();
    if !initialized {
        words[1] = core::mem::MaybeUninit::uninit();
    }
    let at = usize::from(kani::any::<u8>() & 7);
    unsafe {
        calls::ERRNO = before;
        IO_BEFORE = before;
        IO_ERRNO = error;
        IO_RESULT = count as isize;
        IO_AT = at;
        let result = if kani::any() {
            IO_WORD = value;
            let result = eventfd_write(fd, value);
            let Some((write, actual_fd, _, n)) = TRANSFER else {
                panic!()
            };
            kani::assert(
                write && actual_fd == fd && n == 8,
                "eventfd write route and extent",
            );
            if initialized {
                assert!(words[1].assume_init() == old[1]);
            }
            result
        } else {
            IO_WORD = received;
            let out = words[1].as_mut_ptr();
            let result = eventfd_read(fd, out);
            let actual = TRANSFER;
            kani::assert(
                actual == Some((false, fd, out.addr(), 8)),
                "eventfd read operands",
            );
            let wrote = error.is_none() && at < count as usize;
            if wrote || initialized {
                let expected = if wrote { received } else { old[1] };
                assert!(out.cast::<u8>().add(at).read() == expected.to_le_bytes()[at]);
            }
            result
        };
        assert!(result == if error.is_none() && count == 8 { 0 } else { -1 });
        assert!(
            calls::ERRNO == error.unwrap_or(before)
                && words[0].assume_init() == old[0]
                && words[2].assume_init() == old[2]
        );
    }
}

#[cfg(target_arch = "x86_64")]
fn create(m: &mut calls::Musl, flags: i32) -> isize {
    let r = m.call(numbers::epoll_create1, &[flags as usize]);
    let r = if r == -38 && flags == 0 {
        m.call(numbers::epoll_create, &[1])
    } else {
        r
    };
    m.ret(r)
}

// musl's linux/epoll.c, linux/eventfd.c and linux/signalfd.c have old-syscall
// branches on x86-64. The packed event array is only passed through to Linux.
#[cfg(target_arch = "x86_64")]
flows! { [native = model, crate::__errno_location = calls::errno, velc_thread::cancel::syscall_cp = point]
    size {
        let n: i32 = kani::any();
        calls::same(epoll_create(n) as isize, |m| if n <= 0 { m.ret(-22) } else { create(m, 0) });
    }
    fallbacks {
        let (d, f): (i32, i32) = (kani::any(), kani::any());
        match kani::any::<u8>() {
            0 => calls::same(epoll_create1(f) as isize, |m| create(m, f)),
            1 => {
                let n: u32 = kani::any();
                calls::same(eventfd(n, f) as isize, |m| {
                    let r = m.call(numbers::eventfd2, &[n.register(), f.register()]);
                    let r = if r == -38 && f == 0 { m.call(numbers::eventfd, &[n.register()]) } else { r };
                    m.ret(r)
                });
            }
            2 => {
                let mask: *const c_void = Argument::free();
                calls::same(signalfd(d, mask, f) as isize, |m| {
                    let mut r = m.call(numbers::signalfd4, &[d.register(), mask.addr(), 8, f.register()]);
                    if r == -38 {
                        r = m.call(numbers::signalfd, &[d.register(), mask.addr(), 8]);
                        if r >= 0 {
                            if f & 0o2000000 != 0 { m.call(numbers::fcntl, &[r as usize, 2, 1]); }
                            if f & 0o4000 != 0 { m.call(numbers::fcntl, &[r as usize, 4, 0o4000]); }
                        }
                    }
                    m.ret(r)
                });
            }
            _ => {
                let (ev, n, timeout): (*mut c_void, i32, i32) = (Argument::free(), kani::any(), kani::any());
                let wait: bool = kani::any();
                let mask: *const c_void = if wait { core::ptr::null() } else { Argument::free() };
                let r = if wait { epoll_wait(d, ev, n, timeout) } else { epoll_pwait(d, ev, n, timeout, mask) };
                calls::same(r as isize, |m| {
                    let words = [d.register(), ev.addr(), n.register(), timeout.register(), mask.addr(), 8];
                    let r = m.point(numbers::epoll_pwait, &words);
                    let r = if r == -38 && mask.is_null() { m.point(numbers::epoll_wait, &words[..4]) } else { r };
                    m.ret(r)
                });
            }
        }
    }
}
