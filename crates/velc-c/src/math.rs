//! math.h
use core::ffi::c_char;
use velc_bytes::scale;

#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn scalbn(x: f64, n: i32) -> f64 {
    scale::scalbn(x, n)
}
#[unsafe(no_mangle)]
pub extern "C" fn ldexp(x: f64, n: i32) -> f64 {
    scale::ldexp(x, n)
}
#[unsafe(no_mangle)]
pub extern "C" fn scalbln(x: f64, n: i64) -> f64 {
    scale::scalbln(x, n)
}
#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn scalbnf(x: f32, n: i32) -> f32 {
    scale::scalbnf(x, n)
}
#[unsafe(no_mangle)]
pub extern "C" fn ldexpf(x: f32, n: i32) -> f32 {
    scale::ldexpf(x, n)
}
#[unsafe(no_mangle)]
pub extern "C" fn scalblnf(x: f32, n: i64) -> f32 {
    scale::scalblnf(x, n)
}
#[unsafe(no_mangle)]
pub extern "C" fn nan(tag: *const c_char) -> f64 {
    scale::nan(tag)
}
#[unsafe(no_mangle)]
pub extern "C" fn nanf(tag: *const c_char) -> f32 {
    scale::nanf(tag)
}

#[cfg(target_arch = "x86_64")]
use core::arch::global_asm;
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_scale80_plan(n: i64) -> u64 {
    scale::encode_scale80(n)
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_classify80(sig: u64, word: u16) -> i32 {
    scale::classify80(sig, word)
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_sign80(word: u16) -> i32 {
    scale::sign80(word)
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_copy_sign80(x: u16, y: u16) -> u16 {
    scale::copy_sign80(x, y)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("binary80.S"));

#[cfg(target_arch = "x86_64")]
global_asm!(
    r#"
    .text
    .globl nanl
    .type nanl,@function
nanl:
    .cfi_startproc
    fld tbyte ptr [rip + .Lvelc_quiet_nan80]
    ret
    .cfi_endproc
    .size nanl, .-nanl

    .pushsection .rodata,"a",@progbits
    .p2align 3
.Lvelc_quiet_nan80:
    .quad {significand}
    .short {sign_exponent}
    .popsection
"#,
    significand = const scale::quiet80().0,
    sign_exponent = const scale::quiet80().1,
);

// Calls by public name, as in musl. Do not inline the two scalbn entries above:
// a program may supply either one in place of the library's.
unsafe extern "C" {
    fn rint(x: f64) -> f64;
    fn rintf(x: f32) -> f32;
    fn ilogb(x: f64) -> i32;
    fn ilogbf(x: f32) -> i32;
}

#[unsafe(no_mangle)]
pub extern "C" fn scalb(x: f64, f: f64) -> f64 {
    velc_math::scalb::apply64(x, f, |v| unsafe { rint(v) }, |v, n| scalbn(v, n))
}

#[unsafe(no_mangle)]
pub extern "C" fn scalbf(x: f32, f: f32) -> f32 {
    velc_math::scalb::apply32(x, f, |v| unsafe { rintf(v) }, |v, n| scalbnf(v, n))
}

#[unsafe(no_mangle)]
pub extern "C" fn significand(x: f64) -> f64 {
    scalbn(
        x,
        velc_math::significand::residence_exp(unsafe { ilogb(x) }),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn significandf(x: f32) -> f32 {
    scalbnf(
        x,
        velc_math::significand::residence_exp(unsafe { ilogbf(x) }),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn fmod(x: f64, y: f64) -> f64 {
    velc_math::fmod::modulus64(x, y)
}

#[unsafe(no_mangle)]
pub extern "C" fn fmodf(x: f32, y: f32) -> f32 {
    velc_math::fmod::modulus32(x, y)
}

#[unsafe(no_mangle)]
pub extern "C" fn remainder(x: f64, y: f64) -> f64 {
    velc_math::remquo::do64(x, y).0
}

#[unsafe(no_mangle)]
pub extern "C" fn remainderf(x: f32, y: f32) -> f32 {
    velc_math::remquo::do32(x, y).0
}

#[macro_use]
#[path = "quotient_entry.rs"]
mod quotient_entry;
quotient_entry!(remquo, f64, do64);
quotient_entry!(remquof, f32, do32);

core::arch::global_asm!(
    ".weak drem",
    ".set drem, remainder",
    ".weak dremf",
    ".set dremf, remainderf"
);

#[macro_use]
#[path = "../../velc-contract/src/lib.rs"]
mod contracts;
defined! { sqrt }

#[unsafe(no_mangle)]
pub extern "C" fn sqrt(x: f64) -> f64 {
    velc_math::sqrt::root64(x)
}

#[unsafe(no_mangle)]
pub extern "C" fn sqrtf(x: f32) -> f32 {
    velc_math::sqrt::root32(x)
}

#[cfg(target_arch = "x86_64")]
unsafe extern "C" fn write_quotient(out: *mut i32, status: u16, sign_xor: u8) {
    let value = velc_math::rem80::signed_quotient(status, sign_xor);
    unsafe {
        out.write(value);
    }
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("rem80.S"),write_quotient=sym write_quotient);

#[cfg(target_arch = "x86_64")]
extern "C" fn route80(x: u64, xs: u16, y: u64, ys: u16, k: u32) -> u32 {
    velc_math::select80::route(x, xs, y, ys, k)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("select80.S"),route=sym route80);

#[cfg(target_arch = "x86_64")]
extern "C" fn ilogb_raw(m: u64, se: u16) -> i32 {
    let (out, invalid) = velc_math::logb80::exponent80(m, se);
    if invalid {
        unsafe {
            core::arch::asm!("divss {x},{x}",x=inout(xmm_reg)0.0f32=>_,options(nostack,nomem));
        }
    }
    out
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("logb80.S"), ilogb_raw=sym ilogb_raw);

#[cfg(target_arch = "x86_64")]
extern "C" fn frexp80(se: u16) -> u64 {
    velc_math::decomp80::frexp_plan(se)
}
#[cfg(target_arch = "x86_64")]
extern "C" fn modf80(se: u16) -> u8 {
    velc_math::decomp80::modf_plan(se)
}
#[cfg(target_arch = "x86_64")]
extern "C" fn stored_nan80(m: u64, se: u16) -> bool {
    velc_math::decomp80::stored_nan(m, se)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("decomp80.S"),frexp_plan=sym frexp80, modf_plan=sym modf80, stored_nan=sym stored_nan80);

#[unsafe(no_mangle)]
pub extern "C" fn fma(x: f64, y: f64, z: f64) -> f64 {
    #[cfg(target_arch = "x86_64")]
    {
        velc_math::fma64::fused64(x, y, z, |v, n| scalbn(v, n))
    }
    #[cfg(target_arch = "aarch64")]
    {
        velc_math::fma64::fused64(x, y, z)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fmaf(x: f32, y: f32, z: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        velc_math::fmaf::fused32(
            x,
            y,
            z,
            || crate::fenv::fegetround(),
            |m| crate::fenv::fetestexcept(m),
            |m| crate::fenv::feclearexcept(m),
            |m| crate::fenv::feraiseexcept(m),
        )
    }
    #[cfg(target_arch = "aarch64")]
    {
        velc_math::fmaf::fused32(x, y, z)
    }
}

#[cfg(target_arch = "x86_64")]
extern "C" fn spread80(ex: i32, ey: i32, ez: i32) -> i32 {
    velc_math::fma80::fma80_spread(ex, ey, ez)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("fma80.S"),spread=sym spread80);
