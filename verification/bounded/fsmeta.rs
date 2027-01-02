//! See `calls.rs`.
use crate::fsmeta::*;
#[macro_use]
#[path = "calls.rs"]
mod calls;
#[cfg_attr(target_arch = "aarch64", path = "numbers.rs")]
#[cfg_attr(target_arch = "x86_64", path = "numbers_x86_64.rs")]
mod numbers;

#[cfg(target_arch = "aarch64")]
use {crate::arch::native_syscall as native, calls::kernel as model};
#[cfg(target_arch = "x86_64")]
use {crate::fsmeta::raw as native, calls::words5 as model};

#[cfg(target_arch = "aarch64")]
point!(crate::arch::syscall);
#[cfg(target_arch = "x86_64")]
point!(calls::kernel);

calls! { all, native => model, velc_base::errno::__errno_location, velc_thread::cancel::syscall_cp:
    #[cfg(target_arch = "aarch64")]
    call chown(p,u,g) => fchownat [(-100i32),p,u,g,0i32];
    #[cfg(target_arch = "aarch64")]
    call lchown(p,u,g) => fchownat [(-100i32),p,u,g,0x100i32];
    #[cfg(target_arch = "x86_64")]
    call chown(p,u,g) => chown [p,u,g];
    #[cfg(target_arch = "x86_64")]
    call lchown(p,u,g) => lchown [p,u,g];
    call fchownat(d,p,u,g,f) => fchownat [d,p,u,g,f];
    point fdatasync(d) => fdatasync [d];
    call syncfs(d) => syncfs [d];
}

#[kani::proof]
#[kani::unwind(8)]
#[kani::stub(native, model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn sync_all() {
    let before = kani::any();
    unsafe {
        calls::ERRNO = before;
    }
    sync();
    calls::one_request("plain", numbers::sync, &[]);
    assert!(unsafe { calls::ERRNO } == before);
}

// musl src/unistd/fchown.c and src/internal/procfdname.c.
unsafe fn owner_kernel(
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
        let path = (n == numbers::fchownat).then_some(b);
        #[cfg(target_arch = "x86_64")]
        let path = (n == numbers::chown).then_some(a);
        if let Some(path) = path {
            let fd = calls::CALLS[0][1] as u32;
            let at = usize::from(kani::any::<u8>());
            kani::assume(at < 25);
            let mut end = 15;
            for cutoff in [
                10,
                100,
                1_000,
                10_000,
                100_000,
                1_000_000,
                10_000_000,
                100_000_000,
                1_000_000_000,
            ] {
                end += usize::from(fd >= cutoff);
            }
            let want = if at < 14 {
                b"/proc/self/fd/"[at]
            } else if at >= end {
                0
            } else {
                let mut value = fd;
                for _ in 0..end - at - 1 {
                    value /= 10;
                }
                b'0' + (value % 10) as u8
            };
            assert!(
                core::ptr::with_exposed_provenance::<u8>(path)
                    .add(at)
                    .read()
                    == want
            );
        }
        calls::kernel(n, a, b, c, d, e, f)
    }
}

#[cfg(target_arch = "x86_64")]
fn owner_x86(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    unsafe { owner_kernel(n, a, b, c, d, e, 0) }
}

#[kani::proof]
#[kani::unwind(12)]
#[cfg_attr(
    target_arch = "aarch64",
    kani::stub(crate::arch::native_syscall, owner_kernel)
)]
#[cfg_attr(target_arch = "x86_64", kani::stub(crate::fsmeta::raw, owner_x86))]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn descriptor_owner() {
    use calls::Argument;
    let (fd, uid, gid, before): (i32, u32, u32, i32) = kani::any();
    calls::frame_raw_errno(before);
    unsafe { calls::BEFORE = before };
    let result = fchown(fd, uid, gid);
    let [n, d, u, g, ..] = unsafe { calls::CALLS[0] };
    kani::assert(
        (n, d, u, g)
            == (
                numbers::fchown,
                fd.register(),
                uid.register(),
                gid.register(),
            ),
        "fchown sends the descriptor and both ownership words",
    );
    calls::same(result as isize, |m| {
        let initial = m.call(
            numbers::fchown,
            &[fd.register(), uid.register(), gid.register()],
        );
        kani::assume(initial == 0 || (-4095..0).contains(&initial));
        if initial != -9 {
            return m.ret(initial);
        }
        let probe = m.call(numbers::fcntl, &[fd.register(), 1]);
        kani::assume((-4095..0).contains(&probe) || probe >= 0 && fd >= 0);
        if probe < 0 {
            return m.ret(initial);
        }
        #[cfg(target_arch = "aarch64")]
        let status = m.call(
            numbers::fchownat,
            &[
                (-100i32).register(),
                unsafe { calls::CALLS[2][2] },
                uid.register(),
                gid.register(),
                0,
            ],
        );
        #[cfg(target_arch = "x86_64")]
        let status = m.call(
            numbers::chown,
            &[
                unsafe { calls::CALLS[2][1] },
                uid.register(),
                gid.register(),
            ],
        );
        kani::assume(status == 0 || (-4095..0).contains(&status));
        m.ret(status)
    });
}

