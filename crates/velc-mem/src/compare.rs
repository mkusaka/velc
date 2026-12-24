//! Compare exactly the unsigned byte difference at the smallest unequal index.
#[cfg(verus_keep_ghost)]
use super::supported;
use super::{platform, raw, Span};
use vstd::prelude::*;

verus! {
pub(super) open spec fn eq(c: &Span, i: int) -> bool {
    (c.mem@)(c.d()+i).bits == (c.mem@)(c.s()+i).bits
}

pub(super) open spec fn prefix(c: &Span, n: int) -> bool {
    forall |i: int| 0 <= i < n ==> #[trigger] eq(c, i)
}

pub(super) open spec fn result(c: &Span, r: i32) -> bool {
    (r == 0 && prefix(c, c.n as int)) ||
    (exists |i: int| 0 <= i < c.n && prefix(c, i) && !eq(c, i) &&
         r == (c.mem@)(c.d()+i).bits as int - (c.mem@)(c.s()+i).bits as int)
}

#[verifier::external_body]
#[inline(always)]
unsafe fn block(c: &Span, p: usize, w: usize) -> (r: usize)
    requires
        p + w <= c.n, w == 1 || w == 2 || w == 4 || w == 8 || w == 16 || w == 64,
    ensures
        r <= w,
        forall |i:int| p <= i < p + r ==> #[trigger] eq(c, i),
        r < w ==> !eq(c, p + r),
{
    // SAFETY: both checked windows are valid for w bytes, reads only.
    unsafe { raw::first(c.dst.add(p), c.src.add(p), w) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn observed(c: &Span, p: usize, left: bool) -> (v: u8)
    requires p < c.n,
    ensures v == (c.mem@)((if left { c.d() } else { c.s() }) + p).bits,
{
    let a = if left { c.dst.cast_const() } else { c.src };
    // SAFETY: the address is a checked observed byte inside the span.
    unsafe { raw::byte(a.add(p)) }
}

// The hardware observation trusts only one lane-mask bit per loaded
// byte pair. Index selection, including the 64 sentinel, is verified below.
#[verifier::external_body]
#[inline(always)]
unsafe fn read_mask64(c: &Span, p: usize, isa: u8) -> (bits:u64)
    requires p + 64 <= c.n, isa <= 2, supported(isa),
    ensures forall |j:u32| j < 64 ==> (#[trigger] eq(c, p + j) == (((bits >> j) & 1u64) == 0)),
{
    unsafe { raw::mismatch64(c.dst.add(p), c.src.add(p), isa) }
}

#[inline(always)]
fn decoded(c: &Span, p: usize, bits:u64) -> (r: usize)
    requires p + 64 <= c.n,
        forall |j:u32| j < 64 ==> (#[trigger] eq(c,p+j) == (((bits>>j)&1u64)==0)),
    ensures
        r <= 64,
        forall |i:int| p <= i < p + r ==> #[trigger] eq(c, i),
        r < 64 ==> !eq(c, p + r),
{
    let _=(c,p);
    let t=bits.trailing_zeros();
    assert(t<=64);
    assert(forall |j:u32| j<t ==> ((#[trigger] (bits>>j)) & 1u64)==0);
    assert forall |i:int| p<=i<p+t implies #[trigger] eq(c,i) by {
        let j=(i-p) as u32;
        assert(j<t);
        assert(eq(c,p+j) == (((bits>>j)&1u64)==0));
    }
    if t<64 {
        assert(((bits>>t)&1u64)==1);
        assert(!eq(c,p+t));
    }
    t as usize
}

#[inline(always)]
unsafe fn scan64(c: &Span, p:usize, isa:u8)->(r:usize)
    requires p+64<=c.n,isa<=2,supported(isa),
    ensures r<=64,forall |i:int| p<=i<p+r ==> #[trigger] eq(c,i),
            r<64 ==> !eq(c,p+r),
{
    if isa==2 {
        let bits=unsafe{read_mask64(c,p,2)};
        decoded(c,p,bits)
    } else if isa==1 {
        let bits=unsafe{read_mask64(c,p,1)};
        decoded(c,p,bits)
    } else {
        let bits=unsafe{read_mask64(c,p,0)};
        decoded(c,p,bits)
    }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn equal_group(c: &Span, p: usize, isa: u8) -> (r: bool)
    requires p + 128 <= c.n, isa <= 2, supported(isa),
    ensures r ==> forall |i:int| p <= i < p + 128 ==> #[trigger] eq(c, i),
{
    // SAFETY: ISA selection is checked by the verified caller.
    unsafe { raw::equal128(c.dst.add(p), c.src.add(p), isa) }
}

#[inline(always)]
unsafe fn difference(c: &Span, p: usize) -> (r: i32)
    requires p < c.n, prefix(c, p as int), !eq(c, p as int),
    ensures result(c, r),
{
    // SAFETY: the first unequal byte lies strictly inside both windows.
    let a = unsafe { observed(c, p, true) };
    let b = unsafe { observed(c, p, false) };
    let diff = a as i32 - b as i32;
    proof { assert(result(c, diff)); }
    diff
}

/// Compare two overlapping blocks of w bytes that cover the whole span.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn compare_ends(c: &Span, w: usize) -> (r: i32)
    requires w == 4 || w == 8, w <= c.n <= 2 * w,
    ensures result(c, r),
{
    // SAFETY: both blocks fit, and an index below w is inside the span.
    unsafe {
        let i = block(c, 0, w);
        proof { assert(prefix(c, i as int)); }
        if i < w { return difference(c, i); }
        let p = c.n - w;
        let i = block(c, p, w);
        proof { assert(prefix(c, p + i)); }
        if i < w { return difference(c, p + i); }
    }
    0
}

/// Fewer than 16 bytes. No loop is needed from four bytes on.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn compare_short(c: &Span) -> (r: i32)
    requires c.n < 16,
    ensures result(c, r),
{
    if c.n == 0 { return 0; }
    // SAFETY: the sizes are checked in each branch.
    unsafe {
        if c.n >= 8 { return compare_ends(c, 8); }
        if c.n >= 4 { return compare_ends(c, 4); }
    }
    let mut p = 0usize;
    while p < c.n
        invariant p <= c.n, prefix(c, p as int),
        decreases c.n - p,
    {
        // SAFETY: byte p is inside both windows.
        let i = unsafe { block(c, p, 1) };
        proof { assert(prefix(c, p + i)); }
        if i == 0 { return unsafe { difference(c, p) }; }
        p += 1;
    }
    0
}

#[inline(always)]
pub(super) unsafe fn compare_bytes(c: &Span) -> (r: i32)
    ensures result(c, r),
{
    #[cfg(target_arch = "aarch64")]
    if c.n < 16 {
        // SAFETY: the bound is checked.
        return unsafe { compare_short(c) };
    }
    let mut p = 0usize;
    if c.n >= 64 {
        let isa = platform();
        while c.n - p >= 128
            invariant p <= c.n, prefix(c, p as int), isa <= 2, supported(isa),
            decreases c.n - p,
        {
            // SAFETY: inspect only complete 128-byte groups. A negative
            // result is not used to infer an unequal byte; localize below.
            let all = unsafe { equal_group(c, p, isa) };
            if !all { break; }
            proof { assert(prefix(c, p + 128)); }
            p += 128;
        }
        while c.n - p >= 64
            invariant p <= c.n, prefix(c, p as int), isa <= 2, supported(isa),
            decreases c.n - p,
        {
            // SAFETY: 64 bytes remain in each window and CPU supports isa.
            let i = unsafe { scan64(c, p, isa) };
            proof { assert(prefix(c, p + i)); }
            p += i;
            if i < 64 {
                // SAFETY: localized first differing byte.
                return unsafe { difference(c,p) };
            }
        }
    }
    while c.n - p >= 16
        invariant p <= c.n, prefix(c, p as int),
        decreases c.n - p,
    {
        // SAFETY: complete 16-byte block.
        let i = unsafe { block(c, p, 16) };
        proof { assert(prefix(c, p + i)); }
        p += i;
        if i < 16 {
            // SAFETY: block found an unequal byte within both spans.
            return unsafe { difference(c, p) };
        }
    }
    while p < c.n
        invariant p <= c.n, prefix(c, p as int),
        decreases c.n - p,
    {
        let left = c.n - p;
        // SAFETY: each selected width fits the remaining bytes.
        let (i, w) = if left >= 8 { (unsafe { block(c,p,8) }, 8usize) }
            else if left >= 4 { (unsafe { block(c,p,4) }, 4usize) }
            else if left >= 2 { (unsafe { block(c,p,2) }, 2usize) }
            else { (unsafe { block(c,p,1) }, 1usize) };
        proof { assert(prefix(c, p + i)); }
        p += i;
        if i < w {
            // SAFETY: block found an unequal byte within both spans.
            return unsafe { difference(c, p) };
        }
    }
    0
}
}

verus! {
pub(super) open spec fn hit(c: &Span, pos: int, byte: u8) -> bool {
    (c.mem@)(c.s() + pos).bits == byte
}

pub(super) open spec fn absent(c: &Span, from: int, end: int, byte: u8) -> bool {
    forall |i:int| from <= i < end ==> #[trigger] hit(c, i, byte) == false
}

/// Skip bytes that are not the wanted one, without a claim about the byte at the
/// result. The verified loop of the caller decides there. Zero skips nothing.
#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
unsafe fn skip_absent(c: &Span, byte: u8) -> (r: usize)
    ensures r <= c.n, absent(c, 0, r as int, byte),
{
    let _ = (c, byte);
    0
}

/// Bytes of a 16-byte aligned block from an address to the end of the block.
#[cfg(target_arch = "aarch64")]
spec fn room(address: int) -> int { 16 - address % 16 }

/// Observe the rest of the aligned block that holds p. The bytes of the block
/// outside the span are loaded but do not influence the result.
///
/// Trusted: the mask of the machine gives the earliest equal byte, and an
/// aligned block with one readable byte is readable, because it is in one page.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn absent_in_block(c: &Span, p: usize, byte: u8) -> (r: usize)
    requires p < c.n,
    ensures r <= room(c.s() + p), p + r <= c.n, absent(c, p as int, p + r, byte),
{
    let left = (c.src as usize).wrapping_add(p) % 16;
    // SAFETY: p is readable, so the block is. A wrapping offset is used since
    // the block may start before the object.
    let mask = unsafe { raw::equal_mask16(c.src.wrapping_add(p).wrapping_sub(left), byte) } >> (4 * left);
    let r = if mask == 0 { 16 - left } else { (mask.trailing_zeros() / 4) as usize };
    if r < c.n - p { r } else { c.n - p }
}

/// As absent_in_block for a whole block inside the span.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn absent16(c: &Span, p: usize, byte: u8) -> (r: usize)
    requires p + 16 <= c.n, (c.s() + p) % 16 == 0,
    ensures r <= 16, absent(c, p as int, p + r, byte),
{
    // SAFETY: the block is aligned. Bytes after the first equal byte may be
    // unreadable for the C caller, but they are in the same page as byte p.
    let mask = unsafe { raw::equal_mask16(c.src.wrapping_add(p), byte) };
    if mask == 0 { 16 } else { (mask.trailing_zeros() / 4) as usize }
}

/// The blocks are read in order and none after the first equal byte, so that a
/// span that is only readable up to that byte is enough, as in C.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn skip_absent(c: &Span, byte: u8) -> (r: usize)
    ensures r <= c.n, absent(c, 0, r as int, byte),
{
    if c.n == 0 { return 0; }
    let whole = 16 - (c.src as usize) % 16;
    // SAFETY: the span has a first byte.
    let mut p = unsafe { absent_in_block(c, 0, byte) };
    if p < whole { return p; }
    while c.n - p >= 16
        invariant p <= c.n, (c.s() + p) % 16 == 0, absent(c, 0, p as int, byte),
        decreases c.n - p,
    {
        // SAFETY: a whole aligned block remains and no byte before p is equal.
        let r = unsafe { absent16(c, p, byte) };
        proof { assert(absent(c, 0, p + r, byte)); }
        if r < 16 { return p + r; }
        // A constant step keeps the loaded mask out of the next address.
        p += 16;
    }
    if p < c.n {
        // SAFETY: at least one byte remains.
        let r = unsafe { absent_in_block(c, p, byte) };
        proof { assert(absent(c, 0, p + r, byte)); }
        p += r;
    }
    p
}

/// Return the length only as a sentinel, never as a load address.
/// On a hit no observation is made beyond the first matching byte.
#[inline(always)]
pub(super) unsafe fn first_byte(c: &Span, byte: u8) -> (r: usize)
    ensures r <= c.n, absent(c, 0, r as int, byte),
            r < c.n ==> hit(c, r as int, byte)
{
    // SAFETY: the same span; nothing after the first equal byte is needed.
    let mut i = unsafe { skip_absent(c, byte) };
    while i < c.n
        invariant i <= c.n, absent(c, 0, i as int, byte),
        decreases c.n - i,
    {
        let b = unsafe { observed(c, i, false) };
        if b == byte { return i; }
        proof { assert(absent(c, 0, i + 1, byte)); }
        i += 1;
    }
    c.n
}

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
unsafe fn skip_absent_back(c: &Span, byte: u8) -> (r: usize)
    ensures r <= c.n, absent(c, r as int, c.n as int, byte),
{
    let _ = byte;
    c.n
}

/// Trusted: 16 bytes inside the span are loaded, and the mask is zero exactly
/// if none of them is equal.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn group_absent(c: &Span, p: usize, byte: u8) -> (r: bool)
    requires p + 16 <= c.n,
    ensures r ==> absent(c, p as int, p + 16, byte),
{
    // SAFETY: the whole span is readable for the functions that scan it backward.
    unsafe { raw::equal_mask16(c.src.add(p), byte) == 0 }
}

/// As skip_absent from the end, without a claim about the byte before the result.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn skip_absent_back(c: &Span, byte: u8) -> (r: usize)
    ensures r <= c.n, absent(c, r as int, c.n as int, byte),
{
    let mut i = c.n;
    while i >= 16
        invariant i <= c.n, absent(c, i as int, c.n as int, byte),
        decreases i,
    {
        // SAFETY: 16 bytes remain before i.
        if !unsafe { group_absent(c, i - 16, byte) } { return i; }
        i -= 16;
    }
    i
}

#[inline(always)]
pub(super) unsafe fn last_byte(c: &Span, byte: u8) -> (r: usize)
    ensures r <= c.n,
        r == c.n ==> absent(c, 0, c.n as int, byte),
        r < c.n ==> hit(c, r as int, byte) && absent(c, r + 1, c.n as int, byte),
{
    // SAFETY: the same span.
    let mut i = unsafe { skip_absent_back(c, byte) };
    while i > 0
        invariant i <= c.n, absent(c, i as int, c.n as int, byte),
        decreases i,
    {
        i -= 1;
        let b = unsafe { observed(c, i, false) };
        if b == byte { return i; }
        proof { assert(absent(c, i as int, c.n as int, byte)); }
    }
    c.n
}
}
