//! Scalar IEEE representation transport (H1), shared by the C entries.
use vstd::prelude::*;

verus! {

#[verifier::external_body]
#[inline(always)]
pub fn encode_binary64(x: f64) -> (r: u64)
    ensures r == f64_to_bits(x),
{
    x.to_bits()
}

#[verifier::external_body]
#[inline(always)]
pub fn decode_binary64(x: u64) -> (r: f64)
    ensures f64_to_bits(r) == x,
{
    f64::from_bits(x)
}

#[verifier::external_body]
#[inline(always)]
pub fn encode_binary32(x: f32) -> (r: u32)
    ensures r == f32_to_bits(x),
{
    x.to_bits()
}

#[verifier::external_body]
#[inline(always)]
pub fn decode_binary32(x: u32) -> (r: f32)
    ensures f32_to_bits(r) == x,
{
    f32::from_bits(x)
}

}
