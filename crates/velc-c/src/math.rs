//! math.h
use core::ffi::c_char;
use velc_bytes::scale;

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
