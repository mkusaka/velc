#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{ffi::c_void, ptr};
use vstd::prelude::*;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Message {
    name: *mut c_void,
    namelen: u32,
    iov: *mut c_void,
    iovlen: i32,
    pad1: u32,
    control: *mut u8,
    controllen: u32,
    pad2: u32,
    flags: i32,
}
#[repr(C)]
pub struct Batch {
    header: Message,
    len: u32,
}
#[repr(align(8))]
struct Control([u8; CAP]);
const _: () = assert!(
    size_of::<Message>() == 56
        && size_of::<Batch>() == 64
        && core::mem::offset_of!(Message, control) == 32
);
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
verus! {
const CAP:usize=1056;
#[allow(clippy::manual_div_ceil)]
fn step(pos:usize,len:usize,cap:usize)->(r:Option<usize>)
    requires pos<=cap<=CAP,
    ensures match r {
        Some(v)=>len>=16 && v as int==pos as int+((len as int+7)/8)*8 && pos<v && v as int+16<=cap,
        None=>true,
    },
{
    if len<16 || len>cap-pos {return None;}
    let n=((len+7)/8)*8;
    if n+16>cap-pos {None} else {Some(pos+n)}
}
fn cap_batch(n:u32)->(r:u32)
    ensures r<=1024, r==if n>1024 {1024u32}else{n},
{if n>1024 {1024}else{n}}
fn raw_error(r:usize)->(e:i32)
    ensures if r>=usize::MAX-4094 {1<=e<=4095 && r as int+e as int==usize::MAX as int+1}else{e==0},
{if r>=usize::MAX-4094{(usize::MAX-r+1) as i32}else{0}}
}
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> isize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")] asm!("syscall",inlateout("rax")n=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,in("r8")e,lateout("rcx")_,lateout("r11")_,options(nostack)); #[cfg(target_arch = "aarch64")] { r = crate::arch::syscall(crate::arch::Word::word(n), crate::arch::Word::word(a), crate::arch::Word::word(b), crate::arch::Word::word(c), crate::arch::Word::word(d), crate::arch::Word::word(e), 0) as _; }
    }
    let error = raw_error(r);
    if error == 0 { r as isize } else { errno(error) }
}
fn errno(e: i32) -> isize {
    unsafe { __errno_location().write(e) };
    -1
}
/// # Safety
/// Caller supplies a valid native msghdr and referenced storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sendmsg(fd: i32, msg: *const Message, flags: i32) -> isize {
    if msg.is_null() {
        return raw(46, fd as usize, 0, flags as usize, 0, 0);
    }
    let mut h = unsafe { msg.read() };
    h.pad1 = 0;
    h.pad2 = 0;
    let mut c = Control([0; CAP]);
    let n = h.controllen as usize;
    if n > CAP {
        return errno(12);
    }
    if n != 0 {
        if h.control.is_null() {
            return errno(14);
        }
        unsafe {
            ptr::copy_nonoverlapping(h.control, c.0.as_mut_ptr(), n);
        }
        h.control = c.0.as_mut_ptr();
        let mut p = 0;
        while p + 16 <= n {
            let q = unsafe { h.control.add(p) };
            let len = unsafe { q.cast::<u32>().read_unaligned() } as usize;
            unsafe { q.add(4).cast::<u32>().write_unaligned(0) };
            let Some(next) = step(p, len, n) else { break };
            p = next;
        }
    }
    raw(46, fd as usize, &raw const h as usize, flags as usize, 0, 0)
}
/// # Safety
/// Caller supplies a valid writable msghdr and destination storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recvmsg(fd: i32, msg: *mut Message, flags: i32) -> isize {
    if msg.is_null() {
        return raw(47, fd as usize, 0, flags as usize, 0, 0);
    }
    let mut h = unsafe { msg.read() };
    h.pad1 = 0;
    h.pad2 = 0;
    let r = raw(47, fd as usize, &raw mut h as usize, flags as usize, 0, 0);
    unsafe { msg.write(h) };
    r
}
/// # Safety
/// Batch and its referenced buffers satisfy sendmmsg's native contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sendmmsg(fd: i32, msg: *mut Batch, n: u32, flags: u32) -> i32 {
    let mut i = 0;
    while i < cap_batch(n) {
        let p = unsafe { msg.add(i as usize) };
        let r = unsafe { sendmsg(fd, &raw const (*p).header, flags as i32) };
        if r < 0 {
            return if i == 0 { -1 } else { i as i32 };
        }
        unsafe { (&raw mut (*p).len).write(r as u32) };
        i += 1;
    }
    i as i32
}
/// # Safety
/// Batch buffers and optional mutable native timespec are valid for recvmmsg.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn recvmmsg(
    fd: i32,
    msg: *mut Batch,
    n: u32,
    flags: u32,
    timeout: *mut c_void,
) -> i32 {
    for i in 0..n {
        let p = unsafe { msg.add(i as usize) };
        unsafe {
            (&raw mut (*p).header.pad1).write(0);
            (&raw mut (*p).header.pad2).write(0);
        }
    }
    raw(
        299,
        fd as usize,
        msg as usize,
        n as usize,
        flags as usize,
        timeout as usize,
    ) as i32
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
