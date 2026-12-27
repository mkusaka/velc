#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::{c_char, c_void},
    ptr,
};
use vstd::prelude::*;
type File = *mut c_void;
const RDWR_CREAT_EXCL: usize = 0xc2;
const ATTEMPTS: usize = 100;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn open(p: *const c_char, flags: i32, ...) -> i32;
    fn __velc_temp_letters(name: *mut u8);
    fn __procfdname(buf: *mut c_char, fd: u32);
    #[cfg_attr(not(test), link_name = "__fdopen")]
    fn fdopen(fd: i32, mode: *const c_char) -> File;
}
verus! {
fn error(raw:usize)->(e:i32)
 ensures if raw>=usize::MAX-4094 {1<=e<=4095 && raw as int+e as int==usize::MAX as int+1}else{e==0}
{if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32}else{0}}
fn remove_dir(e:i32)->(r:bool)
 ensures r==(e==21)
{e==21}
fn proc_retry(error:i32,fd_status:i32)->(r:bool)
 ensures r==(error==9 && fd_status==0)
{error==9 && fd_status==0}
fn close_owned(adopted:bool)->(r:bool)
 ensures r==!adopted
{!adopted}
}
fn raw(n: usize, a: usize, b: usize, c: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")n=>r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                0,
                0,
                0,
            ) as _;
        }
    }
    r
}
fn set_error(e: i32) {
    unsafe { __errno_location().write(e) }
}
fn ret(r: usize) -> i32 {
    let e = error(r);
    if e == 0 {
        r as i32
    } else {
        set_error(e);
        -1
    }
}
/// Not a cancellation point: the direct calls keep the new file from being
/// left behind. Every failure is retried, like in musl.
#[unsafe(no_mangle)]
pub extern "C" fn tmpfile() -> File {
    let mut name = *b"/tmp/tmpfile_XXXXXX\0";
    for _ in 0..ATTEMPTS {
        // SAFETY: the six bytes before the terminator.
        unsafe { __velc_temp_letters(name.as_mut_ptr().add(13)) };
        let fd = ret(raw(2, name.as_ptr() as usize, RDWR_CREAT_EXCL, 0o600));
        if fd < 0 {
            continue;
        }
        let _ = raw(87, name.as_ptr() as usize, 0, 0);
        // SAFETY: an owned descriptor and a constant mode.
        let stream = unsafe { fdopen(fd, c"w+".as_ptr()) };
        if close_owned(!stream.is_null()) {
            let _ = raw(3, fd as usize, 0, 0);
        }
        return stream;
    }
    ptr::null_mut()
}
#[unsafe(no_mangle)]
/// # Safety
/// Path must name readable NUL-terminated bytes.
pub unsafe extern "C" fn remove(p: *const c_char) -> i32 {
    let r = raw(87, p as usize, 0, 0);
    ret(if remove_dir(error(r)) {
        raw(84, p as usize, 0, 0)
    } else {
        r
    })
}
#[unsafe(no_mangle)]
/// # Safety
/// Path must name readable NUL-terminated bytes.
pub unsafe extern "C" fn creat(p: *const c_char, mode: u32) -> i32 {
    unsafe { open(p, 0x241, mode) }
}
#[unsafe(no_mangle)]
pub extern "C" fn fchdir(fd: i32) -> i32 {
    let r = raw(81, fd as usize, 0, 0);
    let e = error(r);
    if e != 9 || !proc_retry(e, error(raw(72, fd as usize, 1, 0))) {
        return ret(r);
    }
    let mut buf = [0u8; 25];
    unsafe { __procfdname(buf.as_mut_ptr().cast(), fd as u32) };
    ret(raw(80, buf.as_ptr() as usize, 0, 0))
}
#[unsafe(no_mangle)]
/// # Safety
/// Name must name readable NUL-terminated bytes.
pub unsafe extern "C" fn memfd_create(name: *const c_char, flags: u32) -> i32 {
    ret(raw(319, name as usize, flags as usize, 0))
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/tmpfile.rs"]
mod bounded;
