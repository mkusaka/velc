//! Linux x86-64 static POSIX subset. Keep out of mixed-libc processes.
use crate::caller::{Room, head};
use crate::checks::{self, SleepRoute, StatRoute};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_char, c_int, c_void};
use core::mem::{MaybeUninit, align_of, offset_of, size_of};
use core::ptr;

unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
}

#[repr(C)]
pub struct Timeval {
    sec: i64,
    usec: i64,
}

use vstd::prelude::*;
verus! {
/// The name for the array of the caller.
#[inline(always)]
fn hand_over(mut out: Room<'_, u8>, name: &checks::Name)
    requires name.count <= 65, out.all().len() == name.count,
{
    out.copy(head(&name.bytes, name.count));
}
#[derive(Default)]
#[repr(C)]
pub struct Timespec {
    sec: i64,
    nsec: i64,
}
// The reference's native struct stat and Linux native kernel stat layout
// agree on all data fields. The libc result explicitly normalizes reserved
// words rather than promising to preserve bytes returned by the kernel.
#[cfg(target_arch = "x86_64")]
#[derive(Default)]
#[repr(C)]
pub struct Stat {
    dev: u64,
    ino: u64,
    nlink: u64,
    mode: u32,
    uid: u32,
    gid: u32,
    pad: u32,
    rdev: u64,
    size: i64,
    blksize: i64,
    blocks: i64,
    atime: Timespec,
    mtime: Timespec,
    ctime: Timespec,
    reserved: [i64; 3],
}

#[cfg(target_arch = "aarch64")]
#[derive(Default)]
#[repr(C)]
pub struct Stat {
    dev: u64,
    ino: u64,
    mode: u32,
    nlink: u32,
    uid: u32,
    gid: u32,
    rdev: u64,
    pad: u64,
    size: i64,
    blksize: i32,
    pad2: i32,
    blocks: i64,
    atime: Timespec,
    mtime: Timespec,
    ctime: Timespec,
    reserved: [u32; 2],
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn normalize_stat(s:Stat)->(r:Stat)
    ensures r.pad==0, r.pad2==0, r.reserved@[0]==0, r.reserved@[1]==0,
        r.dev==s.dev, r.ino==s.ino, r.nlink==s.nlink, r.mode==s.mode,
        r.uid==s.uid, r.gid==s.gid, r.rdev==s.rdev, r.size==s.size,
        r.blksize==s.blksize, r.blocks==s.blocks,
        r.atime.sec==s.atime.sec, r.atime.nsec==s.atime.nsec,
        r.mtime.sec==s.mtime.sec, r.mtime.nsec==s.mtime.nsec,
        r.ctime.sec==s.ctime.sec, r.ctime.nsec==s.ctime.nsec,
{ Stat {pad:0,pad2:0,reserved:[0;2],..s} }

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn normalize_stat(s:Stat)->(r:Stat)
    ensures r.pad==0, r.reserved@[0]==0, r.reserved@[1]==0, r.reserved@[2]==0,
        r.dev==s.dev,
        r.ino==s.ino,
        r.nlink==s.nlink,
        r.mode==s.mode,
        r.uid==s.uid,
        r.gid==s.gid,
        r.rdev==s.rdev,
        r.size==s.size,
        r.blksize==s.blksize,
        r.blocks==s.blocks,
        r.atime.sec==s.atime.sec,
        r.atime.nsec==s.atime.nsec,
        r.mtime.sec==s.mtime.sec,
        r.mtime.nsec==s.mtime.nsec,
        r.ctime.sec==s.ctime.sec,
        r.ctime.nsec==s.ctime.nsec,
{ Stat {pad:0,reserved:[0;3],..s} }
}

const _: () = assert!(size_of::<Timespec>() == 16 && align_of::<Timespec>() == 8);
const _: () = assert!(offset_of!(Timespec, nsec) == 8);
const _: () = assert!(size_of::<Timeval>() == 16 && offset_of!(Timeval, usec) == 8);
#[cfg(target_arch = "x86_64")]
const _: () = assert!(size_of::<Stat>() == 144 && align_of::<Stat>() == 8);
#[cfg(target_arch = "x86_64")]
const _: () = assert!(offset_of!(Stat, nlink) == 16 && offset_of!(Stat, mode) == 24);
#[cfg(target_arch = "x86_64")]
const _: () = assert!(offset_of!(Stat, rdev) == 40 && offset_of!(Stat, size) == 48);
#[cfg(target_arch = "x86_64")]
const _: () = assert!(offset_of!(Stat, atime) == 72 && offset_of!(Stat, reserved) == 120);

#[cfg(target_arch = "aarch64")]
const _: () = assert!(size_of::<Stat>() == 128 && align_of::<Stat>() == 8);
#[cfg(target_arch = "aarch64")]
const _: () = assert!(offset_of!(Stat, mode) == 16 && offset_of!(Stat, nlink) == 20);
#[cfg(target_arch = "aarch64")]
const _: () = assert!(offset_of!(Stat, rdev) == 32 && offset_of!(Stat, size) == 48);
#[cfg(target_arch = "aarch64")]
const _: () = assert!(offset_of!(Stat, atime) == 72 && offset_of!(Stat, reserved) == 120);

#[inline(always)]
fn sys5(nr: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    let r;
    // The kernel can access caller buffers. Do not mark as pure or nomem.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax") nr => r, in("rdi") a, in("rsi") b, in("rdx") c,
            in("r10") d, in("r8") e, lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(nr),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                crate::arch::Word::word(e),
                0,
            ) as _;
        }
    }
    r
}

