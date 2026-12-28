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
