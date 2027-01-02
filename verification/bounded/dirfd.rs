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
    calls::frame_raw_errno(before);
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
    let (at, overlap, version, fd, mode, dev, before): (bool, bool, i32, i32, u32, u64, i32) =
        kani::any();
    let image = [dev, 0];
    let device = &raw const image[0];
    let path: *const c_char = if overlap {
        device.cast()
    } else {
        Argument::free()
    };
    calls::frame_raw_errno(before);
    let result = unsafe {
        if at {
            __xmknodat(version, fd, path, mode, device)
        } else {
            __xmknod(version, path, mode, device)
        }
    };
    assert!(image[0] == dev && image[1] == 0);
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

// Follow one arbitrary logical byte through the kernel boundary; the other
// two bytes are canaries, not a bound on the caller's directory buffer.
static mut RECORD_BYTE: Option<usize> = None;
static mut RECORD_PREFIX: usize = 0;
static mut RECORD_WRITE: Option<u8> = None;

unsafe fn records_kernel(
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
        let count = if calls::failed(raw) {
            RECORD_PREFIX
        } else {
            raw
        }
        .min(c);
        if let Some(at) = RECORD_BYTE
            && at < count
        {
            let byte = kani::any();
            core::ptr::with_exposed_provenance_mut::<u8>(b).write(byte);
            RECORD_WRITE = Some(byte);
        }
        raw
    }
}

#[cfg(target_arch = "x86_64")]
fn records_x86(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { records_kernel(n, a, b, c, d, 0, 0) }
}

// musl src/stat/lchmod.c delegates to fchmodat with AT_SYMLINK_NOFOLLOW.
static mut CHMOD_AT: Option<(i32, usize, u32, i32)> = None;
static mut CHMOD_RESULT: i32 = 0;
static mut CHMOD_ERRNO: i32 = 0;
static mut CHMOD_BEFORE: i32 = 0;

unsafe extern "C" fn chmod_at(fd: i32, path: *const c_char, mode: u32, flags: i32) -> i32 {
    unsafe {
        let previous = CHMOD_AT;
        kani::assert(
            previous.is_none() && calls::ERRNO == CHMOD_BEFORE,
            "lchmod delegate sees the caller errno",
        );
        CHMOD_AT = Some((fd, path.addr(), mode, flags));
        calls::ERRNO = CHMOD_ERRNO;
        CHMOD_RESULT
    }
}

#[kani::proof]
#[kani::stub(super::fchmodat, chmod_at)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn symbolic_link_mode() {
    let (mode, before, first, second, failure, changes_errno): (u32, i32, u8, u8, bool, bool) =
        kani::any();
    let after = if changes_errno { kani::any() } else { before };
    let expected = if failure { -1 } else { 0 };
    let mut name = [first, second, 0];
    let path: *const c_char = name.as_mut_ptr().cast();
    unsafe {
        calls::ERRNO = before;
        CHMOD_BEFORE = before;
        CHMOD_ERRNO = after;
        CHMOD_RESULT = expected;
        let result = lchmod(path, mode);
        let request = CHMOD_AT;
        kani::assert(
            request == Some((-100, path.addr(), mode, 0x100)),
            "lchmod preserves the symbolic link",
        );
        assert!(result == expected);
        kani::assert(calls::ERRNO == after, "lchmod retains the delegate errno");
        assert!(name[0] == first && name[1] == second && name[2] == 0);
    }
}

// musl src/dirent/posix_getdents.c rejects flags before the kernel request.
#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(target_arch = "aarch64", kani::stub(native, records_kernel))]
#[cfg_attr(target_arch = "x86_64", kani::stub(native, records_x86))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn directory_records() {
    use crate::scan::posix_getdents;
    use calls::Argument;
    use core::mem::MaybeUninit;
    let (fd, flags, n, before): (i32, i32, usize, i32) = kani::any();
    let (probe, initialized, at, left, old, right): (bool, bool, usize, u8, u8, u8) = kani::any();
    let mut room = [
        MaybeUninit::new(left),
        MaybeUninit::uninit(),
        MaybeUninit::new(right),
    ];
    if initialized {
        room[1].write(old);
    }
    let out: *mut c_void = if probe {
        room[1].as_mut_ptr().cast()
    } else {
        Argument::free()
    };
    calls::frame_raw_errno(before);
    unsafe {
        RECORD_BYTE = probe.then_some(at);
        RECORD_PREFIX = kani::any();
    }
    let result = unsafe { posix_getdents(fd, out, n, flags) };
    unsafe {
        if let Some(byte) = RECORD_WRITE {
            kani::assert(
                room[1].assume_init() == byte,
                "posix_getdents preserves a kernel-written byte",
            );
        } else if initialized {
            assert!(room[1].assume_init() == old);
        }
        assert!(room[0].assume_init() == left && room[2].assume_init() == right);
    }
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
static mut CHMOD_BYTES: usize = 0;

unsafe extern "C" fn chmod_name(out: *mut c_char, fd: u32) {
    unsafe {
        let before = CHMOD_FD;
        assert!(before.is_none());
        assert!(calls::ERRNO == calls::BEFORE);
        CHMOD_FD = Some(fd);
        let len = CHMOD_BYTES;
        let mut path = CHMOD_PATH;
        path[len - 1] = 0;
        core::ptr::copy_nonoverlapping(path.as_ptr(), out.cast(), len);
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
                    == if at + 1 < CHMOD_BYTES {
                        CHMOD_PATH[at]
                    } else {
                        0
                    }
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
    calls::frame_raw_errno(before);
    unsafe {
        calls::BEFORE = before;
        CHMOD_PATH = kani::any();
        CHMOD_BYTES = 16 + usize::from(kani::any::<u8>() % 10);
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
