#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{ffi::c_char, ptr};
use vstd::prelude::*;
include!("signals.rs");
#[path = "../../velc-mb/src/translate.rs"]
mod translate;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn getenv(n: *const c_char) -> *mut c_char;
    fn ttyname_r(f: i32, out: *mut c_char, n: usize) -> i32;
}
verus! {
#[allow(clippy::manual_range_contains)]
fn index(n:i32)->(i:usize)
 ensures i<=64,i==if 1<=n<=64{n as usize}else{0usize}
{if n>0 && n<=64{n as usize}else{0}}
fn cap(n:i32)->(r:i32)
 ensures r==if n<0{-1i32}else if n>3{3i32}else{n}
{if n<0{-1}else if n>3{3}else{n}}
const CTERMID_BYTES: [u8;9] = [47,100,101,118,47,116,116,121,0];
#[inline(always)]
fn ctermid_bytes()->(p:[u8;9])
    ensures p@ == seq![47u8,100,101,118,47,116,116,121,0],
            forall |i:int| 0<=i<8 ==> #[trigger] p@[i]!=0
{ CTERMID_BYTES }

}
static CTERMID_PATH: [u8; 9] = CTERMID_BYTES;

/// # Safety
/// A non-null out supplies at least 9 exclusive writable bytes. A null
/// out returns read-only static storage, despite the historical char * ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ctermid(out: *mut c_char) -> *mut c_char {
    if out.is_null() {
        CTERMID_PATH.as_ptr().cast::<c_char>().cast_mut()
    } else {
        // One alignment-1 write, no read of caller storage and no syscall.
        unsafe { out.cast::<[u8; 9]>().write(ctermid_bytes()) };
        out
    }
}
static mut TTY: [c_char; 32] = [0; 32];
#[unsafe(no_mangle)]
pub extern "C" fn ttyname(fd: i32) -> *mut c_char {
    let p = (&raw mut TTY).cast::<c_char>();
    let r = unsafe { ttyname_r(fd, p, 32) };
    if r != 0 {
        unsafe { __errno_location().write(r) };
        ptr::null_mut()
    } else {
        p
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn getlogin() -> *mut c_char {
    unsafe { getenv(c"LOGNAME".as_ptr()) }
}
#[unsafe(no_mangle)]
pub extern "C" fn strsignal(n: i32) -> *mut c_char {
    // index proves the slot belongs to this concrete 65-element table.
    unsafe {
        let text = SIGNALS.get_unchecked(index(n));
        translate::translated(text, translate::LC_MESSAGES, ptr::null()).cast_mut()
    }
}
/// # Safety
/// For a positive request, out points to min(request,3) writable doubles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getloadavg(out: *mut f64, n: i32) -> i32 {
    let r = cap(n);
    if r <= 0 {
        return r;
    }
    // Linux x86-64 sysinfo is 112 bytes; loads is three unsigned longs at offset 8.
    let mut info = [0u64; 14];
    let mut rc = 99i64;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")rc,in("rdi")info.as_mut_ptr(),lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            rc = crate::arch::syscall(
                crate::arch::Word::word(rc),
                crate::arch::Word::word(info.as_mut_ptr()),
                0,
                0,
                0,
                0,
                0,
            ) as _;
        }
    }
    if rc != 0 {
        unsafe { __errno_location().write(-rc as i32) };
        return -1;
    }
    for (i, &load) in info.iter().skip(1).take(r as usize).enumerate() {
        unsafe {
            out.add(i).write(load as f64 / 65536.0);
        }
    }
    r
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
