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

static mut CHMOD_NAME: Option<(usize, u32)> = None;
static mut CHMOD_PATH: [u8; 25] = [0; 25];

unsafe extern "C" fn chmod_name(out: *mut c_char, fd: u32) {
    unsafe {
        let before = CHMOD_NAME;
        assert!(before.is_none());
        CHMOD_NAME = Some((out.addr(), fd));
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
            let (generated, _) = CHMOD_NAME.unwrap();
            assert!(path == generated);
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
    let name = unsafe { CHMOD_NAME };
    calls::same(result as isize, |m| {
        let initial = m.call(numbers::fchmod, &[fd.register(), mode.register()]);
        kani::assume(initial == 0 || (-4095..0).contains(&initial));
        if initial != -9 {
            assert!(name.is_none());
            return m.ret(initial);
        }
        let probe = m.call(numbers::fcntl, &[fd.register(), 1]);
        kani::assume(probe >= 0 || (-4095..0).contains(&probe));
        if probe < 0 {
            assert!(name.is_none());
            return m.ret(initial);
        }
        let (path, slot) = name.unwrap();
        assert!(slot == fd as u32);
        #[cfg(target_arch = "aarch64")]
        let status = m.call(
            numbers::fchmodat,
            &[(-100i32).register(), path, mode.register()],
        );
        #[cfg(target_arch = "x86_64")]
        let status = m.call(numbers::chmod, &[path, mode.register()]);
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
        core::ptr::with_exposed_provenance_mut::<[u16; 4]>(out).write(kani::any());
        calls::kernel(n, fd, request, out, d, e, f)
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
