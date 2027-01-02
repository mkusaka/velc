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
