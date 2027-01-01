#![no_std]
// `c_char` is signed on one of the two architectures only.
#![allow(clippy::unnecessary_cast)]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::arch::global_asm;
use core::ffi::c_char;
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::prelude::*;

#[repr(C)]
pub struct MqAttr {
    mq_flags: i64,
    mq_maxmsg: i64,
    mq_msgsize: i64,
    mq_curmsgs: i64,
    unused: [i64; 4],
}
#[repr(C)]
pub struct Timespec {
    sec: i64,
    nsec: i64,
}

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}

// The integer-only SysV variadic register prefix and target are identical.
// Unspecified extra registers for O_CREAT-clear are machine words only;
// open_args discards them without interpreting them as pointers.
#[cfg(target_arch = "x86_64")]
global_asm!(
    ".text",
    ".globl mq_open",
    ".type mq_open,@function",
    "mq_open:",
    "jmp __velc_mq_open_impl",
    ".size mq_open, .-mq_open",
    ".hidden __velc_mq_open_impl",
);
#[cfg(target_arch = "aarch64")]
global_asm!(
    ".text",
    ".globl mq_open",
    ".type mq_open,%function",
    "mq_open:",
    "b __velc_mq_open_impl",
    ".size mq_open, .-mq_open",
    ".hidden __velc_mq_open_impl",
);

