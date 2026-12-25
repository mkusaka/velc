#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::c_char,
    mem::{offset_of, size_of},
    ptr,
};
use vstd::prelude::*;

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
#[repr(C)]
pub struct Winsize {
    row: u16,
    column: u16,
    x: u16,
    y: u16,
}
const _: () = assert!(
    size_of::<Termios>() == 60
        && offset_of!(Termios, chars) == 17
        && offset_of!(Termios, ispeed) == 52
        && size_of::<Winsize>() == 8
);
unsafe extern "C" {
    #[link_name = "open"]
    fn open_point(path: *const c_char, flags: i32, ...) -> i32;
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
fn errno() -> i32 {
    unsafe { __errno_location().read() }
}
fn fail(e: i32) -> i32 {
    unsafe { __errno_location().write(e) };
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
macro_rules! speeds {
    ($get:ident,$set:ident,$input:literal,$mode:literal) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nPointer must name a valid termios control field."]
        pub unsafe extern "C" fn $get(p: *const Termios) -> u32 {
            speed_get(unsafe { (&raw const (*p).control).read() }, $input)
        }
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nPointer must name a live writable termios control field."]
        pub unsafe extern "C" fn $set(p: *mut Termios, s: u32) -> i32 {
            unsafe { set_speed(p, s, $mode) }
        }
    };
}
unsafe fn set_speed(p: *mut Termios, s: u32, mode: u8) -> i32 {
    let c = unsafe { &raw mut (*p).control };
    let Some(next) = speed_set(unsafe { c.read() }, s, mode) else {
        return fail(22);
    };
    unsafe { c.write(next) };
    0
}
speeds!(cfgetispeed, cfsetispeed, true, 1);
speeds!(cfgetospeed, cfsetospeed, false, 0);
#[unsafe(no_mangle)]
/// # Safety
/// Pointer denotes a writable initialized termios control field.
pub unsafe extern "C" fn cfsetspeed(p: *mut Termios, s: u32) -> i32 {
    unsafe { set_speed(p, s, 2) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer denotes a writable termios with initialized flag fields.
pub unsafe extern "C" fn cfmakeraw(p: *mut Termios) {
    unsafe {
        let (i, o, c, l) = raw_flags((*p).input, (*p).output, (*p).control, (*p).local);
        (*p).input = i;
        (*p).output = o;
        (*p).control = c;
        (*p).local = l;
        (&raw mut (*p).chars).cast::<u8>().add(6).write(1);
        (&raw mut (*p).chars).cast::<u8>().add(5).write(0);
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
fn get_ioc(fd: i32, op: usize) -> Result<i32, i32> {
    let mut value = 0;
    let e = errno_from(ioc(fd, op, &raw mut value as usize));
    if e != 0 { Err(e) } else { Ok(value) }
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
fn name_bytes(n: u32) -> ([u8; 20], usize) {
    let mut out = *b"/dev/pts/0000000000\0";
    let mut rev = [0u8; 10];
    let mut n = n;
    let mut i = 10;
    loop {
        let (next, byte) = digit(n);
        i -= 1;
        rev[i] = byte;
        if next == 0 {
            break;
        }
        n = next;
    }
    let len = 10 - i;
    out[9..9 + len].copy_from_slice(&rev[i..]);
    out[9 + len] = 0;
    (out, 9 + len)
}
#[unsafe(no_mangle)]
/// # Safety
/// Non-null output is writable for the indicated byte capacity.
pub unsafe extern "C" fn __ptsname_r(fd: i32, p: *mut c_char, cap: usize) -> i32 {
    let n = match get_ioc(fd, 0x80045430) {
        Ok(n) => n,
        Err(e) => return e,
    };
    let (name, len) = name_bytes(n as u32);
    let cap = if p.is_null() { 0 } else { cap };
    let (n, e) = name_copy(cap, len);
    if cap != 0 {
        unsafe {
            ptr::copy_nonoverlapping(name.as_ptr().cast(), p, n);
            p.add(n).write(0);
        }
    }
    e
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
        unsafe {
            ptr::copy_nonoverlapping(path.as_ptr().cast(), name, len + 1);
        }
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

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/termios.rs"]
mod bounded;
