//! See `calls.rs`.
use super::*;
use crate::directory::getdents;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "x86_64")]
use {super::raw as native, calls::words4 as model};
#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};

calls! { all, native => model, velc_base::errno::__errno_location:
    plain getuid() => getuid [];
    plain getgid() => getgid [];
    plain geteuid() => geteuid [];
    plain getegid() => getegid [];
    plain getpgrp() => getpgid [0];
    call getpgid(p) => getpgid [p];
    call setpgid(p, g) => setpgid [p, g];
    call setpgrp() => setpgid [0, 0];
    call getsid(p) => getsid [p];
    call setsid() => setsid [];
    #[cfg(target_arch = "aarch64")]
    call mknod(p, m, d) => mknodat [(-100i32), p, m, d];
    #[cfg(target_arch = "x86_64")]
    call mknod(p, m, d) => mknod [p, m, d];
    call mknodat(f, p, m, d) => mknodat [f, p, m, d];
    #[cfg(target_arch = "aarch64")]
    call mkfifo(p, m) => mknodat [(-100i32), p, m | 0o10000, 0];
    #[cfg(target_arch = "x86_64")]
    call mkfifo(p, m) => mknod [p, m | 0o10000, 0];
    call mkfifoat(f, p, m) => mknodat [f, p, m | 0o10000, 0];
    call getdents(f, p, n) => getdents64 [f, p, if n > 0x7fff_ffff { 0x7fff_ffff } else { n }];
    call __velc_ioctl(f, r, a) => ioctl [f, r, a];
}

// musl src/linux/{brk,sbrk}.c: only a zero-increment break query is allowed.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn process_break() {
    use calls::Argument;
    let (change, delta, before): (bool, isize, i32) = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    if change {
        assert!(brk(Argument::free()) == -1 && unsafe { calls::COUNT == 0 && calls::ERRNO == 12 });
    } else {
        let p = sbrk(delta);
        if delta == 0 {
            calls::one_request("plain", numbers::brk, &[0]);
            assert!(p.addr() == unsafe { calls::ANSWERS[0] } && unsafe { calls::ERRNO } == before);
        } else {
            assert!(p.addr() == usize::MAX && unsafe { calls::COUNT == 0 && calls::ERRNO == 12 });
        }
    }
}

// musl src/stat/__xstat.c forwards the word at dev, not its address.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn legacy_device() {
    use calls::Argument;
    let path: *const c_char = Argument::free();
    let (at, version, fd, mode, dev, before): (bool, i32, i32, u32, u64, i32) = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    let result = unsafe {
        if at {
            __xmknodat(version, fd, path, mode, &dev)
        } else {
            __xmknod(version, path, mode, &dev)
        }
    };
    let at_words = [
        if at {
            fd.register()
        } else {
            (-100i32).register()
        },
        path.addr(),
        mode.register(),
        dev.register(),
    ];
    #[cfg(target_arch = "aarch64")]
    let want = calls::one_call("call", numbers::mknodat, &at_words, before);
    #[cfg(target_arch = "x86_64")]
    let want = if at {
        calls::one_call("call", numbers::mknodat, &at_words, before)
    } else {
        calls::one_call("call", numbers::mknod, &at_words[1..], before)
    };
    assert!(result == want as i32);
}

// musl src/stat/lchmod.c delegates to fchmodat with AT_SYMLINK_NOFOLLOW.
static mut CHMOD_AT: Option<(i32, usize, u32, i32)> = None;
static mut CHMOD_ERROR: Option<i32> = None;
static mut CHMOD_BEFORE: i32 = 0;

unsafe extern "C" fn chmod_at(fd: i32, path: *const c_char, mode: u32, flags: i32) -> i32 {
    unsafe {
        let previous = CHMOD_AT;
        assert!(previous.is_none() && calls::ERRNO == CHMOD_BEFORE);
        CHMOD_AT = Some((fd, path.addr(), mode, flags));
        if let Some(error) = CHMOD_ERROR {
            calls::ERRNO = error;
            -1
        } else {
            0
        }
    }
}

#[kani::proof]
#[kani::stub(super::fchmodat, chmod_at)]
fn symbolic_link_mode() {
    use calls::Argument;
    let path: *const c_char = Argument::free();
    let (mode, before): (u32, i32) = kani::any();
    let error = calls::possible_errno();
    unsafe {
        calls::ERRNO = before;
        CHMOD_BEFORE = before;
        CHMOD_ERROR = error;
        let result = lchmod(path, mode);
        let request = CHMOD_AT;
        kani::assert(request == Some((-100, path.addr(), mode, 0x100)), "lchmod preserves the symbolic link");
        assert!(result == if error.is_some() { -1 } else { 0 });
        assert!(calls::ERRNO == error.unwrap_or(before));
    }
}

// musl src/dirent/posix_getdents.c rejects flags before the kernel request.
#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn directory_records() {
    use crate::scan::posix_getdents;
    use calls::Argument;
    let (fd, flags, n, before): (i32, i32, usize, i32) = kani::any();
    let out: *mut c_void = Argument::free();
    unsafe {
        calls::ERRNO = before;
    }
    let result = unsafe { posix_getdents(fd, out, n, flags) };
    if flags == 0 {
        let want = calls::one_call(
            "call",
            numbers::getdents64,
            &[fd.register(), out.addr(), n.min(i32::MAX as usize)],
            before,
        );
        assert!(result == want as isize);
    } else {
        kani::assert(
            result == -1 && unsafe { calls::COUNT == 0 && calls::ERRNO == 95 },
            "posix_getdents refuses flags before calling Linux",
        );
    }
}

