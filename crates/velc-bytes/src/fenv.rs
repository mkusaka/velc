//! x86-64 C floating-point environment.
use core::arch::asm;
use vstd::prelude::*;
use vstd::raw_ptr::{PointsTo, ptr_ref};

verus! {
#[repr(C)]
pub struct Env {
    words: [u32; 8],
}
#[inline(always)]
fn read_flags(s:u32,t:u32,m:u32)->(r:u32)
    ensures r == ((s | t) & m & 63), r <= 63
{
    assert(((s | t) & m & 63) <= 63) by (bit_vector);
    (s | t) & m & 63
}

#[inline(always)]
fn add_flags(s:u32,m:u32)->(r:u32)
    ensures r >> 6 == s >> 6, r % 64 == (s | m) % 64, r == s | (m & 63)
{
    assert(((s | (m & 63)) >> 6) == s >> 6 &&
           ((s | (m & 63)) % 64) == (s | m) % 64) by (bit_vector);
    s | (m & 63)
}

#[inline(always)]
fn clear_flags(s:u32,t:u32,m:u32)->(r:(bool,bool,u32))
    ensures
      r.0 == (t & m & 63 != 0),
      r.1 == ((s | t) & m & 63 != 0),
      r.2 >> 6 == s >> 6, r.2 % 64 == ((s | t) & !m) % 64
{
    assert((0u32 | t) == t) by (bit_vector);
    let clear_hw = read_flags(0,t,m) != 0;
    let write = read_flags(s,t,m) != 0;
    let result = add_flags(s,t) & !(m & 63);
    assert((((s | (t & 63)) & !(m & 63)) >> 6) == s >> 6 &&
           (((s | (t & 63)) & !(m & 63)) % 64) == ((s | t) & !m) % 64)
        by (bit_vector);
    (clear_hw,write,result)
}


#[inline(always)]
fn mode(s:u32)->(r:u32)
    ensures r == (((s >> 13) % 4) << 10)
{
    assert((((s >> 3) & 0xc00)) == (((s >> 13) % 4) << 10)) by (bit_vector);
    (s >> 3) & 0xc00
}

#[inline(always)]
fn replace_mode(c:u32,s:u32,m:u32)->(r:Option<(u32,u32)>)
    ensures r.is_some() == (m == 0 || m == 0x400 || m == 0x800 || m == 0xc00),
     r.is_some() ==> {
         let (a,b) = r.unwrap();
         a & 0xc00 == m && b & 0x6000 == (m << 3) &&
         a & !0xc00 == c & !0xc00 && b & !0x6000 == s & !0x6000
     }
{
    if !(m == 0 || m == 0x400 || m == 0x800 || m == 0xc00) { return None; }
    assert((((c & !0xc00) | m) & 0xc00 == m) &&
        (((s & !0x6000) | (m << 3)) & 0x6000 == m << 3) &&
        (((c & !0xc00) | m) & !0xc00 == c & !0xc00) &&
        (((s & !0x6000) | (m << 3)) & !0x6000 == s & !0x6000))
        by (bit_vector) requires m == 0 || m == 0x400 || m == 0x800 || m == 0xc00;
    Some(((c & !0xc00) | m, (s & !0x6000) | (m << 3)))
}
}

#[inline(always)]
fn mx() -> u32 {
    let mut v = 0;
    unsafe {
        asm!("stmxcsr [{p}]",p=in(reg)&mut v,options(nostack,preserves_flags));
    }
    v
}
#[inline(always)]
fn write_mx(v: u32) {
    unsafe {
        asm!("ldmxcsr [{p}]",p=in(reg)&v,options(nostack));
    }
}
#[inline(always)]
fn status() -> u32 {
    let out: u16;
    unsafe {
        asm!("fnstsw ax",out("ax")out,options(nostack));
    }
    u32::from(out)
}

#[inline]
pub fn feclearexcept(mask: i32) -> i32 {
    let (clear, write, result) = clear_flags(mx(), status(), mask as u32);
    if clear {
        unsafe {
            asm!("fnclex", options(nostack));
        }
    }
    if write {
        write_mx(result);
    }
    0
}

#[inline]
pub fn feraiseexcept(mask: i32) -> i32 {
    write_mx(add_flags(mx(), mask as u32));
    0
}

#[inline]
pub fn fetestexcept(mask: i32) -> i32 {
    read_flags(mx(), status(), mask as u32) as i32
}

#[inline]
pub fn fegetround() -> i32 {
    mode(mx()) as i32
}

