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

macro_rules! quotient_entry {
    ($name:ident, $t:ty, $inner:ident) => {
        /// # Safety
        /// The caller must supply a pointer writable for one C int.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(x: $t, y: $t, q: *mut i32) -> $t {
            unsafe { q.write_volatile(0) };
            let (f, i) = velc_math::remquo::$inner(x, y);
            unsafe { q.write(i) };
            f
        }
    };
}
quotient_entry!(remquo, f64, do64);
quotient_entry!(remquof, f32, do32);

core::arch::global_asm!(
    ".weak drem",
    ".set drem, remainder",
    ".weak dremf",
    ".set dremf, remainderf"
);
