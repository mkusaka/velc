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
// O_TMPFILE | O_RDWR
#[cfg(target_arch = "x86_64")]
const TMPFILE_FLAGS: i32 = 0x410002;
#[cfg(target_arch = "aarch64")]
const TMPFILE_FLAGS: i32 = 0x404002;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn open(p: *const c_char, flags: i32, ...) -> i32;
    fn mkstemp(p: *mut c_char) -> i32;
    fn unlink(p: *const c_char) -> i32;
    fn close(fd: i32) -> i32;
    fn __procfdname(buf: *mut c_char, fd: u32);
    fn fdopen(fd: i32, mode: *const c_char) -> File;
}
verus! {
fn error(raw:usize)->(e:i32)
 ensures if raw>=usize::MAX-4094 {1<=e<=4095 && raw as int+e as int==usize::MAX as int+1}else{e==0}
{if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32}else{0}}
fn try_named(e:i32)->(b:bool)
 ensures b==(e==2 || e==13 || e==21 || e==22 || e==38 || e==95)
{matches!(e,2|13|21|22|38|95)}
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
fn errno() -> i32 {
    unsafe { __errno_location().read() }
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
fn abandon(fd: i32) {
    let saved = errno();
    unsafe { close(fd) };
    set_error(saved);
}
#[unsafe(no_mangle)]
pub extern "C" fn tmpfile() -> File {
    let saved = errno();
    let mut fd = unsafe { open(c"/tmp".as_ptr(), TMPFILE_FLAGS, 0o600u32) };
    if fd < 0 {
        if !try_named(errno()) {
            return ptr::null_mut();
        }
        let mut template = *b"/tmp/tmpfile_XXXXXX\0";
        fd = unsafe { mkstemp(template.as_mut_ptr().cast()) };
        if fd < 0 {
            return ptr::null_mut();
        }
        if unsafe { unlink(template.as_ptr().cast()) } < 0 {
            abandon(fd);
            return ptr::null_mut();
        }
    }
    set_error(saved);
    let stream = unsafe { fdopen(fd, c"w+".as_ptr()) };
    if close_owned(!stream.is_null()) {
        abandon(fd);
    }
    stream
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
