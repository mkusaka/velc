//! See LICENSE-SIGNIFICAND-MUSL and UPSTREAM-SIGNIFICAND-SHA256.
use vstd::prelude::*;
verus! {
// Reproduce the pinned x86 NEG for *all* ilogb results. In particular
// zero/NaN may produce INT_MIN; Rust signed unary minus is not appropriate.
#[inline]
pub fn residence_exp(e:i32)->(r:i32)
 ensures
    e==i32::MIN ==> r==i32::MIN,
    e!=i32::MIN ==> r as int==-(e as int),
    -1074<=e<=1023 ==> -1023<=r<=1074 && e as int+r as int==0,
    -149<=e<=127 ==> -127<=r<=149 && e as int+r as int==0,
{
    if e==i32::MIN {e}else{-e}
}
}