unsafe extern "C" {
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}
#[inline(always)]
fn sys4(nr: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    sys5(nr, a, b, c, d, 0)
}

#[inline(always)]
fn errno(err: c_int) -> isize {
    // This archive member can be called only after the static CRT owns FS.
    unsafe { __errno_location().write(err) };
    -1
}

#[inline(always)]
fn ret(raw: usize) -> isize {
    let err = checks::raw_errno(raw);
    if err != 0 { errno(err) } else { raw as isize }
}

#[inline(always)]
fn raw_error(err: c_int) -> usize {
    checks::error_raw(err)
}

// Generic paths not requiring a user-space fallback on Linux x86-64.
macro_rules! path_calls {
    ($($fn:ident = $n:expr, $out:ty, ($($arg:ident : $ty:ty),*), ($a:expr, $b:expr, $c:expr, $d:expr);)*) => {$(
        /// # Safety
        /// The native POSIX argument contract applies; all non-optional paths
        /// must be readable NUL-terminated C strings during the syscall.
        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub unsafe extern "C" fn $fn($($arg: $ty),*) -> $out {
            ret(sys4($n, $a as usize, $b as usize, $c as usize, $d as usize)) as $out
        }
    )*};
}
path_calls! {
    access = 21, c_int, (path:*const c_char, mode:c_int), (path, mode, 0, 0);
    chdir = 80, c_int, (path:*const c_char), (path, 0, 0, 0);
    mkdir = 83, c_int, (path:*const c_char, mode:u32), (path, mode, 0, 0);
    mkdirat = 258, c_int, (fd:c_int, path:*const c_char, mode:u32), (fd, path, mode, 0);
    rmdir = 84, c_int, (path:*const c_char), (path, 0, 0, 0);
    rename = 82, c_int, (old:*const c_char, new:*const c_char), (old, new, 0, 0);
    renameat = 264, c_int, (old_fd:c_int, old:*const c_char, new_fd:c_int, new:*const c_char), (old_fd, old, new_fd, new);
    link = 86, c_int, (old:*const c_char, new:*const c_char), (old, new, 0, 0);
    symlink = 88, c_int, (old:*const c_char, new:*const c_char), (old, new, 0, 0);
    symlinkat = 266, c_int, (old:*const c_char, fd:c_int, new:*const c_char), (old, fd, new, 0);
    truncate = 76, c_int, (path:*const c_char, len:i64), (path, len, 0, 0);
    chmod = 90, c_int, (path:*const c_char, mode:u32), (path, mode, 0, 0);
}

