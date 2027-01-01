//! In-memory legacy DNS integer encodings. No resolver or transport.
#[cfg(verus_keep_ghost)]
use super::caller::lendable;
use super::caller::{at, bytes};
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write},
};

const _: () = {
    assert!(size_of::<Tracked<&mut PointsTo<[u8; 2]>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<[u8; 4]>>>() == 0);
};
verus! {
#[inline(always)]
pub(super) fn decode16(a:u8,b:u8)->(r:u32)
    ensures r==256*(a as int)+b as int,
{
    256*(a as u32)+(b as u32)
}
#[inline(always)]
pub(super) fn decode32(a:u8,b:u8,c:u8,d:u8)->(r:u32)
    ensures r==0x1000000*(a as int)+0x10000*(b as int)+256*(c as int)+d as int,
{
    0x1000000*(a as u32)+0x10000*(b as u32)+256*(c as u32)+(d as u32)
}
#[inline(always)]
fn encode16(x:u32)->(r:(u8,u8))
    ensures 256*(r.0 as int)+r.1 as int==(x as int)%65536,
        r.0 as u32 == (x >> 8) & 255u32, r.1 as u32 == x & 255u32,
{
    proof {
        assert((x>>8)&255 <= 255) by(bit_vector);
        assert(x&255 <= 255) by(bit_vector);
    }
    let a=((x>>8)&255) as u8;
    let b=(x&255) as u8;
    assert(256*(a as u32)+(b as u32)==x%65536) by(bit_vector)
        requires a as u32==(x>>8)&255, b as u32==x&255;
    (a,b)
}
#[inline(always)]
fn encode32(x:u64)->(r:(u8,u8,u8,u8))
    ensures 0x1000000*(r.0 as int)+0x10000*(r.1 as int)+256*(r.2 as int)+r.3 as int==(x as int)%0x100000000,
        r.0 as u64 == (x >> 24) & 255u64, r.1 as u64 == (x >> 16) & 255u64,
        r.2 as u64 == (x >> 8) & 255u64, r.3 as u64 == x & 255u64,
{
    proof {
        assert((x>>24)&255 <= 255) by(bit_vector);
        assert((x>>16)&255 <= 255) by(bit_vector);
        assert((x>>8)&255 <= 255) by(bit_vector);
        assert(x&255 <= 255) by(bit_vector);
    }
    let a=((x>>24)&255) as u8;
    let b=((x>>16)&255) as u8;
    let c=((x>>8)&255) as u8;
    let d=(x&255) as u8;
    assert(0x1000000*(a as u64)+0x10000*(b as u64)+256*(c as u64)+(d as u64)==x%0x100000000) by(bit_vector)
        requires a as u64==(x>>24)&255, b as u64==(x>>16)&255, c as u64==(x>>8)&255, d as u64==x&255;
    (a,b,c,d)
}
/// # Safety
/// As for `ns_get16`.
#[inline(always)]
unsafe fn load16(p: *const u8) -> u32
    requires lendable(p as *mut u8, 2),
{
    // SAFETY: caller contract.
    let s = unsafe { bytes(p, 2) };
    decode16(*at(s, 0), *at(s, 1))
}
/// # Safety
/// As for `ns_get32`.
#[inline(always)]
unsafe fn load32(p: *const u8) -> u64
    requires lendable(p as *mut u8, 4),
{
    // SAFETY: caller contract.
    let s = unsafe { bytes(p, 4) };
    decode32(*at(s, 0), *at(s, 1), *at(s, 2), *at(s, 3)) as u64
}

/// # Safety
/// The caller lends two writable bytes, not necessarily initialized or word-aligned.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_put16(x: u32, p: *mut u8, Tracked(out): Tracked<&mut PointsTo<[u8; 2]>>)
    requires old(out).ptr() == p as *mut [u8; 2],
    ensures final(out).ptr() == old(out).ptr(), final(out).is_init(),
        final(out).value()[0] as u32 == (x >> 8) & 255u32,
        final(out).value()[1] as u32 == x & 255u32,
{
    let (a, b) = encode16(x);
    ptr_mut_write(p as *mut [u8; 2], Tracked(out), [a, b]);
}

/// # Safety
/// The caller lends four writable bytes, not necessarily initialized or word-aligned.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_put32(x: u64, p: *mut u8, Tracked(out): Tracked<&mut PointsTo<[u8; 4]>>)
    requires old(out).ptr() == p as *mut [u8; 4],
    ensures final(out).ptr() == old(out).ptr(), final(out).is_init(),
        final(out).value()[0] as u64 == (x >> 24) & 255u64,
        final(out).value()[1] as u64 == (x >> 16) & 255u64,
        final(out).value()[2] as u64 == (x >> 8) & 255u64,
        final(out).value()[3] as u64 == x & 255u64,
{
    let (a, b, c, d) = encode32(x);
    ptr_mut_write(p as *mut [u8; 4], Tracked(out), [a, b, c, d]);
}
}
/// # Safety
/// p points to two readable, initialized bytes. No alignment requirement.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_get16(p: *const u8) -> u32 {
    // SAFETY: the same contract.
    unsafe { load16(p) }
}
/// # Safety
/// p points to four readable bytes. The C ABI return is unsigned long (LP64).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_get32(p: *const u8) -> u64 {
    // SAFETY: the same contract.
    unsafe { load32(p) }
}
