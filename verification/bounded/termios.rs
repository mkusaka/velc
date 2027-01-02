//! See `calls.rs`; then the speeds and raw mode, for all contents of a
//! `struct termios` and all speeds.
use super::*;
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

#[cfg(target_arch = "x86_64")]
fn attributes_kernel(n: usize, fd: usize, request: usize, arg: usize, d: usize) -> usize {
    let r = calls::words4(n, fd, request, arg, d);
    // Linux TCGETS returns zero or an error. Musl maps any nonzero C result to -1.
    if request == 0x5401 {
        kani::assume(r == 0 || calls::failed(r));
    }
    r
}

calls! { all, native => model, velc_base::errno::__errno_location:
    call tcgetwinsize(d, p) => ioctl [d, 0x5413, p];
    call tcsetwinsize(d, p) => ioctl [d, 0x5414, p];
    call tcflow(d, a) => ioctl [d, 0x540a, a];
    call tcflush(d, a) => ioctl [d, 0x540b, a];
    call tcsendbreak(d, _t) => ioctl [d, 0x5409, 0];
}

static mut PTY_VALUE: i32 = 0;
static mut PTY_INPUT: Option<i32> = None;

unsafe fn terminal_kernel(
    n: usize,
    fd: usize,
    request: usize,
    arg: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    unsafe {
        let result = calls::kernel(n, fd, request, arg, d, e, f);
        if matches!(request, 0x540f | 0x5429 | 0x8004_5430) && result == 0 {
            core::ptr::with_exposed_provenance_mut::<i32>(arg).write(PTY_VALUE);
        } else if request == 0x5410 || request == 0x4004_5431 {
            PTY_INPUT = Some(core::ptr::with_exposed_provenance::<i32>(arg).read());
        }
        result
    }
}
#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(terminal_kernel);

#[cfg(target_arch = "x86_64")]
fn terminal_native(n: usize, fd: usize, request: usize, arg: usize, d: usize) -> usize {
    unsafe { terminal_kernel(n, fd, request, arg, d, 0, 0) }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, terminal_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, terminal_native))]
#[kani::stub(velc_thread::cancel::syscall_cp, point)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn terminal_io() {
    use calls::Argument;
    let (fd, group, written, before): (i32, i32, i32, i32) = kani::any();
    unsafe {
        calls::ERRNO = before;
        PTY_VALUE = written;
    }
    let fd_word = fd.register();
    let (result, request, input) = match kani::any::<u8>() {
        0 => {
            let result = tcdrain(fd);
            let expect = calls::one_call("point", numbers::ioctl, &[fd_word, 0x5409, 1], before);
            kani::assert(result == expect as i32, "tcdrain result");
            return;
        }
        1 => (tcsetpgrp(fd, group), 0x5410, Some(group)),
        2 => (unlockpt(fd), 0x4004_5431, Some(0)),
        3 => (tcgetsid(fd), 0x5429, None),
        _ => (tcgetpgrp(fd), 0x540f, None),
    };
    let expect = calls::one_call("call", numbers::ioctl, &[fd_word, request], before);
    if input.is_some() {
        kani::assert(unsafe { PTY_INPUT } == input, "terminal ioctl input word");
        assert!(result == expect as i32);
    } else {
        kani::assume(expect == 0 || expect == usize::MAX);
        kani::assert(
            result == if expect == 0 { written } else { -1 },
            "terminal ioctl output or error",
        );
    }
}

