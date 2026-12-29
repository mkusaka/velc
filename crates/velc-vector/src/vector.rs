use crate::checks::{self, Dispatch, Timespec, Timeval};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_int, c_void};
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
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}

#[repr(C)]
pub struct Iovec {
    base: *mut c_void,
    len: usize,
}
#[repr(C)]
pub struct FdSet {
    words: [u64; 16],
}
#[repr(C)]
pub struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}
#[repr(C)]
pub struct SignalSet {
    words: [u64; 16],
}
const _: () = assert!(
    size_of::<Iovec>() == checks::IOV_BYTES
        && align_of::<Iovec>() == 8
        && core::mem::offset_of!(Iovec, len) == 8
);
const _: () = assert!(size_of::<FdSet>() == 128 && align_of::<FdSet>() == 8);
const _: () = assert!(size_of::<SignalSet>() == 128 && align_of::<SignalSet>() == 8);
const _: () = assert!(
    size_of::<PollFd>() == 8
        && align_of::<PollFd>() == 4
        && core::mem::offset_of!(PollFd, revents) == 6
);
const _: () = assert!(size_of::<Timespec>() == 16 && size_of::<Timeval>() == 16);
const _: () = assert!(
    size_of::<checks::KernelMask>() == 16 && core::mem::offset_of!(checks::KernelMask, size) == 8
);

#[inline(always)]
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") n=>r,in("rdi") a,in("rsi") b,in("rdx") c,
        in("r10") d,in("r8") e,in("r9") f,lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                crate::arch::Word::word(e),
                crate::arch::Word::word(f),
            ) as _;
        }
    }
    r
}
#[inline(always)]
fn errno(e: c_int) -> isize {
    unsafe { __errno_location().write(e) };
    -1
}
#[inline(always)]
fn ret(r: usize) -> isize {
    let e = checks::raw_errno(r);
    if e != 0 { errno(e) } else { r as isize }
}
#[inline(always)]
fn positional(
    n: usize,
    fd: c_int,
    iov: *const Iovec,
    count: c_int,
    offset: i64,
    flags: c_int,
) -> usize {
    let words = checks::offset_words(offset);
    point(
        n,
        fd as usize,
        iov as usize,
        checks::count_word(count) as usize,
        words.lo as usize,
        words.hi as usize,
        flags as usize,
    )
}

macro_rules! simple_vec {
    ($($name:ident=$nr:expr;)*) => {$(
        /// # Safety
        /// iov points to the requested number of native C iovec records with
        /// destination buffers writable for read or source buffers readable
        /// for write, as required by the corresponding Linux syscall.
        #[cfg_attr(not(test),unsafe(no_mangle))]
        pub unsafe extern "C" fn $name(fd:c_int,iov:*const Iovec,count:c_int)->isize {
            ret(point($nr,fd as usize,iov as usize,checks::count_word(count) as usize,0,0,0))
        }
    )*};
}
simple_vec! {readv=19;writev=20;}

// The library's own stream access is never a cancellation point.
#[cfg(not(test))]
core::arch::global_asm!(".hidden __velc_readv_plain, __velc_writev_plain");
#[cfg(not(test))]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_readv_plain(fd: c_int, iov: *const Iovec, count: c_int) -> isize {
    ret(raw(
        19,
        fd as usize,
        iov as usize,
        checks::count_word(count) as usize,
        0,
        0,
        0,
    ))
}
#[cfg(not(test))]
#[unsafe(no_mangle)]
pub(super) unsafe extern "C" fn __velc_writev_plain(
    fd: c_int,
    iov: *const Iovec,
    count: c_int,
) -> isize {
    ret(raw(
        20,
        fd as usize,
        iov as usize,
        checks::count_word(count) as usize,
        0,
        0,
        0,
    ))
}