/// # Safety
/// old and new are valid NUL-terminated C pathnames.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn linkat(
    old_fd: c_int,
    old: *const c_char,
    new_fd: c_int,
    new: *const c_char,
    flags: c_int,
) -> c_int {
    ret(sys5(
        265,
        old_fd as usize,
        old as usize,
        new_fd as usize,
        new as usize,
        flags as usize,
    )) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn ftruncate(fd: c_int, len: i64) -> c_int {
    ret(sys4(77, fd as usize, len as usize, 0, 0)) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn umask(mode: u32) -> u32 {
    sys4(95, mode as usize, 0, 0, 0) as u32
}

/// # Safety
/// Valid native utimensat paths and optional readable pair of timespecs.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn utimensat(
    fd: c_int,
    path: *const c_char,
    times: *const Timespec,
    flags: c_int,
) -> c_int {
    let mut effective = times;
    if !times.is_null() {
        // SAFETY: the contract; an array of the caller.
        let [first, second] = unsafe { &*times.cast::<[Timespec; 2]>() };
        if checks::current_times(first.nsec, second.nsec) {
            effective = ptr::null();
        }
    }
    let mut r = sys4(
        280,
        fd as usize,
        path as usize,
        effective as usize,
        flags as usize,
    );
    // AArch64 has no older call.
    if !cfg!(target_arch = "x86_64") || checks::raw_errno(r) != checks::ENOSYS || flags != 0 {
        return ret(r) as c_int;
    }
    let mut tv = [Timeval { sec: 0, usec: 0 }, Timeval { sec: 0, usec: 0 }];
    let fallback = if effective.is_null() {
        ptr::null()
    } else {
        for (i, out) in tv.iter_mut().enumerate() {
            let t = unsafe { &*effective.add(i) };
            let status = checks::valid_or_special(t.nsec);
            if status != 0 {
                return errno(status) as c_int;
            }
            *out = Timeval {
                sec: t.sec,
                usec: checks::micros(t.nsec),
            };
        }
        tv.as_ptr()
    };
    r = sys4(261, fd as usize, path as usize, fallback as usize, 0);
    if checks::raw_errno(r) == checks::ENOSYS && fd == checks::AT_FDCWD {
        r = sys4(235, path as usize, fallback as usize, 0, 0);
    }
    ret(r) as c_int
}

#[inline(always)]
fn readlink_inner(fd: Option<c_int>, path: *const c_char, out: *mut c_char, n: usize) -> isize {
    let mut dummy = 0;
    let out = if n == 0 { &raw mut dummy } else { out };
    let size = checks::readlink_len(n);
    let raw = match fd {
        Some(fd) => sys4(267, fd as usize, path as usize, out as usize, size),
        None => sys4(89, path as usize, out as usize, size, 0),
    };
    ret(checks::readlink_result(raw, n))
}

/// # Safety
/// A valid C path, plus n writable bytes if n is nonzero.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn readlink(path: *const c_char, out: *mut c_char, n: usize) -> isize {
    readlink_inner(None, path, out, n)
}
/// # Safety
/// A valid C path, plus n writable bytes if n is nonzero.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn readlinkat(
    fd: c_int,
    path: *const c_char,
    out: *mut c_char,
    n: usize,
) -> isize {
    readlink_inner(Some(fd), path, out, n)
}