use crate::checks::{Timespec, Timeval, Utimbuf};
use core::ffi::c_char;

static mut STAMP_CALL: Option<(i32, usize, usize, i32, Option<[i64; 4]>)> = None;
static mut STAMP_REPLY: Option<i32> = None;
static mut STAMP_BEFORE: i32 = 0;

unsafe extern "C" fn stamp_reply(
    fd: i32,
    path: *const c_char,
    times: *const Timespec,
    flags: i32,
) -> i32 {
    unsafe {
        let previous = STAMP_CALL;
        kani::assert(previous.is_none(), "timestamp wrapper calls utimensat once");
        let words = if times.is_null() {
            None
        } else {
            Some(times.cast::<[i64; 4]>().read())
        };
        STAMP_CALL = Some((fd, path.addr(), times.addr(), flags, words));
        assert!(calls::ERRNO == STAMP_BEFORE);
        if let Some(errno) = STAMP_REPLY {
            calls::ERRNO = errno;
            -1
        } else {
            0
        }
    }
}

#[kani::proof]
#[kani::stub(crate::fsmeta::utimensat, stamp_reply)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn date_wrappers() {
    use calls::Argument;
    let path: *const c_char = Argument::free();
    let (fd, before): (i32, i32) = kani::any();
    let reply = calls::possible_errno();
    let (a, b, c, d): (i64, i64, i64, i64) = kani::any();
    let op = kani::any::<u8>() % 6;
    let have_time: bool = kani::any();
    let timeval = [Timeval { sec: a, usec: b }, Timeval { sec: c, usec: d }];
    let timespec = [Timespec { sec: a, nsec: b }, Timespec { sec: c, nsec: d }];
    let utimbuf = Utimbuf { atime: a, mtime: c };
    let tv = if have_time {
        &raw const timeval
    } else {
        core::ptr::null()
    };
    let ts = if have_time {
        &raw const timespec
    } else {
        core::ptr::null()
    };
    let ut = if have_time {
        &raw const utimbuf
    } else {
        core::ptr::null()
    };
    let actual = unsafe {
        calls::ERRNO = before;
        STAMP_REPLY = reply;
        STAMP_BEFORE = before;
        match op {
            0 => futimens(fd, ts),
            1 => futimes(fd, tv),
            2 => lutimes(path, tv),
            3 => utime(path, ut),
            4 => utimes(path, tv),
            _ => __futimesat(fd, path, tv),
        }
    };
    let call = unsafe { STAMP_CALL };
    if have_time && matches!(op, 4 | 5) && (b as u64 >= 1_000_000 || d as u64 >= 1_000_000) {
        assert!(call.is_none() && actual == -1 && unsafe { calls::ERRNO } == 22);
        return;
    }
    let Some((to, file, address, flags, observed)) = call else {
        panic!()
    };
    let want_fd = if matches!(op, 0 | 1 | 5) { fd } else { -100 };
    let want_file = if matches!(op, 0 | 1) { 0 } else { path.addr() };
    let want_flags = if op == 2 { 0x100 } else { 0 };
    kani::assert(
        (to, file, flags) == (want_fd, want_file, want_flags),
        "timestamp wrapper routing operands",
    );
    if op == 0 {
        assert!(address == ts.addr());
    }
    let words = match op {
        0 => [a, b, c, d],
        3 => [a, 0, c, 0],
        _ => [a, b.wrapping_mul(1000), c, d.wrapping_mul(1000)],
    };
    let exact = match observed {
        Some([s1, ns1, s2, ns2]) => {
            have_time && s1 == words[0] && ns1 == words[1] && s2 == words[2] && ns2 == words[3]
        }
        None => !have_time,
    };
    kani::assert(exact, "timestamp wrapper forwards both timespecs");
    assert!(actual == if reply.is_some() { -1 } else { 0 });
    assert!(unsafe { calls::ERRNO } == reply.unwrap_or(before));
}