/// # Safety
/// iov is a valid array of native vectors referencing writable buffers.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn preadv(fd: c_int, iov: *const Iovec, count: c_int, offset: i64) -> isize {
    ret(positional(295, fd, iov, count, offset, 0))
}
/// # Safety
/// iov is a valid array of native vectors referencing readable buffers.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pwritev(fd: c_int, iov: *const Iovec, count: c_int, offset: i64) -> isize {
    let offset = checks::positional_write(offset);
    let r = positional(328, fd, iov, count, offset, checks::RWF_NOAPPEND);
    if !checks::retry_old(r) {
        return ret(r);
    }
    let fl = ret(raw(72, fd as usize, 3, 0, 0, 0, 0));
    if let Some(error) = checks::legacy_write_error(fl) {
        return errno(error);
    }
    ret(positional(296, fd, iov, count, offset, 0))
}

/// # Safety
/// iov is a valid array of native vectors referencing writable buffers.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn preadv2(
    fd: c_int,
    iov: *const Iovec,
    count: c_int,
    offset: i64,
    flags: c_int,
) -> isize {
    match checks::dispatch2(offset, flags) {
        Dispatch::Sequential => unsafe { readv(fd, iov, count) },
        Dispatch::Position => unsafe { preadv(fd, iov, count, offset) },
        Dispatch::Flagged => ret(positional(327, fd, iov, count, offset, flags)),
    }
}
/// # Safety
/// iov is a valid array of native vectors referencing readable buffers.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pwritev2(
    fd: c_int,
    iov: *const Iovec,
    count: c_int,
    offset: i64,
    flags: c_int,
) -> isize {
    match checks::dispatch2(offset, flags) {
        Dispatch::Sequential => unsafe { writev(fd, iov, count) },
        // unlike pwritev, Linux pwritev2 flags=0 honors descriptor O_APPEND.
        Dispatch::Position => ret(positional(296, fd, iov, count, offset, 0)),
        Dispatch::Flagged => ret(positional(328, fd, iov, count, offset, flags)),
    }
}

/// # Safety
/// Every nonnull fd-set pointer names caller-owned native bit storage for n
/// descriptors. tv is null or readable; it is not modified by this wrapper.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn select(
    n: c_int,
    r: *mut FdSet,
    w: *mut FdSet,
    e: *mut FdSet,
    tv: *mut Timeval,
) -> c_int {
    let mut scratch = if tv.is_null() {
        None
    } else {
        let (s, u) = unsafe { ((*tv).sec, (*tv).usec) };
        let Some(norm) = checks::normalize_select(s, u) else {
            return errno(checks::EINVAL) as c_int;
        };
        Some(norm)
    };
    let p = scratch.as_mut().map_or(ptr::null_mut(), ptr::from_mut);
    ret(point(
        23,
        checks::count_word(n) as usize,
        r as usize,
        w as usize,
        e as usize,
        p as usize,
        0,
    )) as c_int
}

/// # Safety
/// Every nonnull fd-set pointer names caller-owned native bit storage for n
/// descriptors. ts and mask are null or readable native objects.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pselect(
    n: c_int,
    r: *mut FdSet,
    w: *mut FdSet,
    e: *mut FdSet,
    ts: *const Timespec,
    mask: *const SignalSet,
) -> c_int {
    let mut scratch = if ts.is_null() {
        None
    } else {
        Some(checks::copy_timespec(unsafe { &*ts }))
    };
    let p = scratch.as_mut().map_or(ptr::null_mut(), ptr::from_mut);
    let pack = checks::kernel_mask(mask as usize);
    ret(point(
        270,
        checks::count_word(n) as usize,
        r as usize,
        w as usize,
        e as usize,
        p as usize,
        &raw const pack as usize,
    )) as c_int
}

/// # Safety
/// fds points to n native readable/writable records, or is null with n=0.
/// ts and mask are null or readable native objects.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn ppoll(
    fds: *mut PollFd,
    n: usize,
    ts: *const Timespec,
    mask: *const SignalSet,
) -> c_int {
    let mut scratch = if ts.is_null() {
        None
    } else {
        Some(checks::copy_timespec(unsafe { &*ts }))
    };
    let p = scratch.as_mut().map_or(ptr::null_mut(), ptr::from_mut);
    let pack = checks::kernel_mask(mask as usize);
    ret(point(
        271,
        fds as usize,
        n,
        p as usize,
        pack.pointer,
        pack.size,
        0,
    )) as c_int
}