/// # Safety
/// Valid C path and writable native stat structure with no overlapping storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __fstatat(
    fd: c_int,
    path: *const c_char,
    out: *mut Stat,
    flags: c_int,
) -> c_int {
    // Both public stat and native pointer contract require a path. Some Linux
    // kernels allow NULL AT_EMPTY_PATH; it is outside this libc entry point.
    if path.is_null() {
        return errno(14) as c_int;
    }
    // Only the kernel reads the path where its first byte does not matter, so
    // that a bad address is EFAULT.
    let matters = match flags {
        checks::AT_EMPTY_PATH => fd >= 0,
        0 | checks::AT_SYMLINK_NOFOLLOW => cfg!(target_arch = "x86_64") && fd != checks::AT_FDCWD,
        _ => false,
    };
    let head = if matters {
        // SAFETY: the caller's C path.
        unsafe { path.cast::<u8>().read() }
    } else {
        b'.'
    };
    let mut storage = MaybeUninit::<Stat>::zeroed();
    let k = storage.as_mut_ptr() as usize;
    let p = path as usize;
    let d = fd as usize;
    let mut raw = match checks::stat_route(fd, head, flags) {
        StatRoute::Fstat => sys4(5, d, k, 0, 0),
        StatRoute::Stat => sys4(4, p, k, 0, 0),
        StatRoute::Lstat => sys4(6, p, k, 0, 0),
        StatRoute::Fstatat => sys4(262, d, p, k, flags as usize),
    };
    // O_PATH fallback on kernels that return EBADF for fstat but expose the
    // fd. Old kernels lacking AT_EMPTY_PATH itself are outside this slice.
    if matches!(checks::stat_route(fd, head, flags), StatRoute::Fstat)
        && checks::raw_errno(raw) == checks::EBADF
        && checks::raw_errno(sys4(72, d, 1, 0, 0)) == 0
    {
        raw = sys4(262, d, p, k, flags as usize);
    }
    let rv = ret(raw) as c_int;
    if rv == 0 {
        // Kernel native stat success fills the field values; all fields are
        // integers, padded bytes were initialized and are not exported.
        let s = unsafe { storage.assume_init() };
        unsafe { out.write(normalize_stat(s)) };
    }
    rv
}

/// # Safety
/// out is a valid writable native stat structure.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __fstat(fd: c_int, out: *mut Stat) -> c_int {
    if fd < 0 {
        return errno(checks::EBADF) as c_int;
    }
    unsafe { __fstatat(fd, c"".as_ptr(), out, checks::AT_EMPTY_PATH) }
}

/// # Safety
/// Valid C path and writable native stat structure with no overlapping storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn stat(path: *const c_char, out: *mut Stat) -> c_int {
    unsafe { __fstatat(checks::AT_FDCWD, path, out, 0) }
}
/// # Safety
/// Valid C path and writable native stat structure with no overlapping storage.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn lstat(path: *const c_char, out: *mut Stat) -> c_int {
    unsafe { __fstatat(checks::AT_FDCWD, path, out, checks::AT_SYMLINK_NOFOLLOW) }
}

#[derive(Clone, Copy)]
#[repr(C)]
struct StatxTime {
    sec: i64,
    nsec: u32,
    reserved: u32,
}

// Zeroed in the legacy path so everything unsupported by fstatat reports
// absent, including birth time, mount ID, atomic-write and direct-I/O metadata.
#[repr(C)]
pub struct Statx {
    mask: u32,
    blksize: u32,
    attributes: u64,
    nlink: u32,
    uid: u32,
    gid: u32,
    mode: u16,
    pad0: u16,
    ino: u64,
    size: u64,
    blocks: u64,
    attributes_mask: u64,
    atime: StatxTime,
    btime: StatxTime,
    ctime: StatxTime,
    mtime: StatxTime,
    rdev_major: u32,
    rdev_minor: u32,
    dev_major: u32,
    dev_minor: u32,
    rest: [u64; 14],
}
const _: () = assert!(
    size_of::<Statx>() == 256
        && align_of::<Statx>() == 8
        && offset_of!(Statx, ino) == 32
        && offset_of!(Statx, atime) == 64
        && offset_of!(Statx, rdev_major) == 128
        && offset_of!(Statx, rest) == 144
);
fn statx_time(time: Timespec) -> StatxTime {
    StatxTime {
        sec: time.sec,
        nsec: time.nsec as u32,
        reserved: 0,
    }
}

