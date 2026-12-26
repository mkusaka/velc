#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{ffi::c_void, ptr};
use vstd::prelude::*;

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
    fn read(fd: i32, p: *mut c_void, n: usize) -> isize;
    fn write(fd: i32, p: *const c_void, n: usize) -> isize;
}

verus! {
#[inline(always)]
fn decode(result:usize)->(pair:(i32,i32))
    ensures if result>=usize::MAX-4094
      {pair.0 == -1 && 1<=pair.1<=4095 && result as int+pair.1 as int==usize::MAX as int+1}
      else {pair.0==result as i32 && pair.1==0},
{
    if result>=usize::MAX-4094 {(-1,(usize::MAX-result+1) as i32)} else {(result as i32,0)}
}

#[inline(always)]
fn legacy(result:usize, allowed:bool)->(retry:bool)
    ensures retry==(allowed && result as int == usize::MAX as int+1-38),
{allowed && result==usize::MAX-37}

#[inline(always)]
fn valid_size(size:i32)->(ok:bool) ensures ok==(size>=1) {size>0}

#[inline(always)]
fn word_status(bytes:isize)->(r:i32) ensures r==(if bytes==8 {0i32}else{-1i32}) {if bytes==8 {0}else{-1}}

#[inline(always)]
fn ctl_id(kind:u8)->(n:usize)
    requires 0<=kind<=2,
    ensures n==(if kind==0 {283usize}else if kind==1 {286usize}else{287usize})
{if kind==0 {283}else if kind==1 {286}else{287}}
fn signed_word(fd:i32)->(w:usize)
    ensures w as int==if fd>=0 {fd as int}else{usize::MAX as int+fd as int+1}
{ if fd>=0 {fd as usize} else {usize::MAX-((-1i64-fd as i64) as usize)} }

fn fd_signal_args(fd:i32,signal_set:usize,flags:i32,modern:bool)->(r:[usize;6])
    ensures r[0] as int==if fd>=0 {fd as int}else{usize::MAX as int+fd as int+1},
        r[1]==signal_set,r[2]==8,r[4]==0,r[5]==0,
        r[3] as int==if !modern{0int}else if flags>=0 {flags as int}
                      else {usize::MAX as int+flags as int+1}
{[signed_word(fd),signal_set,8,if modern{signed_word(flags)}else{0},0,0]}

fn fd_signal_options(result:usize,flags:i32)->(r:(bool,bool))
    ensures
        r.0 <==> result<usize::MAX-4094 && (flags&0o2000000)!=0,
        r.1 <==> result<usize::MAX-4094 && (flags&0o4000)!=0
{
    let (_,e)=decode(result);
    (e==0 && (flags&0o2000000)!=0,e==0 && (flags&0o4000)!=0)
}

}

/// AArch64 has only the newer calls, so there is nothing to try again.
const OLDER: bool = cfg!(target_arch = "x86_64");

