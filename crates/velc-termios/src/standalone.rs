#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::unnecessary_cast)] // `c_char` has a sign on x86-64 only.
use caller::Room;
#[cfg(verus_keep_ghost)]
use caller::layouts;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::c_char,
    mem::{offset_of, size_of},
    ptr,
};
use errno::errno;
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::caller;
use velc_base::errno;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write, ptr_ref},
};

verus! {
#[repr(C)]
pub struct Termios {
    input: u32,
    output: u32,
    control: u32,
    local: u32,
    line: u8,
    chars: [u8; 32],
    ispeed: u32,
    ospeed: u32,
}
}
#[repr(C)]
pub struct Winsize {
    row: u16,
    column: u16,
    x: u16,
    y: u16,
}
const _: () = assert!(
    size_of::<Termios>() == 60
        && offset_of!(Termios, input) == 0
        && offset_of!(Termios, output) == 4
        && offset_of!(Termios, control) == 8
        && offset_of!(Termios, local) == 12
        && offset_of!(Termios, chars) == 17
        && offset_of!(Termios, ispeed) == 52
        && size_of::<Winsize>() == 8
);
const _: () = {
    assert!(size_of::<Tracked<&PointsTo<u32>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<[u32; 4]>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<[u8; 2]>>>() == 0);
};
unsafe extern "C" {
    #[link_name = "open"]
    fn open_point(path: *const c_char, flags: i32, ...) -> i32;
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
    fn fork() -> i32;
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}
global_asm!(
    ".hidden __ptsname_r",
    ".weak ptsname_r",
    ".set ptsname_r,__ptsname_r"
);