/// # Safety
/// Path is a readable NUL-terminated pathname; out is writable nonoverlapping
/// storage for a native libc statx. Metadata belongs to owned/authorized paths.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn statx(
    fd: c_int,
    path: *const c_char,
    flags: c_int,
    mask: u32,
    out: *mut Statx,
) -> c_int {
    let raw = sys5(
        332,
        fd as usize,
        path as usize,
        flags as usize,
        mask as usize,
        out as usize,
    );
    if !checks::statx_legacy(raw) {
        return ret(raw) as c_int;
    }
    // Exactly the pinned musl policy: same flags, no request-mask synthesis.
    let mut st = Stat::default();
    // SAFETY: the path of the caller, and a live structure.
    let r = unsafe { __fstatat(fd, path, &raw mut st, flags) };
    if r != 0 {
        return r;
    }
    let (rdev_major, rdev_minor) = checks::statx_device(st.rdev);
    let (dev_major, dev_minor) = checks::statx_device(st.dev);
    unsafe {
        out.write(Statx {
            mask: checks::statx_mask(),
            blksize: st.blksize as u32,
            attributes: 0,
            // The kernel type is wider on x86-64.
            #[allow(clippy::unnecessary_cast)]
            nlink: st.nlink as u32,
            uid: st.uid,
            gid: st.gid,
            mode: st.mode as u16,
            pad0: 0,
            ino: st.ino,
            size: st.size as u64,
            blocks: st.blocks as u64,
            attributes_mask: 0,
            atime: statx_time(st.atime),
            btime: StatxTime {
                sec: 0,
                nsec: 0,
                reserved: 0,
            },
            ctime: statx_time(st.ctime),
            mtime: statx_time(st.mtime),
            rdev_major,
            rdev_minor,
            dev_major,
            dev_minor,
            rest: [0; 14],
        })
    };
    0
}

#[inline(always)]
fn raw_clock_adjtime(clock: c_int, tx: *mut c_void) -> usize {
    let (nr, first, second) = checks::timex_route(clock, tx as usize);
    sys4(nr, first, second, 0, 0)
}

/// # Safety
/// tx must point to a live, readable and writable native Linux struct timex.
/// The caller chooses the clock and modes; the kernel enforces permissions.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn clock_adjtime(clock: c_int, tx: *mut c_void) -> c_int {
    ret(raw_clock_adjtime(clock, tx)) as c_int
}

/// # Safety
/// tx must point to a live, readable and writable native Linux struct timex.
/// The caller chooses the modes; the kernel enforces permissions.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn adjtimex(tx: *mut c_void) -> c_int {
    ret(raw_clock_adjtime(checks::CLOCK_REALTIME, tx)) as c_int
}

// LP64 Linux timex wire image. Only modes and offset are interpreted here;
// the remaining signed-long sequence is zero on entry and not read back.
#[repr(C)]
struct AdjtimeWire {
    modes: u32,
    reserved_align: u32,
    offset: i64,
    rest: [u64; 24],
}
const _: () = assert!(size_of::<AdjtimeWire>() == 208);
const _: () = assert!(align_of::<AdjtimeWire>() == 8);
const _: () = assert!(offset_of!(AdjtimeWire, modes) == 0);
const _: () = assert!(offset_of!(AdjtimeWire, offset) == 8);

