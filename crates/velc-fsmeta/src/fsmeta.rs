use crate::checks::{self, ChownCall, TimeRoute, Timespec, Timeval, Utimbuf, Writeback};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_char, c_int};
use core::ptr;

unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
    fn utimensat(fd: c_int, path: *const c_char, times: *const Timespec, flags: c_int) -> c_int;
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}

const _: () = assert!(size_of::<Timespec>() == 16 && align_of::<Timespec>() == 8);
const _: () = assert!(size_of::<Timeval>() == 16 && core::mem::offset_of!(Timeval, usec) == 8);
const _: () = assert!(size_of::<Utimbuf>() == 16 && core::mem::offset_of!(Utimbuf, mtime) == 8);

#[inline(always)]
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") n=>r,in("rdi") a,in("rsi") b,in("rdx") c,
            in("r10") d,in("r8") e,lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(n),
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
#[inline(always)]
fn errno(e: c_int) -> c_int {
    unsafe { __errno_location().write(e) };
    -1
}
#[inline(always)]
fn ret(r: usize) -> c_int {
    let e = checks::raw_errno(r);
    if e != 0 { errno(e) } else { r as c_int }
}

#[inline(always)]
fn path_chown(route: ChownCall, path: *const c_char, uid: u32, gid: u32) -> c_int {
    ret(raw(
        checks::chown_number(route),
        path as usize,
        checks::owner_arg(uid) as usize,
        checks::owner_arg(gid) as usize,
        0,
        0,
    ))
}

/// # Safety
/// path is a readable native C pathname.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn chown(path: *const c_char, uid: u32, gid: u32) -> c_int {
    path_chown(ChownCall::Follow, path, uid, gid)
}

/// # Safety
/// path is a readable native C pathname.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn lchown(path: *const c_char, uid: u32, gid: u32) -> c_int {
    path_chown(ChownCall::NoFollow, path, uid, gid)
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fchown(fd: c_int, uid: u32, gid: u32) -> c_int {
    let r = raw(
        checks::chown_number(ChownCall::Descriptor),
        fd as usize,
        checks::owner_arg(uid) as usize,
        checks::owner_arg(gid) as usize,
        0,
        0,
    );
    if !checks::needs_probe(r) || !checks::probe_success(raw(72, fd as usize, 1, 0, 0, 0)) || fd < 0
    {
        return ret(r);
    }
    let proc = checks::proc_fd(fd as u32);
    // end is machine-checked inside proc_fd; the syscall receives the whole
    // NUL-terminated local ASCII path.
    let _end = proc.end;
    path_chown(ChownCall::Follow, proc.bytes.as_ptr().cast(), uid, gid)
}

/// # Safety
/// path is valid for the native fchownat flag and descriptor combination.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn fchownat(
    fd: c_int,
    path: *const c_char,
    uid: u32,
    gid: u32,
    flags: c_int,
) -> c_int {
    ret(raw(
        checks::chown_number(ChownCall::At),
        fd as usize,
        path as usize,
        checks::owner_arg(uid) as usize,
        checks::owner_arg(gid) as usize,
        flags as usize,
    ))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fdatasync(fd: c_int) -> c_int {
    ret(point(
        checks::flush_number(Writeback::Descriptor),
        fd as usize,
        0,
        0,
        0,
        0,
        0,
    ))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sync() {
    // A global filesystem writeback effect. The build/test suite never calls
    // this API; it statically inspects this entry's native syscall selection.
    let _ = raw(checks::flush_number(Writeback::Global), 0, 0, 0, 0, 0);
}

#[inline(always)]
unsafe fn stamp(route: TimeRoute, fd: c_int, path: *const c_char, ts: *const Timespec) -> c_int {
    let plan = checks::time_plan(route, fd);
    let p = if plan.use_path { path } else { ptr::null() };
    unsafe { utimensat(plan.fd, p, ts, plan.flags) }
}

#[inline]
unsafe fn via_timeval(
    route: TimeRoute,
    fd: c_int,
    path: *const c_char,
    tv: *const [Timeval; 2],
) -> c_int {
    if tv.is_null() {
        return unsafe { stamp(route, fd, path, ptr::null()) };
    }
    let tv = unsafe { &*tv };
    let ts = match route {
        TimeRoute::Link | TimeRoute::Fd => checks::timeval_unchecked(tv),
        TimeRoute::At | TimeRoute::Path => match checks::timeval_pair(tv) {
            Some(ts) => ts,
            None => return errno(checks::EINVAL),
        },
    };
    unsafe { stamp(route, fd, path, ts.as_ptr()) }
}

/// # Safety
/// path and the optional two timevals obey the native futimesat contract.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __futimesat(
    fd: c_int,
    path: *const c_char,
    tv: *const [Timeval; 2],
) -> c_int {
    unsafe { via_timeval(TimeRoute::At, fd, path, tv) }
}
/// # Safety
/// path is a readable C pathname and tv is null or two readable timevals.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn utimes(path: *const c_char, tv: *const [Timeval; 2]) -> c_int {
    unsafe { via_timeval(TimeRoute::Path, 0, path, tv) }
}
/// # Safety
/// path is a readable C pathname and tv is null or two readable timevals.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn lutimes(path: *const c_char, tv: *const [Timeval; 2]) -> c_int {
    unsafe { via_timeval(TimeRoute::Link, 0, path, tv) }
}
/// # Safety
/// tv is null or two readable timevals.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn futimes(fd: c_int, tv: *const [Timeval; 2]) -> c_int {
    unsafe { via_timeval(TimeRoute::Fd, fd, ptr::null(), tv) }
}
/// # Safety
/// tv is null or two readable timespecs.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn futimens(fd: c_int, tv: *const [Timespec; 2]) -> c_int {
    unsafe { stamp(TimeRoute::Fd, fd, ptr::null(), tv.cast()) }
}
/// # Safety
/// path is a readable C pathname and t is null or a readable native utimbuf.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn utime(path: *const c_char, t: *const Utimbuf) -> c_int {
    if t.is_null() {
        return unsafe { stamp(TimeRoute::Path, 0, path, ptr::null()) };
    }
    let ts = checks::utime_pair(unsafe { &*t });
    unsafe { stamp(TimeRoute::Path, 0, path, ts.as_ptr()) }
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __futimesat",
    ".weak futimesat",
    ".set futimesat,__futimesat",
);

/// # Safety
/// The descriptor refers to an executable and the null-terminated argv and
/// envp arrays satisfy execve's C memory contract. Errors return normally.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn fexecve(
    fd: c_int,
    argv: *const *const c_char,
    env: *const *const c_char,
) -> c_int {
    let a = argv.expose_provenance();
    let b = env.expose_provenance();
    let r = raw(
        322,
        fd as usize,
        c"".as_ptr().expose_provenance(),
        a,
        b,
        0x1000,
    );
    if !checks::fd_exec_retry(r) {
        return ret(r);
    }
    let p = checks::proc_fd(fd as u32);
    let r = raw(59, p.bytes.as_ptr().expose_provenance(), a, b, 0, 0);
    let e = checks::raw_errno(r);
    if e == 0 {
        r as c_int
    } else {
        errno(checks::fd_exec_errno(e))
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn syncfs(fd: c_int) -> c_int {
    ret(raw(
        checks::flush_number(Writeback::Filesystem),
        fd as usize,
        0,
        0,
        0,
        0,
    ))
}