verus! {
#[derive(Clone, Copy)]
enum Op { Open, Unlink, Close, Attr, Send, Receive }
fn number(op: Op) -> (r: u64)
    ensures r == match op { Op::Open=>240u64, Op::Unlink=>241u64, Op::Close=>3u64,
        Op::Attr=>245u64, Op::Send=>242u64, Op::Receive=>243u64 }
{ match op { Op::Open=>240, Op::Unlink=>241, Op::Close=>3, Op::Attr=>245,
    Op::Send=>242, Op::Receive=>243 } }
fn name_skip(first: u8) -> (r: usize)
    ensures r<=1, r==1 <==> first==47
{ if first==b'/' {1} else {0} }
fn word(n: i32) -> (r: u64)
    ensures r as int == if n>=0 {n as int} else {u64::MAX as int+n as int+1}
{ if n>=0 {n as u64} else {u64::MAX-((-1i64-n as i64) as u64)} }
fn open_args(name: u64, flags: i32, mode: u32, attr: u64) -> (r: [u64; 5])
    ensures r[0]==name, r[1] as int==(if flags>=0 {flags as int} else {u64::MAX as int+flags as int+1}), r[4]==0,
        r[2]==if (flags & 64)==0 {0u64} else {mode as u64},
        r[3]==if (flags & 64)==0 {0u64} else {attr}
{
    let f=word(flags);
    if flags & 64 == 0 {[name,f,0,0,0]} else {[name,f,mode as u64,attr,0]}
}
fn io_args(fd: i32, msg: u64, len: u64, prio: u64, at: u64) -> (r: [u64; 5])
    ensures r[0] as int==(if fd>=0 {fd as int} else {u64::MAX as int+fd as int+1}), r[1]==msg, r[2]==len, r[3]==prio, r[4]==at
{ [word(fd),msg,len,prio,at] }
fn error(w: u64) -> (e: i32)
    ensures e==if w>=u64::MAX-4094 {(u64::MAX as int-w as int+1) as i32} else {0i32}
{ if w>=u64::MAX-4094 {(u64::MAX-w+1) as i32} else {0} }
fn result(w: u64, unlink: bool) -> (r: (i64,i32))
    requires w<=i64::MAX as u64 || w>=u64::MAX-4094
    ensures if w<=i64::MAX as u64 { r==(w as i64,0i32) } else {
        r.0==-1 &&
        r.1 as int==if unlink && w==u64::MAX {13int} else {u64::MAX as int-w as int+1}
    }
{
    let e=error(w);
    if e==0 {(w as i64,0)} else {(-1,if unlink && e==1 {13} else {e})}
}
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn native_call(mut r: u64, p0: u64, p1: u64, p2: u64, p3: u64, p4: u64) -> u64 {
    unsafe {
        asm!("syscall",inlateout("rax")r,in("rdi")p0,in("rsi")p1,in("rdx")p2,
             in("r10")p3,in("r8")p4,lateout("rcx")_,lateout("r11")_,options(nostack));
    }
    r
}

#[inline]
fn call(op: Op, a: [u64; 5]) -> i64 {
    let [p0, p1, p2, p3, p4] = a;
    let mut r = number(op);
    if matches!(op, Op::Send | Op::Receive) {
        let [a, b, c, d, e] = a.map(|w| w as usize);
        // SAFETY: the caller owns the message, priority and deadline.
        r = unsafe { velc_thread::cancel::syscall_cp(r as usize, a, b, c, d, e, 0) } as u64;
    } else {
        unsafe {
            #[cfg(target_arch = "x86_64")]
            {
                r = native_call(r, p0, p1, p2, p3, p4);
            }
            #[cfg(target_arch = "aarch64")]
            {
                r = crate::arch::syscall(
                    crate::arch::Word::word(r),
                    crate::arch::Word::word(p0),
                    crate::arch::Word::word(p1),
                    crate::arch::Word::word(p2),
                    crate::arch::Word::word(p3),
                    crate::arch::Word::word(p4),
                    0,
                ) as _;
            }
        }
    }
    let (val, e) = result(r, matches!(op, Op::Unlink));
    if e != 0 {
        unsafe { __errno_location().write(e) };
    }
    val
}
/// # Safety
/// C name must be readable and NUL terminated. With O_CREAT, optional attr
/// must refer to a readable Linux x86-64 mq_attr and mode is native mode_t.
#[doc(hidden)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_mq_open_impl(
    name: *const c_char,
    flags: i32,
    mode: u32,
    attr: u64,
) -> i32 {
    let name = unsafe { name.add(name_skip(name.read() as u8)) };
    call(Op::Open, open_args(name as u64, flags, mode, attr)) as i32
}
/// # Safety
/// Name must be readable, NUL terminated, and authorized for unlink.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mq_unlink(name: *const c_char) -> i32 {
    let name = unsafe { name.add(name_skip(name.read() as u8)) };
    call(Op::Unlink, [name as u64, 0, 0, 0, 0]) as i32
}
#[unsafe(no_mangle)]
pub extern "C" fn mq_close(fd: i32) -> i32 {
    call(Op::Close, [word(fd), 0, 0, 0, 0]) as i32
}
/// # Safety
/// Nonnull attrs must be accessible according to direction and not alias.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mq_setattr(fd: i32, new: *const MqAttr, old: *mut MqAttr) -> i32 {
    call(Op::Attr, [word(fd), new as u64, old as u64, 0, 0]) as i32
}
/// # Safety
/// Nonnull attr must be valid for writing a native mq_attr.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mq_getattr(fd: i32, old: *mut MqAttr) -> i32 {
    unsafe { mq_setattr(fd, core::ptr::null(), old) }
}
/// # Safety
/// The kernel reads len message bytes and the optional timespec.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mq_timedsend(
    fd: i32,
    msg: *const c_char,
    len: usize,
    prio: u32,
    at: *const Timespec,
) -> i32 {
    call(
        Op::Send,
        io_args(fd, msg as u64, len as u64, prio as u64, at as u64),
    ) as i32
}
/// # Safety
/// The kernel reads len message bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mq_send(fd: i32, msg: *const c_char, len: usize, prio: u32) -> i32 {
    unsafe { mq_timedsend(fd, msg, len, prio, core::ptr::null()) }
}
/// # Safety
/// The kernel may write len bytes and optional priority; optional timeout
/// must be readable and all supplied objects must obey the C restrict rules.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mq_timedreceive(
    fd: i32,
    msg: *mut c_char,
    len: usize,
    prio: *mut u32,
    at: *const Timespec,
) -> isize {
    call(
        Op::Receive,
        io_args(fd, msg as u64, len as u64, prio as u64, at as u64),
    ) as isize
}
/// # Safety
/// The kernel may write len message bytes and optional priority.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mq_receive(
    fd: i32,
    msg: *mut c_char,
    len: usize,
    prio: *mut u32,
) -> isize {
    unsafe { mq_timedreceive(fd, msg, len, prio, core::ptr::null()) }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/posixmq.rs"]
mod bounded;
