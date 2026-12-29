//! In-memory legacy DNS integer encodings. No resolver or transport.
#[cfg(verus_keep_ghost)]
use super::caller::lendable;
use super::caller::{Room, at, bytes};
use vstd::prelude::*;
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
/// As for `ns_put16`.
#[inline(always)]
unsafe fn store16(x: u32, p: *mut u8)
    requires lendable(p, 2),
{
    let (a, b) = encode16(x);
    // SAFETY: caller contract.
    let mut out = unsafe { Room::new(p, 2) };
    out.set(0, a);
    out.set(1, b);
}
/// # Safety
/// As for `ns_put32`.
#[inline(always)]
unsafe fn store32(x: u64, p: *mut u8)
    requires lendable(p, 4),
{
    let (a, b, c, d) = encode32(x);
    // SAFETY: caller contract.
    let mut out = unsafe { Room::new(p, 4) };
    out.set(0, a);
    out.set(1, b);
    out.set(2, c);
    out.set(3, d);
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
/// # Safety
/// p points to two writable bytes. Only the low 16 bits are encoded.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_put16(x: u32, p: *mut u8) {
    // SAFETY: the same contract.
    unsafe { store16(x, p) }
}
/// # Safety
/// p points to four writable bytes. Only the low 32 bits of unsigned long are encoded.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_put32(x: u64, p: *mut u8) {
    // SAFETY: the same contract.
    unsafe { store32(x, p) }
}
