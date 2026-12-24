use crate::checks;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_int, c_void};
unsafe extern "C" {
    pub(crate) fn __errno_location() -> *mut c_int;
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
pub(crate) fn errno(e: c_int) -> isize {
    unsafe { __errno_location().write(e) };
    -1
}
#[inline(always)]
fn ret(r: usize) -> isize {
    let e = checks::raw_errno(r);
    if e != 0 { errno(e) } else { r as isize }
}

#[repr(C)]
pub struct SockAddr {
    family: u16,
    data: [u8; 14],
}
pub type SockLen = u32;
const _: () = assert!(size_of::<SockAddr>() == 16 && align_of::<SockAddr>() == 2);
const _: () = assert!(size_of::<SockLen>() == 4);

#[inline(always)]
fn install_flags(fd: usize, flags: c_int) {
    if flags & checks::SOCK_CLOEXEC != 0 {
        let _ = raw(72, fd, 2, 1, 0, 0, 0);
    }
    if flags & checks::SOCK_NONBLOCK != 0 {
        let _ = raw(72, fd, 4, 0x800, 0, 0, 0);
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn socket(domain: c_int, kind: c_int, protocol: c_int) -> c_int {
    let mut r = raw(
        41,
        domain as usize,
        kind as usize,
        protocol as usize,
        0,
        0,
        0,
    );
    if checks::socket_fallback(r, kind) {
        r = raw(
            41,
            domain as usize,
            (kind & !checks::SOCK_FLAGS) as usize,
            protocol as usize,
            0,
            0,
            0,
        );
        if checks::raw_errno(r) == 0 {
            install_flags(r, kind);
        }
    }
    ret(r) as c_int
}

/// # Safety
/// pair points to two writable native ints.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn socketpair(
    domain: c_int,
    kind: c_int,
    protocol: c_int,
    pair: *mut c_int,
) -> c_int {
    let mut r = raw(
        53,
        domain as usize,
        kind as usize,
        protocol as usize,
        pair as usize,
        0,
        0,
    );
    let first = ret(r);
    if checks::socket_fallback(r, kind) {
        r = raw(
            53,
            domain as usize,
            (kind & !checks::SOCK_FLAGS) as usize,
            protocol as usize,
            pair as usize,
            0,
            0,
        );
        let result = ret(r);
        if result == 0 {
            unsafe {
                install_flags(pair.read() as usize, kind);
                install_flags(pair.add(1).read() as usize, kind);
            }
        }
        return result as c_int;
    }
    first as c_int
}

/// # Safety
/// addr/len obey accept(2), including null optional output and writable extent.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn accept4(
    fd: c_int,
    addr: *mut SockAddr,
    len: *mut SockLen,
    flags: c_int,
) -> c_int {
    if flags == 0 {
        return unsafe { accept(fd, addr, len) };
    }
    let r = point(
        288,
        fd as usize,
        addr as usize,
        len as usize,
        flags as usize,
        0,
        0,
    );
    let result = ret(r);
    if !checks::accept_fallback(r) {
        return result as c_int;
    }
    if !checks::only_flags(flags) {
        return errno(checks::EINVAL) as c_int;
    }
    let fd = unsafe { accept(fd, addr, len) };
    if fd >= 0 {
        install_flags(fd as usize, flags);
    }
    fd
}

macro_rules! pointer_sockets {
    ($($name:ident = $run:ident $nr:expr,$out:ty,($($arg:ident:$ty:ty),*),($a:expr,$b:expr,$c:expr,$d:expr,$e:expr,$f:expr);)*) => {$(
        /// # Safety
        /// Caller must provide native Linux socket structures and any
        /// required readable/writable buffers of the corresponding sizes.
        #[cfg_attr(not(test),unsafe(no_mangle))]
        pub unsafe extern "C" fn $name($($arg:$ty),*)->$out {
            ret($run($nr,$a as usize,$b as usize,$c as usize,$d as usize,$e as usize,$f as usize)) as $out
        }
    )*};
}
pointer_sockets! {
    connect = point 42,c_int,(fd:c_int,addr:*const SockAddr,len:SockLen),(fd,addr,len,0,0,0);
    bind = raw 49,c_int,(fd:c_int,addr:*const SockAddr,len:SockLen),(fd,addr,len,0,0,0);
    accept = point 43,c_int,(fd:c_int,addr:*mut SockAddr,len:*mut SockLen),(fd,addr,len,0,0,0);
    getsockname = raw 51,c_int,(fd:c_int,addr:*mut SockAddr,len:*mut SockLen),(fd,addr,len,0,0,0);
    getpeername = raw 52,c_int,(fd:c_int,addr:*mut SockAddr,len:*mut SockLen),(fd,addr,len,0,0,0);
    setsockopt = raw 54,c_int,(fd:c_int,level:c_int,name:c_int,val:*const c_void,len:SockLen),(fd,level,name,val,len,0);
    getsockopt = raw 55,c_int,(fd:c_int,level:c_int,name:c_int,val:*mut c_void,len:*mut SockLen),(fd,level,name,val,len,0);
    sendto = point 44,isize,(fd:c_int,buf:*const c_void,len:usize,flags:c_int,addr:*const SockAddr,alen:SockLen),(fd,buf,len,flags,addr,alen);
    recvfrom = point 45,isize,(fd:c_int,buf:*mut c_void,len:usize,flags:c_int,addr:*mut SockAddr,alen:*mut SockLen),(fd,buf,len,flags,addr,alen);
    send = point 44,isize,(fd:c_int,buf:*const c_void,len:usize,flags:c_int),(fd,buf,len,flags,0,0);
    recv = point 45,isize,(fd:c_int,buf:*mut c_void,len:usize,flags:c_int),(fd,buf,len,flags,0,0);
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn listen(fd: c_int, backlog: c_int) -> c_int {
    ret(raw(50, fd as usize, backlog as usize, 0, 0, 0, 0)) as c_int
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn shutdown(fd: c_int, how: c_int) -> c_int {
    ret(raw(48, fd as usize, how as usize, 0, 0, 0, 0)) as c_int
}
