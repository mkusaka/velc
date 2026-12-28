//! IEEE binary32/binary64 representation operations.
//! These functions do not perform floating-point arithmetic.
use vstd::prelude::*;

verus! {

#[inline(always)]
pub fn abs64(x: u64) -> (r: u64)
    ensures r >> 63 == 0, r % 9223372036854775808 == x % 9223372036854775808
{
    let r = x & 0x7fffffffffffffff;
    assert(((x & 0x7fffffffffffffffu64) >> 63) == 0 && (x & 0x7fffffffffffffffu64) % 9223372036854775808u64 == x % 9223372036854775808u64) by (bit_vector);
    r
}

#[inline(always)]
pub fn sign_copy64(x: u64, y: u64) -> (r: u64)
    ensures r >> 63 == y >> 63, r % 9223372036854775808 == x % 9223372036854775808
{
    let a = abs64(x);
    let r = a | (y & 0x8000000000000000);
    assert((a >> 63 == 0) ==> (((a | (y & 0x8000000000000000u64)) >> 63) == y >> 63 && (a | (y & 0x8000000000000000u64)) % 9223372036854775808u64 == a % 9223372036854775808u64)) by (bit_vector);
    r
}

#[inline(always)]
pub fn sign64(x: u64) -> (r: i32)
    ensures r == (x >> 63) as i32, 0 <= r <= 1
{
    let s = x >> 63;
    assert((x >> 63) <= 1) by (bit_vector);
    s as i32
}

#[inline(always)]
pub fn finite64(x: u64) -> (r: i32)
    ensures r == if (x >> 52) % 2048 != 2047 { 1i32 } else { 0i32 }
{
    let exp = (x >> 52) & 0x7ff;
    assert(((x >> 52) & 0x7ffu64) == (x >> 52) % 2048u64) by (bit_vector);
    (exp != 0x7ff) as i32
}

#[inline(always)]
pub fn classify64(x: u64) -> (r: i32)
    ensures
        r == if (x >> 52) % 2048 == 0 {
            if x % 4503599627370496 == 0 { 2i32 } else { 3i32 }
        } else if (x >> 52) % 2048 == 2047 {
            if x % 4503599627370496 == 0 { 1i32 } else { 0i32 }
        } else {
            4i32
        }
{
    let exp = (x >> 52) & 0x7ff;
    let significand_is_zero = x & 0xfffffffffffff == 0;
    assert(((x >> 52) & 0x7ffu64) == (x >> 52) % 2048u64) by (bit_vector);
    assert(((x & 0xfffffffffffffu64) == 0) == (x % 4503599627370496u64 == 0)) by (bit_vector);
    match exp {
        0 => if significand_is_zero { 2 } else { 3 },
        0x7ff => if significand_is_zero { 1 } else { 0 },
        _ => 4,
    }
}

#[inline(always)]
pub fn abs32(x: u32) -> (r: u32)
    ensures r >> 31 == 0, r % 2147483648 == x % 2147483648
{
    let r = x & 0x7fffffff;
    assert(((x & 0x7fffffffu32) >> 31) == 0 && (x & 0x7fffffffu32) % 2147483648u32 == x % 2147483648u32) by (bit_vector);
    r
}

#[inline(always)]
pub fn sign_copy32(x: u32, y: u32) -> (r: u32)
    ensures r >> 31 == y >> 31, r % 2147483648 == x % 2147483648
{
    let a = abs32(x);
    let r = a | (y & 0x80000000);
    assert((a >> 31 == 0) ==> (((a | (y & 0x80000000u32)) >> 31) == y >> 31 && (a | (y & 0x80000000u32)) % 2147483648u32 == a % 2147483648u32)) by (bit_vector);
    r
}

#[inline(always)]
pub fn sign32(x: u32) -> (r: i32)
    ensures r == (x >> 31) as i32, 0 <= r <= 1
{
    let s = x >> 31;
    assert((x >> 31) <= 1) by (bit_vector);
    s as i32
}

#[inline(always)]
pub fn finite32(x: u32) -> (r: i32)
    ensures r == if (x >> 23) % 256 != 255 { 1i32 } else { 0i32 }
{
    let exp = (x >> 23) & 0xff;
    assert(((x >> 23) & 0xffu32) == (x >> 23) % 256u32) by (bit_vector);
    (exp != 0xff) as i32
}

#[inline(always)]
pub fn classify32(x: u32) -> (r: i32)
    ensures
        r == if (x >> 23) % 256 == 0 {
            if x % 8388608 == 0 { 2i32 } else { 3i32 }
        } else if (x >> 23) % 256 == 255 {
            if x % 8388608 == 0 { 1i32 } else { 0i32 }
        } else {
            4i32
        }
{
    let exp = (x >> 23) & 0xff;
    let significand_is_zero = x & 0x7fffff == 0;
    assert(((x >> 23) & 0xffu32) == (x >> 23) % 256u32) by (bit_vector);
    assert(((x & 0x7fffffu32) == 0) == (x % 8388608u32 == 0)) by (bit_vector);
    match exp {
        0 => if significand_is_zero { 2 } else { 3 },
        0xff => if significand_is_zero { 1 } else { 0 },
        _ => 4,
    }
}
}
