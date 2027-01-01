use crate::checks::{self, DupRoute};
use crate::errno::set_errno;
use crate::lifecycle::{self as state, Identity};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_char, c_int, c_void};
use vstd::prelude::*;

unsafe extern "C" {
    fn stat(path: *const c_char, output: *mut c_void) -> c_int;
    fn fstatat(fd: c_int, path: *const c_char, output: *mut c_void, flags: c_int) -> c_int;
}

#[cfg(target_arch = "x86_64")]
verus! {
/// Associates this kernel reply with its identity operation, without specifying its value.
pub(crate) uninterp spec fn identity_reply(n: usize, r: usize) -> bool;

/// Only zero-argument identity queries have a verified-call contract.
#[verifier::external_body]
#[inline(always)]
pub(crate) fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> (r: usize)
    requires (n == 102 || n == 104 || n == 107 || n == 108 || n == 121),
        a == 0, b == 0, c == 0, d == 0,
    ensures identity_reply(n, r),
    opens_invariants none
    no_unwind
{
    let r;
    unsafe {
        asm!("syscall",inlateout("rax") n=>r,in("rdi") a,in("rsi") b,in("rdx") c,
             in("r10") d,lateout("rcx") _,lateout("r11") _,options(nostack));
    }
    r
}
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(crate) fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe { crate::arch::syscall(n, a, b, c, d, 0, 0) }
}

verus! {
/// Store errno. The result is -1.
#[inline(always)]
pub(crate) fn errno(e: i32) -> (r: isize)
    ensures r == -1,
{
    set_errno(e);
    -1
}
/// getdents64. The kernel writes only in the array. The result is a length or an error.
#[verifier::external_body]
#[inline(always)]
pub(crate) fn entries(fd: i32, bytes: &mut [u8; checks::DIR_CAP]) -> usize {
    raw(217, fd as usize, bytes.as_mut_ptr() as usize, checks::DIR_CAP, 0)
}
}
#[inline(always)]
pub(crate) fn ret(r: usize) -> isize {
    let e = checks::raw_errno(r);
    if e != 0 { errno(e) } else { r as isize }
}