#[kani::proof]
#[kani::unwind(8)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, calls::kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, attributes_kernel))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn attributes() {
    use calls::Argument;
    let (d, action, p, before): (i32, i32, *mut Termios, i32) =
        (kani::any(), kani::any(), Argument::free(), kani::any());
    unsafe { calls::ERRNO = before };
    if kani::any() {
        let r = unsafe { tcgetattr(d, p) };
        let want = calls::one_call(
            "call",
            numbers::ioctl,
            &[d.register(), 0x5401, p.register()],
            before,
        );
        // The kernel answers zero or an error; musl makes -1 of anything else.
        assert!(r == want as i32);
    } else {
        let r = unsafe { tcsetattr(d, action, p) };
        if !(0..=2).contains(&action) {
            assert!(r == -1 && unsafe { calls::ERRNO == 22 && calls::COUNT == 0 });
            return;
        }
        let request = 0x5402 + action as usize;
        let want = calls::one_call(
            "call",
            numbers::ioctl,
            &[d.register(), request, p.register()],
            before,
        );
        assert!(r == want as i32);
    }
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn speeds() {
    const CBAUD: u32 = 0o10017;
    const CIBAUD: u32 = 0o2003600000;
    let make = |w: [u32; 4], line, chars, s: [u32; 2]| Termios {
        input: w[0],
        output: w[1],
        control: w[2],
        local: w[3],
        line,
        chars,
        ispeed: s[0],
        ospeed: s[1],
    };
    let (w, line, chars, s): ([u32; 4], u8, [u8; 32], [u32; 2]) =
        (kani::any(), kani::any(), kani::any(), kani::any());
    let (mut t, mut want) = (make(w, line, chars, s), make(w, line, chars, s));
    let (speed, before): (u32, i32) = (kani::any(), kani::any());
    unsafe { calls::ERRNO = before };
    let bad = speed & !CBAUD != 0;
    let r = unsafe {
        match kani::any::<u8>() {
            0 => {
                want.control = w[2] & !CBAUD | speed;
                cfsetospeed(&mut t, speed)
            }
            1 => {
                want.control = w[2] & !CIBAUD | speed.wrapping_mul(CIBAUD / CBAUD);
                cfsetispeed(&mut t, speed)
            }
            2 => {
                want.control = w[2] & !CBAUD & !CIBAUD | speed;
                cfsetspeed(&mut t, speed)
            }
            3 => {
                assert!(cfgetospeed(&t, Tracked::assume_new()) == w[2] & CBAUD);
                assert!(
                    cfgetispeed(&t, Tracked::assume_new()) == (w[2] & CIBAUD) / (CIBAUD / CBAUD)
                );
                assert!(calls::ERRNO == before);
                same(&t, &want);
                return;
            }
            _ => {
                want = make(
                    [
                        w[0] & !0o2753,
                        w[1] & !1,
                        w[2] & !0o460 | 0o60,
                        w[3] & !0o100113,
                    ],
                    line,
                    chars,
                    s,
                );
                want.chars[6] = 1;
                want.chars[5] = 0;
                cfmakeraw(&mut t, Tracked::assume_new(), Tracked::assume_new());
                same(&t, &want);
                return;
            }
        }
    };
    let errno = unsafe { calls::ERRNO };
    if bad {
        assert!(r == -1 && errno == 22);
        want.control = w[2];
    } else {
        assert!(r == 0 && errno == before);
    }
    same(&t, &want);
}
fn same(a: &Termios, b: &Termios) {
    let at: usize = kani::any();
    kani::assume(at < 32);
    assert!(
        a.input == b.input && a.output == b.output && a.control == b.control && a.local == b.local
    );
    assert!(
        a.line == b.line
            && a.chars[at] == b.chars[at]
            && a.ispeed == b.ispeed
            && a.ospeed == b.ospeed
    );
}