/// # Safety
/// Non-null arguments designate readable/writable LP64 timeval records
/// respectively. The caller must be authorized to request a non-null update;
/// the kernel controls clock effects, permissions, and returned offsets.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn adjtime(input: *const Timeval, output: *mut Timeval) -> c_int {
    let query = input.is_null();
    let (sec, usec) = if query {
        (0, 0)
    } else {
        unsafe { ((*input).sec, (*input).usec) }
    };
    let Some((modes, offset)) = checks::adjtime_plan(query, sec, usec) else {
        return errno(checks::EINVAL) as c_int;
    };
    let mut tx = AdjtimeWire {
        modes,
        reserved_align: 0,
        offset,
        rest: [0; 24],
    };
    let result = ret(raw_clock_adjtime(
        checks::CLOCK_REALTIME,
        (&raw mut tx).cast(),
    ));
    if result < 0 {
        return -1;
    }
    if !output.is_null() {
        let (sec, usec) = checks::adjtime_split(tx.offset);
        unsafe { output.write(Timeval { sec, usec }) };
    }
    0
}

#[inline(always)]
fn raw_cgt(clock: c_int, out: *mut Timespec) -> usize {
    // Some vDSOs answer an error for a clock that the system call supports.
    if let Some(r @ (0 | -22)) = crate::vdso::clock_gettime(clock, out) {
        return r as usize;
    }
    let r = sys4(228, clock as usize, out as usize, 0, 0);
    if checks::raw_errno(r) != checks::ENOSYS {
        return r;
    }
    if clock != checks::CLOCK_REALTIME {
        return raw_error(checks::EINVAL);
    }
    // Native x86-64 timespec/timeval layout is two signed long fields.
    let r = sys4(96, out as usize, 0, 0, 0);
    if checks::raw_errno(r) == 0 {
        let Some(ns) = checks::nanos_from_micros(unsafe { (*out).nsec }) else {
            return raw_error(5);
        };
        unsafe { (*out).nsec = ns };
    }
    r
}

/// # Safety
/// out points to a writable native timespec.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __clock_gettime(clock: c_int, out: *mut Timespec) -> c_int {
    ret(raw_cgt(clock, out)) as c_int
}
/// # Safety
/// out is null or points to a writable native timespec.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn clock_getres(clock: c_int, out: *mut Timespec) -> c_int {
    ret(sys4(229, clock as usize, out as usize, 0, 0)) as c_int
}

#[inline(always)]
fn raw_sleep(clock: c_int, flags: c_int, req: *const Timespec, rem: *mut Timespec) -> usize {
    match checks::sleep_route(clock, flags) {
        SleepRoute::Reject => raw_error(checks::EINVAL),
        SleepRoute::Nanosleep => point(35, req as usize, rem as usize, 0, 0, 0, 0),
        SleepRoute::ClockNanosleep => point(
            230,
            clock as usize,
            flags as usize,
            req as usize,
            rem as usize,
            0,
            0,
        ),
    }
}

/// # Safety
/// req is a readable and rem an optional writable native timespec.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __clock_nanosleep(
    clock: c_int,
    flags: c_int,
    req: *const Timespec,
    rem: *mut Timespec,
) -> c_int {
    checks::raw_errno(raw_sleep(clock, flags, req, rem))
}
/// # Safety
/// req is a readable and rem an optional writable native timespec.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn nanosleep(req: *const Timespec, rem: *mut Timespec) -> c_int {
    ret(raw_sleep(checks::CLOCK_REALTIME, 0, req, rem)) as c_int
}

/// # Safety
/// out is null or writable as a native timeval. tz is ignored as in musl.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn gettimeofday(out: *mut Timeval, _tz: *mut c_void) -> c_int {
    if out.is_null() {
        return 0;
    }
    let mut ts = Timespec { sec: 0, nsec: 0 };
    let result = ret(raw_cgt(checks::CLOCK_REALTIME, &raw mut ts));
    if result < 0 {
        return -1;
    }
    if !checks::normal_ns(ts.nsec) {
        return errno(5) as c_int;
    }
    let usec = checks::micros(ts.nsec);
    unsafe { out.write(Timeval { sec: ts.sec, usec }) };
    0
}