verus! {
#[cfg(target_arch = "aarch64")]
spec fn identity_reply(op: usize, out: usize) -> bool {
    crate::arch::native_identity_reply(crate::arch::identity_number(op), out)
}

#[inline(always)]
fn native_id(id: Identity) -> (r: u64)
    ensures identity_reply(state::identity_number(id), r as usize),
{
    let call = state::identity_call(id);
    let op = call.nr;
    #[cfg(target_arch = "x86_64")]
    { raw(op, call.a0, 0, 0, 0) as u64 }
    #[cfg(target_arch = "aarch64")]
    {
        let n = crate::arch::native_identity_number(op);
        // SAFETY: the checked selector names a scalar identity query and all arguments are zero.
        unsafe { crate::arch::native_syscall(n, call.a0, 0, 0, 0, 0, 0) as u64 }
    }
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getuid() -> u32 {
    state::unsigned_id(native_id(Identity::User))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getgid() -> u32 {
    state::unsigned_id(native_id(Identity::Group))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn geteuid() -> u32 {
    state::unsigned_id(native_id(Identity::EffectiveUser))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getegid() -> u32 {
    state::unsigned_id(native_id(Identity::EffectiveGroup))
}
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getpgrp() -> c_int {
    state::signed_id(native_id(Identity::ProcessGroup))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getpgid(pid: c_int) -> c_int {
    ret(raw(121, pid as usize, 0, 0, 0)) as c_int
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn setpgid(pid: c_int, pgid: c_int) -> c_int {
    ret(raw(109, pid as usize, pgid as usize, 0, 0)) as c_int
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getsid(pid: c_int) -> c_int {
    ret(raw(124, pid as usize, 0, 0, 0)) as c_int
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn setsid() -> c_int {
    ret(raw(112, 0, 0, 0, 0)) as c_int
}

#[inline(always)]
fn duplicate(n: usize, old: c_int, new: c_int, flags: c_int) -> usize {
    loop {
        let r = raw(n, old as usize, new as usize, flags as usize, 0);
        if checks::raw_errno(r) != checks::EBUSY {
            return r;
        }
    }
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __dup3(old: c_int, new: c_int, flags: c_int) -> c_int {
    match checks::dup_route(old, new, flags) {
        DupRoute::Reject => return errno(checks::EINVAL) as c_int,
        DupRoute::New => {
            let r = duplicate(292, old, new, flags);
            // AArch64 has no older call.
            if !cfg!(target_arch = "x86_64") || checks::raw_errno(r) != checks::ENOSYS {
                return ret(r) as c_int;
            }
            if !checks::dup_legacy_flags(flags) {
                return errno(checks::EINVAL) as c_int;
            }
        }
        DupRoute::Old => {}
    }
    let r = duplicate(33, old, new, 0);
    if checks::raw_errno(r) == 0 && flags & checks::O_CLOEXEC != 0 {
        let _ = raw(72, new as usize, 2, 1, 0);
    }
    ret(r) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_ioctl(fd: c_int, req: c_int, arg: usize) -> c_int {
    ret(raw(16, fd as usize, req as usize, arg, 0)) as c_int
}

#[repr(C)]
struct WinSize {
    row: u16,
    col: u16,
    xpixel: u16,
    ypixel: u16,
}
const _: () = assert!(size_of::<WinSize>() == 8);
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isatty(fd: c_int) -> c_int {
    let mut ws = WinSize {
        row: 0,
        col: 0,
        xpixel: 0,
        ypixel: 0,
    };
    let r = __velc_ioctl(fd, 0x5413, &raw mut ws as usize);
    r.wrapping_add(1)
}

unsafe extern "C" {
    fn __procfdname(buf: *mut c_char, fd: u32);
}
#[inline]
fn procfd(v: u32) -> [u8; 25] {
    let mut out = [0u8; 25];
    unsafe {
        __procfdname(out.as_mut_ptr().cast(), v);
    }
    out
}
pub(crate) const AT_FDCWD: usize = (-100isize) as usize;
pub(crate) const AT_SYMLINK_NOFOLLOW: c_int = 0x100;

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fchmod(fd: c_int, mode: u32) -> c_int {
    let d = fd as usize;
    let r = raw(91, d, mode as usize, 0, 0);
    if checks::raw_errno(r) != checks::EBADF || checks::raw_errno(raw(72, d, 1, 0, 0)) != 0 {
        return ret(r) as c_int;
    }
    let name = procfd(fd as u32);
    ret(raw(90, name.as_ptr() as usize, mode as usize, 0, 0)) as c_int
}

// O_PATH | O_CLOEXEC | O_NOFOLLOW | O_NOCTTY
#[cfg(target_arch = "x86_64")]
const LINK_FLAGS: usize = 0x2a0100;
#[cfg(target_arch = "aarch64")]
const LINK_FLAGS: usize = 0x288100;

#[inline(always)]
pub(crate) fn stat_mode(storage: &[u64; 18]) -> u32 {
    // musl struct stat mode: offset 24 on x86_64 and 16 on AArch64.
    #[cfg(target_arch = "x86_64")]
    let word = storage[3];
    #[cfg(target_arch = "aarch64")]
    let word = storage[2];
    word as u32
}

/// # Safety
/// path is a valid readable C string; arguments obey native fchmodat semantics.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn fchmodat(
    fd: c_int,
    path: *const c_char,
    mode: u32,
    flags: c_int,
) -> c_int {
    let d = fd as usize;
    if flags == 0 {
        return ret(raw(268, d, path as usize, mode as usize, 0)) as c_int;
    }
    let mut r = raw(452, d, path as usize, mode as usize, flags as usize);
    if checks::raw_errno(r) != checks::ENOSYS {
        return ret(r) as c_int;
    }
    if flags != AT_SYMLINK_NOFOLLOW {
        return errno(checks::EINVAL) as c_int;
    }
    let mut st = [0u64; 18];
    if unsafe { fstatat(fd, path, st.as_mut_ptr().cast(), flags) } != 0 {
        return -1;
    }
    if checks::mode_is_link(stat_mode(&st)) {
        return errno(checks::EOPNOTSUPP) as c_int;
    }
    let opened = raw(257, d, path as usize, LINK_FLAGS, 0);
    let error = checks::raw_errno(opened);
    if error == 40 {
        return errno(checks::EOPNOTSUPP) as c_int;
    }
    if error != 0 {
        return errno(error) as c_int;
    }
    let name = procfd(opened as u32);
    if unsafe { stat(name.as_ptr().cast(), st.as_mut_ptr().cast()) } != 0 {
        let _ = raw(3, opened, 0, 0, 0);
        return -1;
    }
    r = if checks::mode_is_link(stat_mode(&st)) {
        let _ = raw(3, opened, 0, 0, 0);
        return errno(checks::EOPNOTSUPP) as c_int;
    } else {
        raw(268, AT_FDCWD, name.as_ptr() as usize, mode as usize, 0)
    };
    let _ = raw(3, opened, 0, 0, 0);
    ret(r) as c_int
}

/// # Safety
/// path is a readable C string and flags/dev obey the Linux mknod contract.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mknod(path: *const c_char, mode: u32, dev: u64) -> c_int {
    ret(raw(133, path as usize, mode as usize, dev as usize, 0)) as c_int
}
/// # Safety
/// path is a readable C string and flags/dev obey the Linux mknodat contract.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mknodat(fd: c_int, path: *const c_char, mode: u32, dev: u64) -> c_int {
    ret(raw(
        259,
        fd as usize,
        path as usize,
        mode as usize,
        dev as usize,
    )) as c_int
}
/// # Safety
/// path is a valid C string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mkfifo(path: *const c_char, mode: u32) -> c_int {
    unsafe { mknod(path, checks::fifo_mode(mode), 0) }
}
/// # Safety
/// path is a valid C string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn mkfifoat(fd: c_int, path: *const c_char, mode: u32) -> c_int {
    unsafe { mknodat(fd, path, checks::fifo_mode(mode), 0) }
}

#[cfg(not(test))]
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".text",
    ".hidden __dup3",
    ".weak dup3",
    ".set dup3,__dup3",
    ".hidden __velc_ioctl",
    ".globl ioctl",
    ".type ioctl,@function",
    "ioctl:",
    "jmp __velc_ioctl",
    ".size ioctl,.-ioctl",
);
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    ".text",
    ".hidden __dup3",
    ".weak dup3",
    ".set dup3,__dup3",
    ".hidden __velc_ioctl",
    ".globl ioctl",
    ".type ioctl,%function",
    "ioctl:",
    "b __velc_ioctl",
    ".size ioctl,.-ioctl",
);

/// # Safety
/// The path is a valid C string and any device argument is readable.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __xmknod(
    _version: c_int,
    path: *const c_char,
    mode: u32,
    dev: *const u64,
) -> c_int {
    unsafe { mknod(path, mode, dev.read()) }
}

/// # Safety
/// The path is a valid C string and any device argument is readable.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __xmknodat(
    _version: c_int,
    fd: c_int,
    path: *const c_char,
    mode: u32,
    dev: *const u64,
) -> c_int {
    unsafe { mknodat(fd, path, mode, dev.read()) }
}

/// # Safety
/// The path is a valid C string and any device argument is readable.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn lchmod(path: *const c_char, mode: u32) -> c_int {
    unsafe { fchmodat(-100, path, mode, 0x100) }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn setpgrp() -> c_int {
    setpgid(0, 0)
}

/// The reference does not allow callers to change the program break.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn brk(_end: *mut c_void) -> c_int {
    errno(12) as c_int
}

verus! {
#[inline(always)]
fn break_query(increment: isize) -> (r: Option<usize>)
    ensures r == if increment == 0 { Some(0usize) } else { None },
{
    if increment == 0 { Some(0) } else { None }
}
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sbrk(increment: isize) -> *mut c_void {
    match break_query(increment) {
        Some(arg) => raw(12, arg, 0, 0, 0) as *mut c_void,
        None => errno(12) as *mut c_void,
    }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/dirfd.rs"]
mod bounded;