verus! {
fn errno_from(raw:usize)->(e:i32)
 ensures if raw>=usize::MAX-4094 {1<=e<=4095 && raw as int+e as int==usize::MAX as int+1}else{e==0}
{if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32}else{0}}
fn speed_get(c:u32,input:bool)->(s:u32)
 ensures s == if input {(c>>16)&0x100f}else{c&0x100f}
{if input {(c>>16)&0x100f}else{c&0x100f}}
fn patch(old:u32,mask:u32,value:u32)->(r:u32)
 ensures r&mask==value&mask,r&!mask==old&!mask
{
 let r=(old&!mask)|(value&mask);
 assert(((old&!mask)|(value&mask))&mask==value&mask) by(bit_vector);
 assert(((old&!mask)|(value&mask))&!mask==old&!mask) by(bit_vector);
 r
}
fn speed_set(c:u32,spd:u32,mode:u8)->(r:Option<u32>)
 requires mode<=2
 ensures r.is_some()==(spd&!0x100fu32==0),
 r.is_some() ==> (
   if mode==0 {r.unwrap()&0x100f==spd&0x100f && r.unwrap()&!0x100fu32==c&!0x100fu32}
   else if mode==1 {r.unwrap()&0x100f0000==(spd<<16)&0x100f0000 && r.unwrap()&!0x100f0000u32==c&!0x100f0000u32}
   else {r.unwrap()&0x100f0000==0 && r.unwrap()&0x100f==spd&0x100f && r.unwrap()&!0x100f100fu32==c&!0x100f100fu32})
{
 if spd&!0x100fu32!=0 {return None;}
 if mode==0 {return Some(patch(c,0x100f,spd));}
 if mode==1 {return Some(patch(c,0x100f0000,spd<<16));}
 let x=patch(c,0x100f100f,spd);
 assert(0x100fu32&0x100f100f==0x100f) by(bit_vector);
 assert(0x100f0000u32&0x100f100f==0x100f0000) by(bit_vector);
 assert(x&0x100f==spd&0x100f && x&0x100f0000==0) by(bit_vector)
   requires x&0x100f100f==spd&0x100f100f, spd&!0x100fu32==0;
 Some(x)
}
fn raw_flags(i:u32,o:u32,c:u32,l:u32)->(r:(u32,u32,u32,u32))
 ensures r.0==i & !0x5ebu32, r.1==o & !1u32,
 r.2==(c&!0x130u32)|0x30, r.3==l&!0x804bu32
{(i & !0x5eb, o & !1,(c&!0x130)|0x30,l&!0x804b)}
#[allow(clippy::manual_range_contains)]
fn attr_req(action:i32)->(r:Option<usize>)
 ensures r.is_some()==(0<=action<=2),
 r.is_some() ==> r.unwrap() as int==0x5402+action as int
{if action<0 || action>2 {None}else{Some(0x5402+action as usize)}}
fn pty_open_error(e:i32)->(r:i32)
 ensures r==if e==28 {11i32}else{e}
{if e==28 {11}else{e}}
fn digit(n:u32)->(r:(u32,u8))
 ensures r.0==n/10,r.1 as int==48+(n%10) as int,48<=r.1<=57
{(n/10,48+(n%10) as u8)}
fn name_copy(cap:usize,len:usize)->(r:(usize,i32))
 ensures if cap==0 {r==(0usize,34i32)}
 else {r.0 as int==if len<cap {len as int}else{cap as int-1}
 && r.1==if len<cap {0i32}else{34i32}}
{if cap==0 {(0,34)}else if len<cap {(len,0)}else{(cap-1,34)}}
#[allow(clippy::manual_range_contains)]
fn child_message(n:usize,msg:i32)->(e:i32)
 ensures e==if n==0 {0i32}else if n==4 && 1<=msg<=4095 {msg}else{5i32}
{if n==0 {0}else if n==4 && msg>=1 && msg<=4095 {msg}else{5}}
}
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")n=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,
 lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                0,
                0,
            ) as _;
        }
    }
    r
}
fn ioc(fd: i32, req: usize, arg: usize) -> usize {
    raw(16, fd as usize, req, arg, 0)
}
fn fail(e: i32) -> i32 {
    errno::set_errno(e);
    -1
}
fn ret(r: usize) -> i32 {
    let e = errno_from(r);
    if e != 0 { fail(e) } else { r as i32 }
}
fn close(fd: i32) {
    let _ = raw(3, fd as usize, 0, 0, 0);
}
fn open(p: *const c_char, flags: i32) -> usize {
    raw(257, (-100isize) as usize, p as usize, flags as usize, 0)
}
verus! {
/// # Safety
/// Only the control word needs to be initialized and readable.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfgetispeed(p: *const Termios, Tracked(c): Tracked<&PointsTo<u32>>) -> (r: u32)
    requires p@.addr + 8 <= usize::MAX, c.is_init(), c.ptr() == p.with_addr((p@.addr + 8) as usize) as *mut u32,
    ensures r == (c.value() >> 16) & 0x100f,
{
    speed_get(*ptr_ref(p.with_addr(p.addr() + 8) as *const u32, Tracked(c)), true)
}

/// # Safety
/// Only the control word needs to be initialized and readable.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfgetospeed(p: *const Termios, Tracked(c): Tracked<&PointsTo<u32>>) -> (r: u32)
    requires p@.addr + 8 <= usize::MAX, c.is_init(), c.ptr() == p.with_addr((p@.addr + 8) as usize) as *mut u32,
    ensures r == c.value() & 0x100f,
{
    speed_get(*ptr_ref(p.with_addr(p.addr() + 8) as *const u32, Tracked(c)), false)
}
}
unsafe fn set_speed(p: *mut Termios, s: u32, mode: u8) -> i32 {
    let c = unsafe { &raw mut (*p).control };
    let Some(next) = speed_set(unsafe { c.read() }, s, mode) else {
        return fail(22);
    };
    unsafe { c.write(next) };
    0
}
/// # Safety
/// Pointer must name a live writable termios control field.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfsetispeed(p: *mut Termios, s: u32) -> i32 {
    unsafe { set_speed(p, s, 1) }
}
/// # Safety
/// Pointer must name a live writable termios control field.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfsetospeed(p: *mut Termios, s: u32) -> i32 {
    unsafe { set_speed(p, s, 0) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer denotes a writable initialized termios control field.
pub unsafe extern "C" fn cfsetspeed(p: *mut Termios, s: u32) -> i32 {
    unsafe { set_speed(p, s, 2) }
}
verus! {
/// # Safety
/// The caller lends the four initialized flags and two writable bytes at VTIME and VMIN.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cfmakeraw(p: *mut Termios,
    Tracked(flags): Tracked<&mut PointsTo<[u32; 4]>>, Tracked(cc): Tracked<&mut PointsTo<[u8; 2]>>,
)
    requires old(flags).ptr() == p as *mut [u32; 4], old(flags).is_init(), p@.addr + 22 <= usize::MAX,
        old(cc).ptr() == p.with_addr((p@.addr + 22) as usize) as *mut [u8; 2],
    ensures final(flags).ptr() == old(flags).ptr(), final(flags).is_init(),
        final(cc).ptr() == old(cc).ptr(), final(cc).is_init(),
        final(cc).value()[0] == 0, final(cc).value()[1] == 1,
        final(flags).value()[0] == old(flags).value()[0] & !0x5ebu32,
        final(flags).value()[1] == old(flags).value()[1] & !1u32,
        final(flags).value()[2] == (old(flags).value()[2] & !0x130u32) | 0x30,
        final(flags).value()[3] == old(flags).value()[3] & !0x804bu32,
{
    let f = *ptr_ref(p as *const [u32; 4], Tracked(&*flags));
    let (i, o, c, l) = raw_flags(f[0], f[1], f[2], f[3]);
    ptr_mut_write(p as *mut [u32; 4], Tracked(flags), [i, o, c, l]);
    ptr_mut_write(p.with_addr(p.addr() + 22) as *mut [u8; 2], Tracked(cc), [0, 1]);
}
}
macro_rules! ioctl_ptr {
 ($name:ident,$direction:ident,$ty:ty,$opcode:literal)=>{
 #[unsafe(no_mangle)]
 #[doc="# Safety\nPointer is a valid native ioctl input or output of the indicated type."]
 pub unsafe extern "C" fn $name(fd:i32,p:*$direction $ty)->i32 {ret(ioc(fd,$opcode,p as usize))}
 };
}
ioctl_ptr!(tcgetattr, mut, Termios, 0x5401);
ioctl_ptr!(tcgetwinsize, mut, Winsize, 0x5413);
ioctl_ptr!(tcsetwinsize, const, Winsize, 0x5414);
#[unsafe(no_mangle)]
/// # Safety
/// Pointer denotes a readable native termios input prefix.
pub unsafe extern "C" fn tcsetattr(fd: i32, action: i32, p: *const Termios) -> i32 {
    let Some(op) = attr_req(action) else {
        return fail(22);
    };
    ret(ioc(fd, op, p as usize))
}
#[unsafe(no_mangle)]
pub extern "C" fn tcsendbreak(fd: i32, _duration: i32) -> i32 {
    ret(ioc(fd, 0x5409, 0))
}
#[unsafe(no_mangle)]
pub extern "C" fn tcdrain(fd: i32) -> i32 {
    ret(point(16, fd as usize, 0x5409, 1, 0, 0, 0))
}
#[unsafe(no_mangle)]
pub extern "C" fn tcflow(fd: i32, a: i32) -> i32 {
    ret(ioc(fd, 0x540a, a as usize))
}
#[unsafe(no_mangle)]
pub extern "C" fn tcflush(fd: i32, a: i32) -> i32 {
    ret(ioc(fd, 0x540b, a as usize))
}
verus! {
/// An ioctl that gives a number.
#[verifier::external_body]
fn get_ioc(fd: i32, op: usize) -> Result<i32, i32>
    requires op == 0x5429 || op == 0x540f || op == 0x8004_5430,
{
    let mut value = 0;
    let e = errno_from(ioc(fd, op, &raw mut value as usize));
    if e != 0 { Err(e) } else { Ok(value) }
}
}
#[unsafe(no_mangle)]
pub extern "C" fn tcgetsid(fd: i32) -> i32 {
    get_ioc(fd, 0x5429).unwrap_or_else(fail)
}
#[unsafe(no_mangle)]
pub extern "C" fn tcgetpgrp(fd: i32) -> i32 {
    get_ioc(fd, 0x540f).unwrap_or_else(fail)
}
#[unsafe(no_mangle)]
pub extern "C" fn tcsetpgrp(fd: i32, p: i32) -> i32 {
    ret(ioc(fd, 0x5410, &raw const p as usize))
}
#[unsafe(no_mangle)]
pub extern "C" fn posix_openpt(flags: i32) -> i32 {
    // A cancellation point, like the first open in openpty.
    // SAFETY: a constant path and no O_CREAT mode to read.
    let r = unsafe { open_point(c"/dev/ptmx".as_ptr(), flags) };
    if r < 0 {
        fail(pty_open_error(errno()))
    } else {
        r
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn grantpt(_fd: i32) -> i32 {
    // Linux devpts provides ownership/permission policy when allocates the PTY,
    // so musl LP64 intentionally does not perform a second user-space operation.
    0
}
#[unsafe(no_mangle)]
pub extern "C" fn unlockpt(fd: i32) -> i32 {
    let key = 0i32;
    ret(ioc(fd, 0x40045431, &raw const key as usize))
}
verus! {

spec fn power(i: int) -> int
    decreases i,
{
    if i <= 0 { 1 } else { 10 * power(i - 1) }
}

/// The number that these digits say.
spec fn decimal(digits: Seq<u8>) -> int
    decreases digits.len(),
{
    if digits.len() == 0 { 0 } else { 10 * decimal(digits.drop_last()) + digits.last() - 48 }
}

proof fn positive(i: int)
    ensures power(i) >= 1,
    decreases i,
{
    if i > 0 { positive(i - 1); }
}

proof fn one_more(d: u8, digits: Seq<u8>)
    ensures decimal(seq![d] + digits) == (d - 48) * power(digits.len() as int) + decimal(digits),
    decreases digits.len(),
{
    let all = seq![d] + digits;
    if digits.len() == 0 {
        assert(all.drop_last() =~= Seq::empty());
        reveal_with_fuel(decimal, 2);
    } else {
        assert(all.drop_last() =~= seq![d] + digits.drop_last());
        one_more(d, digits.drop_last());
        assert(10 * ((d - 48) * power(digits.len() - 1)) == (d - 48) * (10 * power(digits.len() - 1))) by (nonlinear_arith);
    }
}

/// The name of terminal `n`, a zero, and where the zero is.
fn name_bytes(n: u32) -> (r: ([u8; 20], usize))
    ensures 10 <= r.1 <= 19, r.0@[r.1 as int] == 0,
        r.0@.take(9) == seq![0x2fu8, 0x64, 0x65, 0x76, 0x2f, 0x70, 0x74, 0x73, 0x2f],
        forall|i: int| 9 <= i < r.1 ==> 48 <= #[trigger] r.0@[i] <= 57,
        decimal(r.0@.subrange(9, r.1 as int)) == n,
{
    let mut out = [
        b'/', b'd', b'e', b'v', b'/', b'p', b't', b's', b'/', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0u8,
    ];
    let ghost first = out@;
    let mut len = 10usize;
    let mut rest = n / 10;
    proof {
        reveal_with_fuel(power, 11);
        assert(power(9) == 1_000_000_000 && power(1) == 10) by (compute);
    }
    // The second condition always holds, and tells the compiler that `out` is long enough.
    while rest != 0 && len < 20
        invariant 10 <= len <= 19, rest < power(19 - len), n < (rest + 1) * power(len - 9), out@ == first,
        decreases rest,
    {
        reveal_with_fuel(power, 2);
        let ghost before = rest as int;
        rest /= 10;
        len += 1;
        proof {
            let p = power(len - 10);
            positive(len - 10);
            assert((before + 1) * p <= (rest + 1) * (10 * p)) by (nonlinear_arith)
                requires before + 1 <= 10 * (rest + 1), p >= 0;
        }
    }
    let mut left = n;
    let mut i = len;
    proof {
        assert(out@.subrange(len as int, len as int) =~= Seq::empty());
        assert(power(0) == 1) by (compute);
        assert(left * power(0) == left);
    }
    while i > 9
        invariant 9 <= i <= len <= 19, out@[len as int] == 0, out@.take(9) == first.take(9),
            forall|j: int| i <= j < len ==> 48 <= #[trigger] out@[j] <= 57,
            left < power(i - 9), n == left * power(len - i) + decimal(out@.subrange(i as int, len as int)),
        decreases i,
    {
        let (next, byte) = digit(left);
        let ghost behind = out@.subrange(i as int, len as int);
        i -= 1;
        out[i] = byte;
        proof {
            assert(out@.take(9) =~= first.take(9));
            assert(out@.subrange(i as int, len as int) =~= seq![byte] + behind);
            one_more(byte, behind);
            let p = power(len - i - 1);
            assert(left * p == next * (10 * p) + (byte - 48) * p) by (nonlinear_arith)
                requires left == 10 * next + (byte - 48);
        }
        left = next;
    }
    proof {
        assert(left == 0);
        assert(first.take(9) =~= seq![0x2fu8, 0x64, 0x65, 0x76, 0x2f, 0x70, 0x74, 0x73, 0x2f]);
    }
    (out, len)
}

/// The first `n` bytes.
#[verifier::external_body]
#[inline(always)]
fn front(name: &[u8; 20], n: usize) -> (r: &[u8])
    requires n <= 20,
    ensures r@ == name@.take(n as int),
{
    // SAFETY: the precondition.
    unsafe { core::slice::from_raw_parts(name.as_ptr(), n) }
}

/// # Safety
/// Non-null output is writable for the indicated byte capacity.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __ptsname_r(fd: i32, p: *mut c_char, cap: usize) -> i32
    requires p@.addr != 0 && cap <= 20 ==> p@.addr + cap <= usize::MAX,
        p@.addr != 0 && cap > 20 ==> p@.addr + 20 <= usize::MAX,
{
    let n = match get_ioc(fd, 0x80045430) {
        Ok(n) => n,
        Err(e) => return e,
    };
    let (name, len) = name_bytes(n as u32);
    let cap = if p.addr() == 0 { 0 } else { cap };
    let (n, e) = name_copy(cap, len);
    if cap != 0 {
        proof { layouts(); }
        // No more than the 20 bytes of a name are used.
        let mut room = unsafe { Room::new(p as *mut u8, n + 1) };
        room.copy(front(&name, n));
        room.set(n, 0);
    }
    e
}

/// Stores a whole name for `openpty`.
///
/// # Safety
/// `to` has 20 bytes that may be written.
unsafe fn give(to: *mut c_char, name: &[u8; 20], len: usize)
    requires to@.addr != 0, to@.addr + 20 <= usize::MAX, len < 20,
{
    proof { layouts(); }
    let mut room = unsafe { Room::new(to as *mut u8, 20) };
    room.copy(front(name, len + 1));
}

}
static mut PTY_NAME: [c_char; 22] = [0; 22];
#[unsafe(no_mangle)]
/// # Safety
/// Standard non-reentrant API; caller serializes use of returned static buffer.
pub unsafe extern "C" fn ptsname(fd: i32) -> *mut c_char {
    let p = (&raw mut PTY_NAME).cast();
    let e = unsafe { __ptsname_r(fd, p, 22) };
    if e != 0 {
        fail(e);
        ptr::null_mut()
    } else {
        p
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Descriptor outputs are writable. Non-null name has 20 bytes; settings are readable.
pub unsafe extern "C" fn openpty(
    pm: *mut i32,
    ps: *mut i32,
    name: *mut c_char,
    t: *const Termios,
    w: *const Winsize,
) -> i32 {
    // SAFETY: a constant path.
    let m = unsafe { open_point(c"/dev/ptmx".as_ptr(), 0x102) };
    if m < 0 {
        return -1;
    }
    if unlockpt(m) != 0 {
        let e = errno();
        close(m);
        return fail(e);
    }
    let n = match get_ioc(m, 0x80045430) {
        Ok(n) => n,
        Err(e) => {
            close(m);
            return fail(e);
        }
    };
    let (path, len) = name_bytes(n as u32);
    if !name.is_null() {
        // SAFETY: the 20 bytes of the caller.
        unsafe { give(name, &path, len) };
    }
    let s = ret(open(path.as_ptr().cast(), 0x102));
    if s < 0 {
        let e = errno();
        close(m);
        return fail(e);
    }
    if !t.is_null() {
        unsafe { tcsetattr(s, 0, t) };
    }
    if !w.is_null() {
        unsafe { tcsetwinsize(s, w) };
    }
    unsafe {
        pm.write(m);
        ps.write(s);
    }
    0
}
#[unsafe(no_mangle)]
pub extern "C" fn login_tty(fd: i32) -> i32 {
    let _ = raw(112, 0, 0, 0, 0); // A fresh child uses only its own session.
    if ret(ioc(fd, 0x540e, 0)) < 0 {
        return -1;
    }
    // Like musl, ignore a failure but leave its errno.
    for d in 0..3 {
        let _ = ret(raw(33, fd as usize, d, 0, 0));
    }
    if fd > 2 {
        close(fd);
    }
    0
}
fn mask(how: usize, value: *const u64, old: *mut u64) -> i32 {
    errno_from(raw(14, how, value as usize, old as usize, 8))
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller promises fork-safe process state; outputs and input records have openpty's C contract.
/// Child gets a private terminal; no guarantee of cancellation or fork-without-exec synchronization.
pub unsafe extern "C" fn forkpty(
    pm: *mut i32,
    name: *mut c_char,
    t: *const Termios,
    w: *const Winsize,
) -> i32 {
    let (mut m, mut s) = (0, 0);
    if unsafe { openpty(&raw mut m, &raw mut s, name, t, w) } != 0 {
        return -1;
    }
    let all = u64::MAX;
    let mut old = 0;
    let e = mask(0, &raw const all, &raw mut old);
    if e != 0 {
        close(m);
        close(s);
        return fail(e);
    }
    let mut f = [0i32; 2];
    let e = errno_from(raw(293, &raw mut f as usize, 0x80000, 0, 0));
    if e != 0 {
        close(m);
        close(s);
        let _ = mask(2, &raw const old, ptr::null_mut());
        return fail(e);
    }
    let mut failure = 0i32;
    let pid = unsafe { fork() };
    if pid == 0 {
        close(m);
        close(f[0]);
        if login_tty(s) != 0 {
            failure = errno();
            while errno_from(raw(1, f[1] as usize, &raw const failure as usize, 4, 0)) == 4 {}
            let _ = raw(60, 127, 0, 0, 0);
            loop {
                core::hint::spin_loop();
            }
        }
        close(f[1]);
        let _ = mask(2, &raw const old, ptr::null_mut());
        return 0;
    }
    close(s);
    close(f[1]);
    let e = if pid < 0 {
        errno()
    } else {
        let n = loop {
            let r = raw(0, f[0] as usize, &raw mut failure as usize, 4, 0);
            if errno_from(r) != 4 {
                break r;
            }
        };
        let e = errno_from(n);
        if e != 0 { e } else { child_message(n, failure) }
    };
    close(f[0]);
    let _ = mask(2, &raw const old, ptr::null_mut());
    if e != 0 {
        close(m);
        if pid > 0 {
            while errno_from(raw(61, pid as usize, 0, 0, 0)) == 4 {}
        }
        return fail(e);
    }
    unsafe { pm.write(m) };
    pid
}

#[cfg(kani)]
#[path = "../../../verification/bounded/termios.rs"]
mod bounded;