#[inline(always)]
fn publish(r: usize) -> i32 {
    let (v, e) = decode(r);
    if e != 0 {
        unsafe { __errno_location().write(e) }
    };
    v
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, args: [usize; 6]) -> usize {
    let [a, b, c, d, e, f] = args;
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}
#[inline(always)]
fn syscall(n: usize, args: [usize; 6]) -> usize {
    let ret;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")n=>ret,in("rdi")args[0],in("rsi")args[1],
        in("rdx")args[2],in("r10")args[3],in("r8")args[4],in("r9")args[5],
        lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            ret = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(args[0]),
                crate::arch::Word::word(args[1]),
                crate::arch::Word::word(args[2]),
                crate::arch::Word::word(args[3]),
                crate::arch::Word::word(args[4]),
                crate::arch::Word::word(args[5]),
            ) as _;
        }
    }
    ret
}
#[unsafe(no_mangle)]
pub extern "C" fn epoll_create(n: i32) -> i32 {
    if valid_size(n) {
        epoll_create1(0)
    } else {
        publish((-22isize) as usize)
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn epoll_create1(flags: i32) -> i32 {
    let r = syscall(291, [flags as usize, 0, 0, 0, 0, 0]);
    publish(if OLDER && legacy(r, flags == 0) {
        syscall(213, [1, 0, 0, 0, 0, 0])
    } else {
        r
    })
}
/// # Safety
/// ev must satisfy the kernel's epoll_ctl contract for op, including packed x86-64 layout.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn epoll_ctl(fd: i32, op: i32, watch: i32, ev: *mut c_void) -> i32 {
    publish(syscall(
        233,
        [fd as usize, op as usize, watch as usize, ev as usize, 0, 0],
    ))
}
/// # Safety
/// The event array is writable for maxevents entries; mask is null or a readable native signal set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn epoll_pwait(
    fd: i32,
    ev: *mut c_void,
    maxevents: i32,
    timeout: i32,
    mask: *const c_void,
) -> i32 {
    let mut args = [
        fd as usize,
        ev as usize,
        maxevents as usize,
        timeout as usize,
        mask as usize,
        8,
    ];
    let mut r = point(281, args);
    if OLDER && legacy(r, mask.is_null()) {
        args[4] = 0;
        args[5] = 0;
        r = point(232, args);
    }
    publish(r)
}
/// # Safety
/// The kernel may write as many as maxevents packed events at ev.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn epoll_wait(fd: i32, ev: *mut c_void, maxevents: i32, timeout: i32) -> i32 {
    unsafe { epoll_pwait(fd, ev, maxevents, timeout, ptr::null()) }
}
#[unsafe(no_mangle)]
pub extern "C" fn eventfd(init: u32, flags: i32) -> i32 {
    let args = [init as usize, flags as usize, 0, 0, 0, 0];
    let r = syscall(290, args);
    publish(if OLDER && legacy(r, flags == 0) {
        syscall(284, [init as usize, 0, 0, 0, 0, 0])
    } else {
        r
    })
}
/// # Safety
/// out points to one writable native eventfd_t.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eventfd_read(fd: i32, out: *mut u64) -> i32 {
    word_status(unsafe { read(fd, out.cast(), 8) })
}
#[unsafe(no_mangle)]
pub extern "C" fn eventfd_write(fd: i32, value: u64) -> i32 {
    word_status(unsafe { write(fd, (&raw const value).cast(), 8) })
}
#[unsafe(no_mangle)]
pub extern "C" fn timerfd_create(clock: i32, flags: i32) -> i32 {
    publish(syscall(
        ctl_id(0),
        [clock as usize, flags as usize, 0, 0, 0, 0],
    ))
}
/// # Safety
/// new points to readable itimerspec, old is null or writable for one itimerspec.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn timerfd_settime(
    fd: i32,
    flags: i32,
    new: *const c_void,
    old: *mut c_void,
) -> i32 {
    publish(syscall(
        ctl_id(1),
        [
            fd as usize,
            flags as usize,
            new as usize,
            old as usize,
            0,
            0,
        ],
    ))
}
/// # Safety
/// out points to writable itimerspec storage for a complete result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn timerfd_gettime(fd: i32, out: *mut c_void) -> i32 {
    publish(syscall(ctl_id(2), [fd as usize, out as usize, 0, 0, 0, 0]))
}

/// # Safety
/// mask must reference a readable native signal set. The caller controls
/// the mask and owns the descriptor if updating it. SIGKILL/SIGSTOP
/// behavior and delivery are left to the kernel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn signalfd(fd: i32, mask: *const c_void, flags: i32) -> i32 {
    let initial = syscall(
        289,
        fd_signal_args(fd, mask.expose_provenance(), flags, true),
    );
    if !OLDER || !legacy(initial, true) {
        return publish(initial);
    }
    let old = syscall(
        282,
        fd_signal_args(fd, mask.expose_provenance(), flags, false),
    );
    let (close_exec, nonblock) = fd_signal_options(old, flags);
    // The pinned old-kernel compatibility path applies best-effort fcntl
    // after opening/updating the fd, not atomically with descriptor creation.
    if close_exec {
        let _ = syscall(72, [old, 2, 1, 0, 0, 0]);
    }
    if nonblock {
        let _ = syscall(72, [old, 4, 0o4000, 0, 0, 0]);
    }
    publish(old)
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/event.rs"]
mod bounded;