static mut CHMOD_FD: Option<u32> = None;
static mut CHMOD_PATH: [u8; 25] = [0; 25];

unsafe extern "C" fn chmod_name(out: *mut c_char, fd: u32) {
    unsafe {
        let before = CHMOD_FD;
        assert!(before.is_none());
        CHMOD_FD = Some(fd);
        out.cast::<[u8; 25]>().write(CHMOD_PATH);
    }
}

unsafe fn chmod_kernel(
    n: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        #[cfg(target_arch = "aarch64")]
        let path = (n == numbers::fchmodat).then_some(b);
        #[cfg(target_arch = "x86_64")]
        let path = (n == numbers::chmod).then_some(a);
        if let Some(path) = path {
            let at = usize::from(kani::any::<u8>() % 25);
            assert!(path != 0);
            assert!(
                core::ptr::with_exposed_provenance::<u8>(path)
                    .add(at)
                    .read()
                    == CHMOD_PATH[at]
            );
        }
        calls::kernel(n, a, b, c, d, e, f)
    }
}

#[cfg(target_arch = "x86_64")]
fn chmod_x86(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { chmod_kernel(n, a, b, c, d, 0, 0) }
}

// musl src/stat/fchmod.c, including the O_PATH fallback.
#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, chmod_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, chmod_x86))]
#[kani::stub(crate::io::__procfdname, chmod_name)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn descriptor_mode() {
    use calls::Argument;
    let (fd, mode, before): (i32, u32, i32) = kani::any();
    unsafe {
        calls::BEFORE = before;
        calls::ERRNO = before;
        CHMOD_PATH = kani::any();
    }
    let result = fchmod(fd, mode);
    let [n, d, m, ..] = unsafe { calls::CALLS[0] };
    kani::assert(
        (n, d, m) == (numbers::fchmod, fd.register(), mode.register()),
        "fchmod sends the original descriptor and mode",
    );
    let built_for = unsafe { CHMOD_FD };
    calls::same(result as isize, |m| {
        let initial = m.call(numbers::fchmod, &[fd.register(), mode.register()]);
        kani::assume(initial == 0 || (-4095..0).contains(&initial));
        if initial != -9 {
            assert!(built_for.is_none());
            return m.ret(initial);
        }
        let probe = m.call(numbers::fcntl, &[fd.register(), 1]);
        kani::assume(probe >= 0 || (-4095..0).contains(&probe));
        if probe < 0 {
            assert!(built_for.is_none());
            return m.ret(initial);
        }
        assert!(built_for == Some(fd as u32));
        #[cfg(target_arch = "aarch64")]
        let status = m.call(
            numbers::fchmodat,
            &[
                (-100i32).register(),
                unsafe { calls::CALLS[2][2] },
                mode.register(),
            ],
        );
        #[cfg(target_arch = "x86_64")]
        let status = m.call(
            numbers::chmod,
            &[unsafe { calls::CALLS[2][1] }, mode.register()],
        );
        kani::assume(status == 0 || (-4095..0).contains(&status));
        m.ret(status)
    });
}

unsafe fn terminal_window(
    n: usize,
    fd: usize,
    request: usize,
    out: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        let raw = calls::kernel(n, fd, request, out, d, e, f);
        if raw == 0 {
            core::ptr::with_exposed_provenance_mut::<[u16; 4]>(out).write(kani::any());
        }
        raw
    }
}

#[cfg(target_arch = "x86_64")]
fn terminal_window_native(n: usize, fd: usize, request: usize, out: usize, d: usize) -> usize {
    unsafe { terminal_window(n, fd, request, out, d, 0, 0) }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, terminal_window)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, terminal_window_native))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn is_terminal() {
    use calls::Argument;
    let (fd, before): (i32, i32) = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    let result = isatty(fd);
    let expect = calls::one_call("call", numbers::ioctl, &[fd.register(), 0x5413], before) as i32;
    kani::assert(result == expect.wrapping_add(1), "isatty maps ioctl result");
}

flows! { [native = model, velc_base::errno::__errno_location = calls::errno]
    third_descriptor {
        let (old, new, flags): (i32, i32, i32) = (kani::any(), kani::any(), kani::any());
        // On Arm the kernel refuses equal descriptors itself, with the same error.
        #[cfg(target_arch = "aarch64")]
        kani::assume(old != new);
        calls::same(__dup3(old, new, flags) as isize, |m| {
            let words = [old.register(), new.register(), flags.register()];
            let repeat = |m: &mut calls::Musl, nr, words: &[usize]| loop {
                let r = m.call(nr, words);
                if r != -16 { break r; }
            };
            #[cfg(target_arch = "aarch64")]
            {
                let r = repeat(m, numbers::dup3, &words);
                return m.ret(r);
            }
            // musl src/unistd/dup3.c takes the SYS_dup2 path on x86-64.
            #[cfg(target_arch = "x86_64")]
            {
                const CLOEXEC: i32 = 0o2000000;
                if old == new { return m.ret(-22); }
                if flags != 0 {
                    let r = repeat(m, numbers::dup3, &words);
                    if r != -38 { return m.ret(r); }
                    if flags & !CLOEXEC != 0 { return m.ret(-22); }
                }
                let r = repeat(m, numbers::dup2, &words[..2]);
                if r >= 0 && flags & CLOEXEC != 0 {
                    m.call(numbers::fcntl, &[new.register(), 2, 1]);
                }
                m.ret(r)
            }
        });
    }
}