/// # Safety
/// out is null or writable as a native time_t.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn time(out: *mut i64) -> i64 {
    let mut ts = Timespec { sec: 0, nsec: 0 };
    if ret(raw_cgt(checks::CLOCK_REALTIME, &raw mut ts)) < 0 {
        return -1;
    }
    if !out.is_null() {
        unsafe { out.write(ts.sec) };
    }
    ts.sec
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __fstat",
    ".hidden __fstatat",
    ".hidden __clock_gettime",
    ".hidden __clock_nanosleep",
    ".weak fstat",
    ".set fstat, __fstat",
    ".weak fstatat",
    ".set fstatat, __fstatat",
    ".weak clock_gettime",
    ".set clock_gettime, __clock_gettime",
    ".weak clock_nanosleep",
    ".set clock_nanosleep, __clock_nanosleep",
);

// Native UTS and interval layouts used by both the C ABI and Linux.
#[repr(C)]
pub struct Uts {
    fields: [[u8; 65]; 6],
}
#[repr(C)]
pub struct Timer {
    interval: Timeval,
    value: Timeval,
}
const _: () = assert!(size_of::<Uts>() == 390 && align_of::<Uts>() == 1);
const _: () = assert!(size_of::<Timer>() == 32 && offset_of!(Timer, value) == 16);

/// # Safety
/// The caller supplies a live, writable native utsname object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uname(out: *mut Uts) -> c_int {
    ret(sys4(63, out as usize, 0, 0, 0)) as c_int
}

unsafe fn name_copy(out: *mut c_char, cap: usize, domain: bool) -> c_int {
    let mut kernel = Uts {
        fields: [[0; 65]; 6],
    };
    if ret(sys4(63, &raw mut kernel as usize, 0, 0, 0)) != 0 {
        return -1;
    }
    let field = if domain {
        &kernel.fields[5]
    } else {
        &kernel.fields[1]
    };
    match checks::materialize(field, cap, domain) {
        Some(data) => {
            if data.count != 0 {
                // SAFETY: the caller grants `cap` bytes, and the count is not more.
                hand_over(unsafe { Room::new(out.cast(), data.count) }, &data);
            }
            0
        }
        None => errno(checks::EINVAL) as c_int,
    }
}

/// # Safety
/// The caller grants a writable window of cap bytes when nonempty.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gethostname(out: *mut c_char, cap: usize) -> c_int {
    unsafe { name_copy(out, cap, false) }
}

/// # Safety
/// The caller grants a writable window of cap bytes when nonempty.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getdomainname(out: *mut c_char, cap: usize) -> c_int {
    unsafe { name_copy(out, cap, true) }
}

#[unsafe(no_mangle)]
pub extern "C" fn sleep(seconds: u32) -> u32 {
    let mut duration = Timespec {
        sec: seconds as i64,
        nsec: 0,
    };
    let req = &raw mut duration;
    let status = unsafe { nanosleep(req, req) };
    checks::remainder(status, duration.sec)
}

#[unsafe(no_mangle)]
pub extern "C" fn usleep(micros: u32) -> i32 {
    let (sec, nsec) = checks::subsecond(micros);
    let mut duration = Timespec { sec, nsec };
    let req = &raw mut duration;
    unsafe { nanosleep(req, req) }
}

/// # Safety
/// out is writable as an itimerval.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getitimer(which: i32, out: *mut Timer) -> i32 {
    ret(sys4(36, which as usize, out as usize, 0, 0)) as i32
}

/// # Safety
/// current is readable. old is null or writable as a disjoint itimerval.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setitimer(which: i32, current: *const Timer, old: *mut Timer) -> i32 {
    ret(sys4(38, which as usize, current as usize, old as usize, 0)) as i32
}

fn replace_timer(new: Timer, fine: bool) -> u32 {
    let mut old = Timer {
        interval: Timeval { sec: 0, usec: 0 },
        value: Timeval { sec: 0, usec: 0 },
    };
    if unsafe { setitimer(0, &raw const new, &raw mut old) } != 0 {
        return if fine { u32::MAX } else { 0 };
    }
    checks::previous_alarm(old.value.sec, old.value.usec, fine)
}