// musl 1.2.6 src/misc/pty.c formats the nonnegative Linux PTY number.
#[kani::proof]
#[kani::unwind(12)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, terminal_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(super::raw, terminal_native))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
// The digit divisions take CaDiCaL about 29 minutes on Arm, Kissat about 21.
#[kani::solver(kissat)]
fn pty_name_r() {
    use calls::Argument;
    use core::mem::MaybeUninit;
    let (fd, before, number, cap, index, old, null, initialized): (
        i32,
        i32,
        u32,
        usize,
        u8,
        u8,
        bool,
        bool,
    ) = kani::any();
    let number = number & i32::MAX as u32;
    let at = usize::from(index % 22);
    let offset = at.wrapping_sub(1);
    let known = initialized || at == 0 || at == 21;
    let mut room = [MaybeUninit::<u8>::uninit(); 22];
    if known {
        room[at].write(old);
    }
    let out = if null {
        ptr::null_mut()
    } else {
        room.as_mut_ptr().wrapping_add(1).cast()
    };
    calls::frame_raw_errno(before);
    unsafe {
        PTY_VALUE = number as i32;
    }
    let actual = unsafe { __ptsname_r(fd, out, cap) };
    calls::one_request("call", numbers::ioctl, &[fd.register()]);
    kani::assert(
        unsafe { calls::CALLS[0][2] } == 0x8004_5430,
        "ptsname_r queries the PTY number",
    );
    let raw = unsafe { calls::ANSWERS[0] };
    kani::assume(raw == 0 || calls::failed(raw));
    assert!(unsafe { calls::ERRNO } == before);
    let digits = if number == 0 {
        1
    } else {
        (number.ilog10() + 1) as usize
    };
    let len = 9 + digits;
    let cap = if null { 0 } else { cap };
    let written = len.min(cap.saturating_sub(1));
    let success = raw == 0;
    let result = if !success {
        (raw as i32).wrapping_neg()
    } else if cap <= len {
        34
    } else {
        0
    };
    let touches = success && cap != 0 && offset <= written;
    let expect = if !touches {
        old
    } else if offset == written {
        0
    } else if offset < 9 {
        b"/dev/pts/"[offset]
    } else {
        const POWERS: [u32; 10] = [
            1,
            10,
            100,
            1_000,
            10_000,
            100_000,
            1_000_000,
            10_000_000,
            100_000_000,
            1_000_000_000,
        ];
        b'0' + (number / POWERS[len - 1 - offset] % 10) as u8
    };
    kani::assert(
        actual == result && (!(touches || known) || unsafe { room[at].assume_init() } == expect),
        "ptsname_r writes the bounded name prefix and leaves the caller frame intact",
    );
}

static mut PT_REQUEST: Option<(i32, usize, usize)> = None;
static mut PT_REPLY: (i32, i32, i32) = (0, 0, 0);
static mut PT_BYTE: (usize, usize, c_char, c_char) = (0, 0, 0, 0);

unsafe extern "C" fn pt_name(fd: i32, name: *mut c_char, len: usize) -> i32 {
    unsafe {
        let prior = PT_REQUEST;
        let (error, before, after) = PT_REPLY;
        kani::assert(
            prior.is_none() && calls::ERRNO == before,
            "ptsname delegate sees caller errno",
        );
        PT_REQUEST = Some((fd, name.addr(), len));
        let (at, prefix, original, byte) = PT_BYTE;
        if at < len {
            assert!(name.add(at).read() == original);
            if at < prefix {
                name.add(at).write(byte);
            }
        }
        calls::ERRNO = after;
        error
    }
}

// musl 1.2.6 src/misc/ptsname.c delegates with 9 + 3 * sizeof(int) + 1 bytes.
#[kani::proof]
#[kani::stub(super::__ptsname_r, pt_name)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn pty_static_name() {
    let (fd, error, before, after, index, count, byte, first): (
        i32,
        i32,
        i32,
        i32,
        u8,
        u8,
        c_char,
        bool,
    ) = kani::any();
    let at = usize::from(index % 22);
    let prefix = usize::from(count % 23);
    let old: [c_char; 22] = if first { [0; 22] } else { kani::any() };
    unsafe {
        let data = &raw mut PTY_NAME;
        if !first {
            data.write(old);
        }
        calls::ERRNO = before;
        PT_REPLY = (error, before, after);
        PT_BYTE = (at, prefix, old[at], byte);
        let result = ptsname(fd);
        let got = PT_REQUEST;
        kani::assert(
            got == Some((fd, data.addr(), 9 + 3 * size_of::<i32>() + 1)),
            "ptsname offers the full static name room",
        );
        assert!(
            result
                == if error == 0 {
                    data.cast()
                } else {
                    ptr::null_mut()
                }
        );
        assert!(data.cast::<c_char>().add(at).read() == if at < prefix { byte } else { old[at] });
        assert!(calls::ERRNO == if error == 0 { after } else { error });
    }
}
