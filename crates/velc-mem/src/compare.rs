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

#[inline(always)]
pub(super) unsafe fn compare_bytes(c: &Span) -> (r: i32)
    ensures result(c, r),
{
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

/// Return the length only as a sentinel, never as a load address.
/// On a hit no observation is made beyond the first matching byte.
#[inline(always)]
pub(super) unsafe fn first_byte(c: &Span, byte: u8) -> (r: usize)
    ensures r <= c.n, absent(c, 0, r as int, byte),
            r < c.n ==> hit(c, r as int, byte)
{
    let mut i = 0usize;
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

#[inline(always)]
pub(super) unsafe fn last_byte(c: &Span, byte: u8) -> (r: usize)
    ensures r <= c.n,
        r == c.n ==> absent(c, 0, c.n as int, byte),
        r < c.n ==> hit(c, r as int, byte) && absent(c, r + 1, c.n as int, byte),
{
    let mut i = c.n;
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
