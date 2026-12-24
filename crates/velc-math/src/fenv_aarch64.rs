//! AArch64 C floating-point environment.
//!
//! The public layout is `fenv_t = { unsigned fpcr, fpsr }` and
//! `fexcept_t = unsigned`. Exception bits are the low five FPSR bits, and
//! rounding modes are the FPCR RMode field in place.
use super::fp::{fpcr, fpsr, set_fpcr, set_fpsr};
use vstd::prelude::*;

#[repr(C)]
pub struct Env {
    control: u32,
    status: u32,
}

verus! {
#[inline(always)]
fn selected(status:u64,mask:u32)->(r:u32)
    ensures r==(status as u32)&mask&31, r<=31
{
    let s=status as u32;
    assert(s&mask&31<=31) by(bit_vector);
    s&mask&31
}

#[inline(always)]
fn without(status:u64,mask:u32)->(r:u64)
    ensures r&(mask as u64&31)==0, r|(mask as u64&31)==status|(mask as u64&31)
{
    let m=mask as u64&31;
    let r=status&!m;
    assert(r&m==0 && r|m==status|m) by(bit_vector) requires r==status&!m;
    r
}

#[inline(always)]
fn with(status:u64,mask:u32)->(r:u64)
    ensures r==status|(mask as u64&31)
{
    status|(mask as u64&31)
}

#[inline(always)]
fn mode(control:u64)->(r:u32)
    ensures r==(control as u32)&0xc00000
{
    (control as u32)&0xc00000
}

#[inline(always)]
fn replace_mode(control:u64,mode:u32)->(r:Option<u64>)
    ensures match r {
        None => mode&0xff3fffff!=0,
        Some(v) => mode&0xff3fffff==0 && v&0xc00000==mode as u64 &&
            v&!0xc00000u64==control&!0xc00000u64,
    }
{
    if mode&0xff3fffff!=0 { return None; }
    let m=mode as u64;
    let v=control&!0xc00000u64|m;
    assert(v&0xc00000==m && v&!0xc00000u64==control&!0xc00000u64) by(bit_vector)
        requires v==control&!0xc00000u64|m, m==mode as u64, mode&0xff3fffff==0;
    Some(v)
}
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn feclearexcept(mask: i32) -> i32 {
    set_fpsr(without(fpsr(), mask as u32));
    0
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn feraiseexcept(mask: i32) -> i32 {
    set_fpsr(with(fpsr(), mask as u32));
    0
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fetestexcept(mask: i32) -> i32 {
    selected(fpsr(), mask as u32) as i32
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fegetround() -> i32 {
    mode(fpcr()) as i32
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fesetround(m: i32) -> i32 {
    match replace_mode(fpcr(), m as u32) {
        Some(control) => {
            set_fpcr(control);
            0
        }
        None => -1,
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __flt_rounds() -> i32 {
    match fegetround() {
        0 => 1,
        0x400000 => 2,
        0x800000 => 3,
        _ => 0,
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// The output must be a writable env object.
pub unsafe extern "C" fn fegetenv(env: *mut Env) -> i32 {
    unsafe {
        env.write(Env {
            control: fpcr() as u32,
            status: fpsr() as u32,
        });
    }
    0
}

#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Input must be a valid captured env or FE_DFL_ENV.
pub unsafe extern "C" fn fesetenv(env: *const Env) -> i32 {
    let input = if env.addr() == usize::MAX {
        Env {
            control: 0,
            status: 0,
        }
    } else {
        unsafe { env.read() }
    };
    set_fpcr(u64::from(input.control));
    set_fpsr(u64::from(input.status));
    0
}

#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// The output must be a writable env object.
pub unsafe extern "C" fn feholdexcept(env: *mut Env) -> i32 {
    unsafe {
        fegetenv(env);
    }
    feclearexcept(31)
}

#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Input must be a valid captured env or FE_DFL_ENV.
pub unsafe extern "C" fn feupdateenv(env: *const Env) -> i32 {
    let flags = fetestexcept(31);
    unsafe {
        fesetenv(env);
    }
    feraiseexcept(flags)
}

#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// The output must be a writable fexcept_t object.
pub unsafe extern "C" fn fegetexceptflag(out: *mut u32, m: i32) -> i32 {
    unsafe {
        out.write(fetestexcept(m) as u32);
    }
    0
}

#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// The input must be a valid readable fexcept_t object.
pub unsafe extern "C" fn fesetexceptflag(input: *const u32, m: i32) -> i32 {
    let flags = unsafe { input.read() } as i32;
    feclearexcept(!flags & m);
    feraiseexcept(flags & m)
}
