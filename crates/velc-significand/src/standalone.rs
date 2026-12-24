#![no_std]
use vstd::prelude::*;
unsafe extern "C" {
    fn ilogb(x: f64) -> i32;
    fn ilogbf(x: f32) -> i32;
    fn scalbn(x: f64, n: i32) -> f64;
    fn scalbnf(x: f32, n: i32) -> f32;
}
verus! {
// Reproduce the pinned x86 NEG for *all* ilogb results. In particular
// zero/NaN may produce INT_MIN; Rust signed unary minus is not appropriate.
fn residence_exp(e:i32)->(r:i32)
 ensures
    e==i32::MIN ==> r==i32::MIN,
    e!=i32::MIN ==> r as int==-(e as int),
    -1074<=e<=1023 ==> -1023<=r<=1074 && e as int+r as int==0,
    -149<=e<=127 ==> -127<=r<=149 && e as int+r as int==0,
{
    if e==i32::MIN {e}else{-e}
}
}
#[unsafe(no_mangle)]
pub extern "C" fn significand(x: f64) -> f64 {
    unsafe { scalbn(x, residence_exp(ilogb(x))) }
}
#[unsafe(no_mangle)]
pub extern "C" fn significandf(x: f32) -> f32 {
    unsafe { scalbnf(x, residence_exp(ilogbf(x))) }
}