#[inline]
pub fn fesetround(m: i32) -> i32 {
    let mut c = 0u16;
    unsafe {
        asm!("fnstcw [{p}]",p=in(reg)&mut c, options(nostack));
    }
    let Some((a, b)) = replace_mode(u32::from(c), mx(), m as u32) else {
        return -1;
    };
    let control = a as u16;
    unsafe {
        asm!("fldcw [{p}]",p=in(reg)&control,options(nostack));
    }
    write_mx(b);
    0
}

#[inline]
pub fn __flt_rounds() -> i32 {
    match fegetround() {
        0 => 1,
        0x400 => 3,
        0x800 => 2,
        0xc00 => 0,
        _ => -1,
    }
}

#[inline]
/// # Safety
/// The output must be a writable env object.
pub unsafe fn fegetenv(env: *mut Env) -> i32 {
    unsafe {
        asm!("fnstenv [{p}]", "stmxcsr [{p} + 28]",p=in(reg)env,
                  options(nostack));
    }
    0
}

macro_rules! load_environment {
    ($input:expr) => {
        asm!("fldenv [{p}]", "ldmxcsr [{p} + 28]",p=in(reg)$input,
             out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _,
             out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _,
             options(nostack))
    };
}

#[inline]
/// # Safety
/// Input must be a valid captured env or FE_DFL_ENV.
pub unsafe fn fesetenv(env: *const Env) -> i32 {
    let default = Env {
        words: [0x37f, 0, 0xffff, 0, 0, 0, 0, 0x1f80],
    };
    let input = if env.addr() == usize::MAX {
        &default
    } else {
        env
    };
    unsafe {
        load_environment!(input);
    }
    0
}

verus! {

uninterp spec fn valid_capture_x86(words: [u32; 8]) -> bool;

spec fn reset_words_x86() -> [u32; 8] { [0x37f, 0, 0xffff, 0, 0, 0, 0, 0x1f80] }

#[inline(always)]
pub closed spec fn fenv_input_x86(env: *const Env, slot: Option<&PointsTo<Env>>) -> bool {
    env@.addr != usize::MAX ==> slot is Some && slot->0.ptr() == env as *mut Env && slot->0.is_init()
        && valid_capture_x86(slot->0.value().words)
}

#[inline(always)]
pub closed spec fn fenv_image_x86(env: *const Env, slot: Option<&PointsTo<Env>>) -> [u32; 8] {
    if env@.addr == usize::MAX { reset_words_x86() } else { slot->0.value().words }
}

#[verifier::external_body]
#[inline(always)]
fn install_fenv_image_x86(input: &Env) -> (image: Ghost<[u32; 8]>)
    requires input.words == reset_words_x86() || valid_capture_x86(input.words),
    ensures image@ == input.words,
{
    // SAFETY: the selected image provides all eight readable words.
    unsafe { load_environment!(input as *const Env); }
    Ghost(input.words)
}

/// # Safety
/// A non-default argument is a valid captured environment.
#[inline]
pub unsafe fn checked_fesetenv_x86(env: *const Env, Tracked(slot): Tracked<Option<&PointsTo<Env>>>) -> (r: (i32, Ghost<[u32; 8]>))
    requires fenv_input_x86(env, slot),
    ensures r.0 == 0, r.1@ == fenv_image_x86(env, slot),
{
    let default = Env { words: [0x37f, 0, 0xffff, 0, 0, 0, 0, 0x1f80] };
    let input = if env.addr() == usize::MAX {
        &default
    } else {
        ptr_ref(env as *mut Env, Tracked(slot.tracked_unwrap()))
    };
    (0, install_fenv_image_x86(input))
}

}

#[inline]
/// # Safety
/// The output must be a writable env object.
pub unsafe fn feholdexcept(env: *mut Env) -> i32 {
    unsafe {
        fegetenv(env);
    }
    feclearexcept(63)
}

#[inline]
/// # Safety
/// Input must be a valid captured env or FE_DFL_ENV.
pub unsafe fn feupdateenv(env: *const Env) -> i32 {
    let flags = fetestexcept(63);
    unsafe {
        fesetenv(env);
    }
    feraiseexcept(flags)
}

#[inline]
/// # Safety
/// The output must be a writable fexcept_t object.
pub unsafe fn fegetexceptflag(out: *mut u16, m: i32) -> i32 {
    unsafe {
        out.write(fetestexcept(m) as u16);
    }
    0
}

#[inline]
/// # Safety
/// The input must be a valid readable fexcept_t object.
pub unsafe fn fesetexceptflag(input: *const u16, m: i32) -> i32 {
    let flags = i32::from(unsafe { input.read() });
    feclearexcept(!flags & m);
    feraiseexcept(flags & m)
}
