#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(not(velc_inotify_fixture))]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::c_char;
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::prelude::*;
#[cfg(velc_inotify_fixture)]
unsafe extern "C" {
    fn __velc_inotify_fixture_sys(n: u64, a: u64, b: u64, c: u64) -> u64;
}
verus! {
#[derive(Clone,Copy)]
enum Op{Init,Init1,Add,Remove}
fn number(o:Op)->(n:u64)
 ensures n==match o{Op::Init=>253u64,Op::Init1=>294u64,Op::Add=>254u64,Op::Remove=>255u64}
{match o{Op::Init=>253,Op::Init1=>294,Op::Add=>254,Op::Remove=>255}}
fn word(n:i32)->(r:u64)
 ensures r as int==if n>=0{n as int}else{u64::MAX as int+n as int+1}
{if n>=0{n as u64}else{u64::MAX-((-1i64-n as i64) as u64)}}
fn mask_bits(m:u32)->(r:u64)
 ensures r as int==m as int
{m as u64}
fn err(r:u64)->(e:i32)
 ensures e==if u64::MAX as int-4094<=r as int{(u64::MAX as int-r as int+1) as i32}else{0i32}
{if r>=u64::MAX-4094{(u64::MAX-r+1) as i32}else{0}}
fn retry(r:u64,flags:i32)->(yes:bool)
 ensures yes==(flags==0 && r as int==u64::MAX as int-37)
{flags==0 && err(r)==38}
fn result(r:u64)->(v:(i32,i32))
 requires r<=i32::MAX as u64 || r>=u64::MAX-4094
 ensures if r<=i32::MAX as u64{v==(r as i32,0i32)}else{v.0==-1 && v.1 as int==u64::MAX as int-r as int+1}
{let e=err(r);if e==0{(r as i32,0)}else{(-1,e)}}
}
#[cfg(all(target_arch = "x86_64", not(velc_inotify_fixture)))]
#[inline(always)]
unsafe fn native_call(mut r: u64, a: u64, b: u64, c: u64) -> u64 {
    unsafe {
        asm!("syscall",inlateout("rax")r,in("rdi")a,in("rsi")b,in("rdx")c,lateout("rcx")_,lateout("r11")_,options(nostack));
    }
    r
}

#[inline]
fn raw(o: Op, a: u64, b: u64, c: u64) -> u64 {
    #[cfg(velc_inotify_fixture)]
    {
        unsafe { __velc_inotify_fixture_sys(number(o), a, b, c) }
    }
    #[cfg(not(velc_inotify_fixture))]
    {
        let mut r = number(o);
        unsafe {
            #[cfg(target_arch = "x86_64")]
            {
                r = native_call(r, a, b, c);
            }
            #[cfg(target_arch = "aarch64")]
            {
                r = crate::arch::syscall(
                    crate::arch::Word::word(r),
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
}
#[inline]
fn finish(r: u64) -> i32 {
    let (v, e) = result(r);
    if e != 0 {
        errno::set_errno(e);
    }
    v
}
#[unsafe(no_mangle)]
pub extern "C" fn inotify_init() -> i32 {
    inotify_init1(0)
}
#[unsafe(no_mangle)]
pub extern "C" fn inotify_init1(flags: i32) -> i32 {
    let r = raw(Op::Init1, word(flags), 0, 0);
    // AArch64 has no older call.
    finish(if cfg!(target_arch = "x86_64") && retry(r, flags) {
        raw(Op::Init, 0, 0, 0)
    } else {
        r
    })
}
/// # Safety
/// Path is a readable NUL-terminated C string; the caller authorizes watching it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inotify_add_watch(fd: i32, p: *const c_char, mask: u32) -> i32 {
    finish(raw(Op::Add, word(fd), p as usize as u64, mask_bits(mask)))
}
#[unsafe(no_mangle)]
pub extern "C" fn inotify_rm_watch(fd: i32, wd: i32) -> i32 {
    finish(raw(Op::Remove, word(fd), word(wd), 0))
}

use velc_base::errno;

#[cfg(kani)]
#[path = "../../../verification/bounded/inotify.rs"]
mod bounded;
