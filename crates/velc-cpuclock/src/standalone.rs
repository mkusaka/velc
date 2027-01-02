#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::prelude::*;
#[repr(C)]
struct Time {
    s: i64,
    n: i64,
}
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
verus! {
#[allow(clippy::manual_range_contains)]
fn cpu_ticks(s:i64,n:i64)->(r:Option<i64>)
 ensures match r{
  Some(t)=>0<=s && 0<=n<1000000000 && (t as int)==s as int*1000000+(n as int)/1000,
  None=>s<0 || n<0 || n>=1000000000 || s as int*1000000+(n as int)/1000>i64::MAX
 }
{
 if s<0 || n<0 || n>=1000000000{return None;}
 let u=n/1000;
 if s>i64::MAX/1000000{return None;}
 let m=s*1000000;
 if u>i64::MAX-m{None}else{Some(m+u)}
}
#[inline(always)]
pub closed spec fn elapsed_word(t: i64, base: i64) -> int {
    let d = t as int - base as int;
    if d > i64::MAX { d - 18446744073709551616 }
    else if d < i64::MIN { d + 18446744073709551616 }
    else { d }
}
fn seconds_difference(t:i64,base:i64)->(d:i64)
 ensures d as int == elapsed_word(t, base),
{t.wrapping_sub(base)}

fn cpu_id(pid:i32)->(id:i32)
 ensures (id as int + if id<0 {4294967296int}else{0int})==((-pid as int-1)*8+2)%4294967296
{
 let x=(-1i64-pid as i64)*8+2;
 let y=x+17179869184i64;
 let w=y%4294967296i64;
 proof{
  vstd::arithmetic::div_mod::lemma_fundamental_div_mod(y as int,4294967296);
  vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(x as int,4294967296,y as int/4294967296-4,w as int);
 }
 if w>i32::MAX as i64 {(w-4294967296i64) as i32}else{w as i32}
}

fn raw_error(v:usize)->(e:i32)
 ensures e==if usize::MAX as int-4094<=v as int {(usize::MAX as int-v as int+1) as i32}else{0i32}
{if v>=usize::MAX-4094{(usize::MAX-v+1) as i32}else{0}}

fn cpu_error(e:i32)->(r:i32)
 ensures r==if e==22{3i32}else{e}
{if e==22{3}else{e}}
}
#[inline]
fn syscall(n: usize, id: i32, t: &mut Time) -> usize {
    let mut out = n;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")out,in("rdi")id as isize as usize,
 in("rsi")t as *mut Time,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(out),
                crate::arch::Word::word(id as isize as usize),
                crate::arch::Word::word(t as *mut Time),
                0,
                0,
                0,
                0,
            ) as _;
        }
    }
    out
}
#[unsafe(no_mangle)]
pub extern "C" fn clock() -> i64 {
    let mut t = Time { s: 0, n: 0 };
    let e = raw_error(syscall(228, 2, &mut t));
    if e != 0 {
        unsafe { __errno_location().write(e) };
        return -1;
    }
    cpu_ticks(t.s, t.n).unwrap_or(-1)
}

verus! {

// H4 is a per-invocation relation, not an effect-free floating-point cast.
#[inline(always)]
pub uninterp spec fn native_seconds(diff: i64, result: f64) -> bool;

#[verifier::external_body]
#[inline(always)]
fn convert_elapsed(diff: i64) -> (result: f64)
    ensures native_seconds(diff, result),
{
    let result: f64;
    // Match the pinned native signed conversion including MXCSR and FE_INEXACT.
    #[cfg(target_arch = "aarch64")]
    // SAFETY: a register conversion that honours FPCR and records inexact.
    unsafe {
        core::arch::asm!("scvtf {out:d}, {d}", out = lateout(vreg) result, d = in(reg) diff, options(nostack));
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        asm!("cvtsi2sd {out}, {d}",out=lateout(xmm_reg)result,d=in(reg)diff,options(nostack));
    }
    result
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn difftime(t: i64, base: i64) -> (r: f64)
    ensures native_seconds(elapsed_word(t, base) as i64, r),
{
    convert_elapsed(seconds_difference(t, base))
}
}
/// # Safety
/// out must point to writable native clockid_t storage on success.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn clock_getcpuclockid(pid: i32, out: *mut i32) -> i32 {
    let id = cpu_id(pid);
    let mut t = Time { s: 0, n: 0 };
    let e = cpu_error(raw_error(syscall(229, id, &mut t)));
    if e == 0 {
        unsafe {
            out.write(id);
        }
    }
    e
}

#[repr(C)]
pub struct Timeb {
    time: i64,
    millis: u16,
    timezone: i16,
    dstflag: i16,
}

const _: () = assert!(
    core::mem::size_of::<Timeb>() == 16
        && core::mem::offset_of!(Timeb, millis) == 8
        && core::mem::offset_of!(Timeb, timezone) == 10
        && core::mem::offset_of!(Timeb, dstflag) == 12
);

unsafe extern "C" {
    fn clock_gettime(clock: i32, out: *mut Time) -> i32;
}

verus! {
#[allow(clippy::manual_range_contains)]
fn millis(n:i64)->(r:Option<u16>)
    ensures r.is_some()==(0<=n<1000000000),
        r.is_some() ==> r.unwrap() as int==n as int/1000000 && r.unwrap()<1000
{
    if n<0 || n>=1000000000 {None} else {Some((n/1000000) as u16)}
}
}

/// # Safety
/// `out` points to a live writable C struct timeb.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ftime(out: *mut Timeb) -> i32 {
    let mut t = Time { s: 0, n: 0 };
    if unsafe { clock_gettime(0, &mut t) } != 0 {
        return -1;
    }
    let Some(ms) = millis(t.n) else {
        unsafe { __errno_location().write(22) };
        return -1;
    };
    // Do not publish the struct's padding bytes.
    unsafe {
        (&raw mut (*out).time).write(t.s);
        (&raw mut (*out).millis).write(ms);
        (&raw mut (*out).timezone).write(0);
        (&raw mut (*out).dstflag).write(0);
    }
    0
}

#[cfg(kani)]
#[path = "../../../verification/bounded/cpuclock.rs"]
mod bounded;
