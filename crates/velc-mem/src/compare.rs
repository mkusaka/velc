//! Compare exactly the unsigned byte difference at the smallest unequal index.
#[cfg(verus_keep_ghost)]
use super::supported;
use super::{platform, raw, Span};
#[cfg(verus_keep_ghost)]
use crate::lanes::byte_mark;
#[cfg(target_arch = "aarch64")]
use crate::lanes::first_or_end;
use crate::lanes::{first_byte as first_lane, first_byte_from};
use vstd::prelude::*;

verus! {
pub(super) open spec fn eq(c: &Span, i: int) -> bool {
    (c.image())(c.d()+i).bits == (c.image())(c.s()+i).bits
}

pub(super) open spec fn prefix(c: &Span, n: int) -> bool {
    forall |i: int| 0 <= i < n ==> #[trigger] eq(c, i)
}

pub(super) open spec fn result(c: &Span, r: i32) -> bool {
    (r == 0 && prefix(c, c.n as int)) ||
    (exists |i: int| 0 <= i < c.n && prefix(c, i) && !eq(c, i) &&
         r == (c.image())(c.d()+i).bits as int - (c.image())(c.s()+i).bits as int)
}

/// Byte p of each range.
#[inline(always)]
unsafe fn both(c: &Span, p: usize) -> (r: (u8, u8))
    requires c.compares(), p < c.n
    ensures r.0 == (c.image())(c.d() + p).bits, r.1 == (c.image())(c.s() + p).bits
{
    // SAFETY: both bytes are readable.
    unsafe { (observed(c, p, true), observed(c, p, false)) }
}

/// Two bytes of each range, combined so that equal bytes give zero.
///
/// Trusted, as are the two below: the loads, and that the first byte is the lowest one.
#[verifier::external_body]
#[inline(always)]
unsafe fn odd2(c: &Span, p: usize) -> (x: u16)
    requires c.compares(), p + 2 <= c.n
    ensures forall |j: u16| j < 2 ==> (#[trigger] eq(c, p + j) == ((x >> (8 * j)) & 0xff == 0))
{
    // SAFETY: both windows are readable.
    unsafe { raw::odd2(c.dst.add(p), c.src.add(p)) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn odd4(c: &Span, p: usize) -> (x: u32)
    requires c.compares(), p + 4 <= c.n
    ensures forall |j: u32| j < 4 ==> (#[trigger] eq(c, p + j) == ((x >> (8 * j)) & 0xff == 0))
{
    // SAFETY: both windows are readable.
    unsafe { raw::odd4(c.dst.add(p), c.src.add(p)) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn odd8(c: &Span, p: usize) -> (x: u64)
    requires c.compares(), p + 8 <= c.n
    ensures forall |j: u64| j < 8 ==> (#[trigger] eq(c, p + j) == ((x >> (8 * j)) & 0xff == 0))
{
    // SAFETY: both windows are readable.
    unsafe { raw::odd8(c.dst.add(p), c.src.add(p)) }
}

/// Which of 16 bytes differ.
///
/// Trusted: the mask of the machine, with four bits for each byte.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn odd16(c: &Span, p: usize) -> (x: u64)
    requires c.compares(), p + 16 <= c.n
    ensures forall |j: int| 0 <= j < 16 ==> (#[trigger] eq(c, p + j) == !byte_mark(x, j))
{
    // SAFETY: both windows are readable.
    unsafe { raw::odd16(c.dst.add(p), c.src.add(p)) }
}

/// Which of 16 bytes differ.
///
/// Trusted: the mask of the machine, with one bit for each byte.
#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn odd16(c: &Span, p: usize) -> (x: u16)
    requires c.compares(), p + 16 <= c.n
    ensures forall |j: u16| j < 16 ==> (#[trigger] eq(c, p + j) == ((x >> j) & 1 == 0))
{
    // SAFETY: both windows are readable.
    unsafe { raw::odd16(c.dst.add(p), c.src.add(p)) }
}

/// The first of w bytes that differs, or w.
spec fn earliest(c: &Span, p: int, w: int, r: int) -> bool {
    0 <= r <= w && (forall |i: int| p <= i < p + r ==> #[trigger] eq(c, i)) && (r < w ==> !eq(c, p + r))
}

#[inline(always)]
unsafe fn block2(c: &Span, p: usize) -> (r: usize)
    requires c.compares(), p + 2 <= c.n
    ensures earliest(c, p as int, 2, r as int)
{
    broadcast use vstd::std_specs::bits::axiom_u16_trailing_zeros;
    let x = unsafe { odd2(c, p) };
    let r = (x.trailing_zeros() / 8) as usize;
    proof {
        let t = x.trailing_zeros() as u16;
        assert(eq(c, p + 0u16) == ((x >> (8 * 0u16)) & 0xff == 0));
        assert forall |i: int| p <= i < p + r implies #[trigger] eq(c, i) by {
            let j = (i - p) as u16;
            assert(eq(c, p + j) == ((x >> (8 * j)) & 0xff == 0));
            assert((x >> (8 * j)) & 0xff == 0) by (bit_vector) requires 8 * j + 8 <= t, t <= 16, x << sub(16, t) == 0;
        }
        if r < 2 {
            assert((x >> (8 * (t / 8))) & 0xff != 0) by (bit_vector) requires t < 16, (x >> t) & 1 == 1;
            assert(eq(c, p + (t / 8)) == ((x >> (8 * (t / 8))) & 0xff == 0));
        }
    }
    r
}

#[inline(always)]
unsafe fn block4(c: &Span, p: usize) -> (r: usize)
    requires c.compares(), p + 4 <= c.n
    ensures earliest(c, p as int, 4, r as int)
{
    broadcast use vstd::std_specs::bits::axiom_u32_trailing_zeros;
    let x = unsafe { odd4(c, p) };
    let r = (x.trailing_zeros() / 8) as usize;
    proof {
        let t = x.trailing_zeros();
        assert forall |i: int| p <= i < p + r implies #[trigger] eq(c, i) by {
            let j = (i - p) as u32;
            assert(eq(c, p + j) == ((x >> (8 * j)) & 0xff == 0));
            assert((x >> (8 * j)) & 0xff == 0) by (bit_vector) requires 8 * j + 8 <= t, t <= 32, x << sub(32, t) == 0;
        }
        if r < 4 {
            assert((x >> (8 * (t / 8))) & 0xff != 0) by (bit_vector) requires t < 32, (x >> t) & 1 == 1;
            assert(eq(c, p + (t / 8)) == ((x >> (8 * (t / 8))) & 0xff == 0));
        }
    }
    r
}

#[inline(always)]
unsafe fn block8(c: &Span, p: usize) -> (r: usize)
    requires c.compares(), p + 8 <= c.n
    ensures earliest(c, p as int, 8, r as int)
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let x = unsafe { odd8(c, p) };
    let r = (x.trailing_zeros() / 8) as usize;
    proof {
        let t = x.trailing_zeros() as u64;
        assert forall |i: int| p <= i < p + r implies #[trigger] eq(c, i) by {
            let j = (i - p) as u64;
            assert(eq(c, p + j) == ((x >> (8 * j)) & 0xff == 0));
            assert((x >> (8 * j)) & 0xff == 0) by (bit_vector) requires 8 * j + 8 <= t, t <= 64, x << sub(64, t) == 0;
        }
        if r < 8 {
            assert((x >> (8 * (t / 8))) & 0xff != 0) by (bit_vector) requires t < 64, (x >> t) & 1 == 1;
            assert(eq(c, p + (t / 8)) == ((x >> (8 * (t / 8))) & 0xff == 0));
        }
    }
    r
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn block16(c: &Span, p: usize) -> (r: usize)
    requires c.compares(), p + 16 <= c.n
    ensures earliest(c, p as int, 16, r as int)
{
    let x = unsafe { odd16(c, p) };
    let r = first_or_end(x);
    proof {
        assert forall |i: int| p <= i < p + r implies #[trigger] eq(c, i) by {
            assert(!byte_mark(x, i - p));
            assert(eq(c, p + (i - p)));
        }
        if r < 16 { assert(eq(c, p + r) == !byte_mark(x, r as int)); }
    }
    r
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn block16(c: &Span, p: usize) -> (r: usize)
    requires c.compares(), p + 16 <= c.n
    ensures earliest(c, p as int, 16, r as int)
{
    broadcast use vstd::std_specs::bits::axiom_u16_trailing_zeros;
    let x = unsafe { odd16(c, p) };
    let t = x.trailing_zeros();
    proof {
        assert forall |i: int| p <= i < p + t implies #[trigger] eq(c, i) by {
            let j = (i - p) as u16;
            assert((x >> j) & 1 == 0);
            assert(eq(c, p + j));
        }
        if t < 16 { assert(eq(c, p + (t as u16)) == ((x >> (t as u16)) & 1 == 0)); }
    }
    t as usize
}

/// The first of w bytes that differs, or w.
#[inline(always)]
unsafe fn block(c: &Span, p: usize, w: usize) -> (r: usize)
    requires c.compares(), p + w <= c.n, w == 1 || w == 2 || w == 4 || w == 8 || w == 16,
    ensures earliest(c, p as int, w as int, r as int)
{
    // SAFETY: the same windows.
    unsafe {
        if w == 1 {
            let (x, y) = both(c, p);
            if x == y { 1 } else { 0 }
        } else if w == 2 { block2(c, p) }
        else if w == 4 { block4(c, p) }
        else if w == 8 { block8(c, p) }
        else { block16(c, p) }
    }
}

/// One byte of one of the ranges, whatever the C caller has in it.
///
/// Trusted: one load.
#[verifier::external_body]
#[inline(always)]
unsafe fn observed(c: &Span, p: usize, left: bool) -> (v: u8)
    requires p < c.n, (c.mem@.readable())((if left { c.d() } else { c.s() }) + p),
        (if left { c.d() } else { c.s() }) + p <= usize::MAX,
    ensures v == (c.image())((if left { c.d() } else { c.s() }) + p).bits,
{
    let a = if left { c.dst.cast_const() } else { c.src };
    // SAFETY: the byte is readable.
    unsafe { raw::sample_byte!(a.add(p)) }
}

/// The mask has one bit for each of 64 bytes, set if they differ.
spec fn odd_bits(c: &Span, p: int, bits: u64) -> bool {
    forall |j: u32| j < 64 ==> (#[trigger] eq(c, p + j) == (((bits >> j) & 1u64) == 0))
}

/// Trusted: the mask of the machine.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn read_mask64(c: &Span, p: usize, _isa: u8) -> (bits: u64)
    requires c.compares(), p + 64 <= c.n
    ensures odd_bits(c, p as int, bits)
{
    // SAFETY: both windows are readable.
    unsafe { raw::odd64(c.dst.add(p), c.src.add(p)) }
}

/// Trusted: the mask of AVX-512.
#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn zmm_mask(c: &Span, p: usize) -> (bits: u64)
    requires c.compares(), p + 64 <= c.n, supported(2)
    ensures odd_bits(c, p as int, bits)
{
    // SAFETY: both windows are readable, and the processor has the instructions.
    unsafe { raw::zmm_odd64(c.dst.add(p), c.src.add(p)) }
}

/// Trusted: two masks of AVX2, whose bits are set where the bytes are equal.
#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn ymm_masks(c: &Span, p: usize) -> (r: (u32, u32))
    requires c.compares(), p + 64 <= c.n, supported(1)
    ensures forall |j: u32| j < 32 ==> (#[trigger] eq(c, p + j) == ((r.0 >> j) & 1 == 1)),
        forall |j: u32| j < 32 ==> (#[trigger] eq(c, p + 32 + j) == ((r.1 >> j) & 1 == 1)),
{
    // SAFETY: both windows are readable, and the processor has the instructions.
    unsafe { raw::ymm_same64(c.dst.add(p), c.src.add(p)) }
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn read_mask64(c: &Span, p: usize, isa: u8) -> (bits: u64)
    requires c.compares(), p + 64 <= c.n, isa <= 2, supported(isa)
    ensures odd_bits(c, p as int, bits)
{
    if isa == 2 {
        unsafe { zmm_mask(c, p) }
    } else if isa == 1 {
        let (lo, hi) = unsafe { ymm_masks(c, p) };
        let r = !((lo as u64) | ((hi as u64) << 32));
        proof {
            assert forall |j: u32| j < 64 implies (#[trigger] eq(c, p + j) == (((r >> j) & 1u64) == 0)) by {
                if j < 32 {
                    assert(((r >> j) & 1u64 == 0) == ((lo >> j) & 1 == 1)) by (bit_vector)
                        requires j < 32, r == !((lo as u64) | ((hi as u64) << 32));
                } else {
                    let k = (j - 32) as u32;
                    assert(((r >> j) & 1u64 == 0) == ((hi >> k) & 1 == 1)) by (bit_vector)
                        requires 32 <= j < 64, k == sub(j, 32), r == !((lo as u64) | ((hi as u64) << 32));
                    assert(eq(c, p + 32 + k) == ((hi >> k) & 1 == 1));
                }
            }
        }
        r
    } else {
        // SAFETY: four groups of the window.
        let a = unsafe { odd16(c, p) };
        let m0 = a as u64;
        let b = unsafe { odd16(c, p + 16) };
        let m1 = b as u64;
        let d = unsafe { odd16(c, p + 32) };
        let m2 = d as u64;
        let e = unsafe { odd16(c, p + 48) };
        let m3 = e as u64;
        let r = joined(m0, m1, m2, m3);
        proof {
            assert forall |j: u32| j < 64 implies (#[trigger] eq(c, p + j) == (((r >> j) & 1u64) == 0)) by {
                let k = (j % 16) as u16;
                let part = if j < 16 { a } else if j < 32 { b } else if j < 48 { d } else { e };
                let first = p + (j / 16) * 16;
                assert(first + k == p + j);
                assert(eq(c, first + k) == ((part >> k) & 1 == 0));
                assert(((r >> j) & 1u64 == 0) == ((part >> k) & 1 == 0)) by (bit_vector)
                    requires j < 64, k == j % 16,
                        part == if j < 16 { a } else if j < 32 { b } else if j < 48 { d } else { e },
                        r == a as u64 | ((b as u64) << 16) | ((d as u64) << 32) | ((e as u64) << 48);
            }
        }
        r
    }
}

/// Four masks of 16 bytes in the order of the bytes.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn joined(m0: u64, m1: u64, m2: u64, m3: u64) -> (r: u64)
    ensures r == m0 | (m1 << 16) | (m2 << 32) | (m3 << 48)
{
    m0 | (m1 << 16) | (m2 << 32) | (m3 << 48)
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
    requires c.compares(), p+64<=c.n,isa<=2,supported(isa),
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

/// Trusted: the machine loads both groups and combines all their differences.
#[verifier::external_body]
#[inline(always)]
unsafe fn equal_group(c: &Span, p: usize, isa: u8) -> (r: bool)
    requires c.compares(), p + 128 <= c.n, isa <= 2, supported(isa),
    ensures r ==> forall |i:int| p <= i < p + 128 ==> #[trigger] eq(c, i),
{
    // SAFETY: ISA selection is checked by the verified caller.
    unsafe { raw::equal128(c.dst.add(p), c.src.add(p), isa) }
}

#[inline(always)]
unsafe fn difference(c: &Span, p: usize) -> (r: i32)
    requires c.compares(), p < c.n, prefix(c, p as int), !eq(c, p as int),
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
    requires c.compares(), w == 4 || w == 8, w <= c.n <= 2 * w,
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
    requires c.compares(), c.n < 16,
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
        invariant c.compares(), p <= c.n, prefix(c, p as int),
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
    requires c.compares()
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
            invariant c.compares(), p <= c.n, prefix(c, p as int), isa <= 2, supported(isa),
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
            invariant c.compares(), p <= c.n, prefix(c, p as int), isa <= 2, supported(isa),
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
        invariant c.compares(), p <= c.n, prefix(c, p as int),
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
        invariant c.compares(), p <= c.n, prefix(c, p as int),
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
    (c.image())(c.s() + pos).bits == byte
}

pub(super) open spec fn absent(c: &Span, from: int, end: int, byte: u8) -> bool {
    forall |i:int| from <= i < end ==> #[trigger] hit(c, i, byte) == false
}

/// Every byte before index i, which is in the range, is another one.
pub(super) open spec fn sought(c: &Span, i: int, byte: u8) -> bool {
    0 <= i < c.n && absent(c, 0, i, byte)
}

/// What a search needs: the range can be read up to the first such byte. As in C, the
/// caller need not have more, so it may give a size that is too large.
pub(super) open spec fn searches(c: &Span, byte: u8) -> bool {
    forall |i: int| #[trigger] sought(c, i, byte) ==>
        0 < c.s() + i < usize::MAX && (c.mem@.readable())(c.s() + i)
}

/// Bytes of a 16-byte aligned block from an address to the end of the block.
spec fn room(address: int) -> int { 16 - address % 16 }

/// Wrapping pointer arithmetic can name the start of a block before the C object.
#[verifier::external_body]
#[inline(always)]
fn search_block(s: *const u8, p: usize, left: usize) -> (block: *const u8)
    requires s@.addr + p <= usize::MAX, left <= s@.addr + p,
    ensures block@.addr == s@.addr + p - left, block@.provenance == s@.provenance,
{
    s.wrapping_add(p).wrapping_sub(left)
}

/// The Arm mask takes either a wholly readable block or one readable byte in an aligned block.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn arm_key_mask(at: *const u8, key: u8, Ghost(lane): Ghost<Option<int>>,
    Tracked(m): Tracked<&crate::key_read::KeyRead<'_>>) -> (mask: u64)
    requires match lane {
        Some(j) => 0 <= j < 16 && at@.addr % 16 == 0 && m.key_reads(at@.addr + j),
        None => forall |j: int| 0 <= j < 16 ==> #[trigger] m.key_reads(at@.addr + j),
    },
    ensures forall |j: int| 0 <= j < 16 && m.key_reads(at@.addr + j) ==>
        #[trigger] byte_mark(mask, j) == (m.key_value(at@.addr + j) == key),
        mask == 0 <==> forall |j: int| 0 <= j < 16 ==> !#[trigger] byte_mark(mask, j),
{
    // SAFETY: the witness grants the complete load or establishes page locality.
    unsafe { raw::mask_key_bytes!(at, key) }
}

/// Match the lanes of the aligned block beginning `left` bytes before p.
#[inline(always)]
unsafe fn key_marks(c: &Span, p: usize, left: usize, byte: u8) -> (mask: u64)
    requires left < 16, (c.s() + p - left) % 16 == 0, (c.mem@.readable())(c.s() + p),
        left <= c.s() + p <= usize::MAX, (c.s() + p - left) % 4096 <= 4080,
    ensures forall |j: int| 0 <= j < 16 && (c.mem@.readable())(c.s() + (p - left) + j) ==>
        #[trigger] byte_mark(mask, j) == hit(c, p - left + j, byte)
{
    let block = search_block(c.src, p, left);
    let tracked loan = crate::key_read::KeyRead::Span { memory: c.mem.borrow() };
    proof { assert(loan.key_reads(block@.addr + left)); }
    #[cfg(target_arch = "aarch64")]
    let mask = unsafe { arm_key_mask(block, byte, Ghost(Some(left as int)), Tracked(&loan)) };
    #[cfg(target_arch = "x86_64")]
    let mask = unsafe { crate::lanes::borrowed_key_mask::<false>(block, byte, Ghost(left as int), Tracked(&loan)) };
    mask
}

/// The bytes are looked at in order, and one that is not the wanted one lets the next
/// one be read.
proof fn absent_marks(c: &Span, byte: u8, mask: u64, first: int, from: int, to: int)
    requires searches(c, byte), 0 <= from, first <= from <= to <= first + 16, to <= c.n,
        absent(c, 0, from, byte),
        forall |j: int| 0 <= j < 16 && (c.mem@.readable())(c.s() + first + j) ==>
            #[trigger] byte_mark(mask, j) == hit(c, first + j, byte),
        forall |j: int| from - first <= j < to - first ==> !#[trigger] byte_mark(mask, j),
    ensures absent(c, 0, to, byte),
        to < c.n && to < first + 16 && byte_mark(mask, to - first) ==> hit(c, to, byte)
    decreases to - from
{
    if from < to {
        assert(sought(c, from, byte));
        assert(!byte_mark(mask, from - first));
        absent_marks(c, byte, mask, first, from + 1, to);
    } else if to < c.n {
        assert(sought(c, to, byte));
    }
}

/// Pass over the rest of the aligned block that holds p.
#[inline(always)]
unsafe fn absent_in_block(c: &Span, p: usize, byte: u8) -> (r: usize)
    requires searches(c, byte), p < c.n, absent(c, 0, p as int, byte),
    ensures r <= room(c.s() + p), p + r <= c.n, absent(c, 0, p + r, byte),
        r < room(c.s() + p) && p + r < c.n ==> hit(c, p + r, byte),
{
    proof { assert(sought(c, p as int, byte)); }
    let left = (c.src.addr() + p) % 16;
    let ghost first = p - left;
    proof { assert(((c.s() + first) % 4096) % 16 == 0); }
    // SAFETY: the block holds byte p.
    let mask = unsafe { key_marks(c, p, left, byte) };
    let r = first_byte_from(mask, left);
    let r = if r < c.n - p { r } else { c.n - p };
    proof { absent_marks(c, byte, mask, first, p as int, p + r); }
    r
}

/// As absent_in_block for a whole block inside the span.
#[inline(always)]
unsafe fn absent16(c: &Span, p: usize, byte: u8) -> (r: usize)
    requires searches(c, byte), p + 16 <= c.n, (c.s() + p) % 16 == 0, absent(c, 0, p as int, byte),
    ensures r <= 16, absent(c, 0, p + r, byte), r < 16 ==> hit(c, p + r, byte),
{
    proof { assert(sought(c, p as int, byte)); }
    proof { assert(((c.s() + p) % 4096) % 16 == 0); }
    // SAFETY: the block starts with byte p.
    let mask = unsafe { key_marks(c, p, 0, byte) };
    let r = first_lane(mask);
    proof { absent_marks(c, byte, mask, p as int, p as int, p + r); }
    r
}

/// The blocks are read in order and none after the first equal byte, so that a
/// span that is only readable up to that byte is enough, as in C.
#[inline(always)]
unsafe fn skip_absent(c: &Span, byte: u8) -> (r: usize)
    requires searches(c, byte)
    ensures r <= c.n, absent(c, 0, r as int, byte), r < c.n ==> hit(c, r as int, byte),
{
    if c.n == 0 { return 0; }
    let whole = 16 - (c.src as usize) % 16;
    // SAFETY: the span has a first byte.
    let mut p = unsafe { absent_in_block(c, 0, byte) };
    if p < whole { return p; }
    while c.n - p >= 16
        invariant searches(c, byte), p <= c.n, (c.s() + p) % 16 == 0, absent(c, 0, p as int, byte),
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
/// A block load may read later lanes, but the result ignores them after the first match.
#[inline(always)]
pub(super) unsafe fn first_byte(c: &Span, byte: u8) -> (r: usize)
    requires searches(c, byte)
    ensures r <= c.n, absent(c, 0, r as int, byte),
            r < c.n ==> hit(c, r as int, byte)
{
    // SAFETY: the same span; nothing after the first equal byte is needed.
    let mut i = unsafe { skip_absent(c, byte) };
    if cfg!(target_arch = "x86_64") { return i; }
    while i < c.n
        invariant searches(c, byte), i <= c.n, absent(c, 0, i as int, byte),
        decreases c.n - i,
    {
        proof { assert(sought(c, i as int, byte)); }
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
    requires c.reads(c.s())
    ensures r <= c.n, absent(c, r as int, c.n as int, byte),
{
    let _ = byte;
    c.n
}

/// All 16 bytes of this reverse-search window are readable.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn group_absent(c: &Span, p: usize, byte: u8) -> (r: bool)
    requires c.reads(c.s()), p + 16 <= c.n,
    ensures r == absent(c, p as int, p + 16, byte),
{
    let block = search_block(c.src, p, 0);
    let tracked loan = crate::key_read::KeyRead::Span { memory: c.mem.borrow() };
    proof {
        assert forall |j: int| 0 <= j < 16 implies #[trigger] loan.key_reads(block@.addr + j) by {
            assert((c.mem@.readable())(c.s() + p + j));
        }
    }
    let mask = unsafe { arm_key_mask(block, byte, Ghost(None), Tracked(&loan)) };
    proof {
        assert forall |j: int| 0 <= j < 16 implies
            #[trigger] byte_mark(mask, j) == hit(c, p + j, byte) by {
            assert(loan.key_reads(block@.addr + j));
        }
        if mask == 0 {
            assert forall |k: int| p <= k < p + 16 implies !#[trigger] hit(c, k, byte) by {
                assert(!byte_mark(mask, k - p));
            }
            assert(absent(c, p as int, p + 16, byte));
        } else if absent(c, p as int, p + 16, byte) {
            assert forall |j: int| 0 <= j < 16 implies !#[trigger] byte_mark(mask, j) by {
                assert(!hit(c, p + j, byte));
            }
            assert(mask == 0);
        }
    }
    mask == 0
}

/// As skip_absent from the end, without a claim about the byte before the result.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn skip_absent_back(c: &Span, byte: u8) -> (r: usize)
    requires c.reads(c.s())
    ensures r <= c.n, absent(c, r as int, c.n as int, byte),
{
    let mut i = c.n;
    while i >= 16
        invariant c.reads(c.s()), i <= c.n, absent(c, i as int, c.n as int, byte),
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
    requires c.reads(c.s())
    ensures r <= c.n,
        r == c.n ==> absent(c, 0, c.n as int, byte),
        r < c.n ==> hit(c, r as int, byte) && absent(c, r + 1, c.n as int, byte),
{
    // SAFETY: the same span.
    let mut i = unsafe { skip_absent_back(c, byte) };
    while i > 0
        invariant c.reads(c.s()), i <= c.n, absent(c, i as int, c.n as int, byte),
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