#[unsafe(no_mangle)]
pub extern "C" fn alarm(sec: u32) -> u32 {
    replace_timer(
        Timer {
            interval: Timeval { sec: 0, usec: 0 },
            value: Timeval {
                sec: sec as i64,
                usec: 0,
            },
        },
        false,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn ualarm(value: u32, interval: u32) -> u32 {
    replace_timer(
        Timer {
            interval: Timeval {
                sec: 0,
                usec: interval as i64,
            },
            value: Timeval {
                sec: 0,
                usec: value as i64,
            },
        },
        true,
    )
}

/// # Safety
/// For a supported base, out points to writable native timespec storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn timespec_get(out: *mut Timespec, base: i32) -> i32 {
    let status = if base == 1 {
        unsafe { __clock_gettime(checks::CLOCK_REALTIME, out) }
    } else {
        -1
    };
    checks::utc_result(base, status)
}

/// # Safety
/// value points to a readable native timespec. The kernel validates
/// clock ID, ranges and authorization before changing any state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn clock_settime(clock: i32, value: *const Timespec) -> i32 {
    ret(sys4(227, clock as usize, value as usize, 0, 0)) as i32
}

unsafe extern "C" {
    fn getenv(name: *const c_char) -> *mut c_char;
    fn getcwd(out: *mut c_char, n: usize) -> *mut c_char;
    fn strdup(s: *const c_char) -> *mut c_char;
}

/// GNU's logical spelling is accepted only after two successful stat snapshots
/// identify the same directory. Like getenv, the snapshot requires the caller
/// not to race process environment mutation; two stats are not an atomic fs view.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_current_dir_name() -> *mut c_char {
    let p = unsafe { getenv(c"PWD".as_ptr()) };
    if !p.is_null() && unsafe { p.read() } != 0 {
        let mut a = MaybeUninit::<Stat>::zeroed();
        let mut b = MaybeUninit::<Stat>::zeroed();
        if unsafe { stat(p, a.as_mut_ptr()) } == 0
            && unsafe { stat(c".".as_ptr(), b.as_mut_ptr()) } == 0
        {
            let (a, b) = unsafe { (a.assume_init(), b.assume_init()) };
            if checks::same_directory(a.dev, a.ino, b.dev, b.ino) {
                return unsafe { strdup(p) };
            }
        }
    }
    unsafe { getcwd(ptr::null_mut(), 0) }
}

/// # Safety
/// Both paths must be readable C strings. Directory descriptors follow the
/// native Linux renameat contract; this function does not assume ownership.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn renameat2(
    oldfd: c_int,
    old: *const c_char,
    newfd: c_int,
    new: *const c_char,
    flags: u32,
) -> c_int {
    let (nr, a, b, c, d, e) = checks::rename_plan(
        oldfd,
        old.expose_provenance(),
        newfd,
        new.expose_provenance(),
        flags,
    );
    ret(sys5(nr, a, b, c, d, e)) as c_int
}

/// # Safety
/// Same path and output requirements as the corresponding stat entry point.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __xstat(_version: c_int, path: *const c_char, out: *mut Stat) -> c_int {
    unsafe { stat(path, out) }
}

/// # Safety
/// Same path and output requirements as the corresponding stat entry point.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __lxstat(_version: c_int, path: *const c_char, out: *mut Stat) -> c_int {
    unsafe { lstat(path, out) }
}

/// # Safety
/// Same path and output requirements as the corresponding stat entry point.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __fxstat(_version: c_int, fd: c_int, out: *mut Stat) -> c_int {
    unsafe { __fstat(fd, out) }
}

/// # Safety
/// Same path and output requirements as the corresponding stat entry point.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __fxstatat(
    _version: c_int,
    fd: c_int,
    path: *const c_char,
    out: *mut Stat,
    flags: c_int,
) -> c_int {
    unsafe { __fstatat(fd, path, out, flags) }
}
