//! AArch64 machine operations on 16 bytes of text. LDR is used and not
//! LDP, see raw_aarch64.rs of velc-mem.
use super::super::caller::{Room, Span};
#[cfg(verus_keep_ghost)]
use super::unit_of;
use core::arch::asm;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;

macro_rules! leading {
    ($p:expr, $test:literal) => {{
        let mask: u64;
        // SAFETY: a page is readable as a whole. The other bytes may belong
        // to anything; the compiler does not see the load.
        unsafe {
            asm!("ldr q0, [{p}]", $test, "shrn v0.8b, v0.8h, #4", "fmov {m}, d0",
                 p = in(reg) $p, m = lateout(reg) mask, out("v0") _,
                 options(nostack, readonly, preserves_flags));
        }
        if mask == 0 { 16 } else { (mask.trailing_zeros() / 4) as usize }
    }};
}

verus! {
/// 16 bytes from byte i on are in one page, and those in front of the end are
/// in the array. One of them can be read, so all can be loaded.
pub(super) open spec fn loadable(src:Span<'_,u8>,i:int)->bool {
    i<src.rest().len() && (src.start()+i)%4096<=4080 && (src.rest().len()<src.left() || i+16<=src.left())
}
/// The number r of leading bytes that are plain, at most 16. An end of the
/// array is not plain.
pub(super) open spec fn leads(rest:Seq<u8>,i:int,r:int,text:bool)->bool {
    &&& 0<=r<=16 && i+r<=rest.len()
    &&& forall|k:int| i<=k<i+r ==> 0<(#[trigger] rest[k]) && (text || rest[k]<128)
    &&& r<16 && i+r<rest.len() ==> !text && rest[i+r]>=128
}
/// Number of leading bytes from 1 to 127, at most 16.
#[verifier::external_body]
#[inline(always)]
pub(super) fn ascii(src:&Span<'_,u8>,i:usize)->(r:usize)
    requires loadable(*src,i as int),
    ensures leads(src.rest(),i as int,r as int,false),
{leading!(src.address(i),"cmle v0.16b, v0.16b, #0")}
/// Number of leading bytes that are not zero, at most 16.
#[verifier::external_body]
#[inline(always)]
pub(super) fn text(src:&Span<'_,u8>,i:usize)->(r:usize)
    requires loadable(*src,i as int),
    ensures leads(src.rest(),i as int,r as int,true),
{leading!(src.address(i),"cmeq v0.16b, v0.16b, #0")}

/// The n characters from place `at` on are the bytes from i on, and no others
/// changed.
pub(super) open spec fn widened(now:Seq<MemContents<i32>>,old:Seq<MemContents<i32>>,at:int,rest:Seq<u8>,i:int,n:int)->bool {
    now.len()==old.len() && forall|k:int| 0<=k<now.len() ==> #[trigger] now[k]==
        if at<=k<at+n {MemContents::Init(unit_of(rest[i+k-at]))} else {old[k]}
}
/// Store 16 bytes as 16 words. A byte above 127 becomes 0xdf00 plus the byte,
/// as unit() of lib.rs does: that is its sign extension to 16 bits without
/// bit 13.
#[verifier::external_body]
#[inline(always)]
pub(super) fn widen(to:&mut Room<'_,i32>,at:usize,src:&Span<'_,u8>,i:usize)
    requires at+16<=old(to).all().len(),i+16<=src.rest().len(),
    ensures widened(final(to).all(),old(to).all(),at as int,src.rest(),i as int,16),
{
    // SAFETY: 16 bytes are left, and there is room for 16 words. An array that
    // may be written does not overlap one that nobody changes.
    unsafe {
        asm!("ldr q0, [{p}]", "sshll2 v2.8h, v0.16b, #0", "sshll v0.8h, v0.8b, #0",
             "bic v2.8h, #0x20, lsl #8", "bic v0.8h, #0x20, lsl #8",
             "ushll2 v1.4s, v0.8h, #0", "ushll v0.4s, v0.4h, #0",
             "ushll2 v3.4s, v2.8h, #0", "ushll v2.4s, v2.4h, #0",
             "stp q0, q1, [{d}]", "stp q2, q3, [{d}, #32]",
             p = in(reg) src.address(i), d = in(reg) to.spot(at),
             out("v0") _, out("v1") _, out("v2") _, out("v3") _, options(nostack, preserves_flags));
    }
}
/// As widen for 4 to 15 bytes, with two overlapping windows.
#[verifier::external_body]
#[inline(always)]
pub(super) fn widen_part(to:&mut Room<'_,i32>,at:usize,src:&Span<'_,u8>,i:usize,n:usize)
    requires at+n<=old(to).all().len(),i+n<=src.rest().len(),4<=n<=16,
    ensures widened(final(to).all(),old(to).all(),at as int,src.rest(),i as int,n as int),
{
    let (p, d) = (src.address(i), to.spot(at));
    if n >= 8 {
        // SAFETY: both windows of 8 are inside n.
        unsafe {
            asm!("ldr d0, [{p}]", "ldr d2, [{p}, {t}]",
                 "sshll v0.8h, v0.8b, #0", "sshll v2.8h, v2.8b, #0",
                 "bic v0.8h, #0x20, lsl #8", "bic v2.8h, #0x20, lsl #8",
                 "ushll2 v1.4s, v0.8h, #0", "ushll v0.4s, v0.4h, #0",
                 "ushll2 v3.4s, v2.8h, #0", "ushll v2.4s, v2.4h, #0",
                 "stp q0, q1, [{d}]", "stp q2, q3, [{e}]",
                 p = in(reg) p, d = in(reg) d, t = in(reg) n - 8, e = in(reg) d.add(n - 8),
                 out("v0") _, out("v1") _, out("v2") _, out("v3") _, options(nostack, preserves_flags));
        }
    } else {
        // SAFETY: both windows of 4 are inside n.
        unsafe {
            asm!("ldr s0, [{p}]", "ldr s1, [{p}, {t}]",
                 "sshll v0.8h, v0.8b, #0", "sshll v1.8h, v1.8b, #0",
                 "bic v0.8h, #0x20, lsl #8", "bic v1.8h, #0x20, lsl #8",
                 "ushll v0.4s, v0.4h, #0", "ushll v1.4s, v1.4h, #0",
                 "str q0, [{d}]", "str q1, [{e}]",
                 p = in(reg) p, d = in(reg) d, t = in(reg) n - 4, e = in(reg) d.add(n - 4),
                 out("v0") _, out("v1") _, options(nostack, preserves_flags));
        }
    }
}
}
