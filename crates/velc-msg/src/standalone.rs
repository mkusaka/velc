#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::{Room, at, at_mut, bytes};
use core::ffi::c_void;
use vstd::prelude::*;
verus! {
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Message {
    name: *mut u8,
    namelen: u32,
    iov: *mut u8,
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
}
const _: () = assert!(
    size_of::<Message>() == 56
        && size_of::<Batch>() == 64
        && core::mem::offset_of!(Message, control) == 32
);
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

/// A copy of the control messages, aligned as the kernel wants them.
#[repr(align(8))]
struct Control([u8;CAP]);

/// Clears the padding of each header. The kernel takes the length as 64 bits,
/// and the C structure has 32 and padding.
#[inline(always)]
fn clear(c:&mut [u8;CAP],n:usize)
    requires n<=CAP,
{
    let mut p=0;
    while p+16<=n
        invariant p<=n<=CAP,
        decreases n-p
    {
        let len=u32::from_le_bytes([*at(c,p),*at(c,p+1),*at(c,p+2),*at(c,p+3)]) as usize;
        *at_mut(c,p+4)=0;
        *at_mut(c,p+5)=0;
        *at_mut(c,p+6)=0;
        *at_mut(c,p+7)=0;
        let Some(next)=step(p,len,n) else {break;};
        p=next;
    }
}

/// `sendmsg` for one element, whose `len` it sets unless it fails. vstd cannot split the
/// right to an element, which need not have a value yet, into its fields, so nothing is
/// known about the array afterwards.
///
/// # Safety
/// The element satisfies the contract of `sendmmsg`.
#[verifier::external_body]
#[inline(always)]
unsafe fn send_one(all:&mut Room<'_,Batch>,i:usize,fd:i32,flags:i32)->isize
    requires i<old(all).all().len(),
    ensures final(all).all().len()==old(all).all().len(), final(all).start()==old(all).start(),
{
    let p=all.spot(i);
    // SAFETY: an element of the array, and the contract.
    unsafe {
        let r=sendmsg(fd,&raw const (*p).header,flags);
        if r>=0 {(&raw mut (*p).len).write(r as u32);}
        r
    }
}
/// How many elements were sent, or -1 if not even the first was.
///
/// # Safety
/// As for `send_one`, for each element.
#[inline(always)]
unsafe fn send_all(all:Room<'_,Batch>,fd:i32,flags:i32)->(r:i32)
    requires all.all().len()<=1024,
    ensures -1<=r<=all.all().len(),
{
    let mut room=all;
    let n=room.len();
    let mut i=0;
    while i<n
        invariant i<=n<=1024,n==all.all().len(),n==room.all().len(),
        decreases n-i
    {
        if unsafe {send_one(&mut room,i,fd,flags)}<0 {
            return if i==0 {-1} else {i as i32};
        }
        i+=1;
    }
    i as i32
}
/// Clears the padding of one header.
#[verifier::external_body]
#[inline(always)]
fn clear_pads(all:&mut Room<'_,Batch>,i:usize)
    requires i<old(all).all().len(),
    ensures final(all).all().len()==old(all).all().len(),
{
    let p=all.spot(i);
    // SAFETY: an element of the array.
    unsafe {
        (&raw mut (*p).header.pad1).write(0);
        (&raw mut (*p).header.pad2).write(0);
    }
}
#[inline(always)]
fn clear_all(mut all:Room<'_,Batch>) {
    let n=all.len();
    let mut i=0;
    while i<n
        invariant i<=n,n==all.all().len(),
        decreases n-i
    {
        clear_pads(&mut all,i);
        i+=1;
    }
}
}
/// Every operation of this component is a cancellation point.
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize) -> isize {
    // SAFETY: the public entries receive native message structures.
    let r = unsafe { __velc_syscall_cp(n, a, b, c, d, e, 0) };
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
        // SAFETY: the contract.
        Room::over(&mut c.0).copy(unsafe { bytes(h.control, n) });
        clear(&mut c.0, n);
        h.control = c.0.as_mut_ptr();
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
    // SAFETY: the contract.
    unsafe { send_all(Room::new(msg, cap_batch(n) as usize), fd, flags as i32) }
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
    // SAFETY: the contract.
    clear_all(unsafe { Room::new(msg, n as usize) });
    raw(
        299,
        fd as usize,
        msg as usize,
        n as usize,
        flags as usize,
        timeout as usize,
    ) as i32
}

#[path = "../../velc-caller/src/lib.rs"]
mod caller;
