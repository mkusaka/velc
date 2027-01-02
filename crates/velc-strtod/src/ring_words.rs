//! Occupied cells of the decimal ring. The indices are offsets from its head,
//! even when the cells straddle the end of the backing array.
use core::mem::MaybeUninit;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::{
    arithmetic::power::{lemma_pow_adds, lemma_pow_increases, lemma_pow1, pow},
    std_specs::maybe_uninit::MaybeUninitAdditionalSpecFns,
};

use super::{LIMBS, MASK, divide_step, double_step, halve_step};
use crate::float_parse::{CompactSource, digit};

verus! {
pub(crate) type Words = [MaybeUninit<u32>; LIMBS];
pub(crate) const CAP: usize = LIMBS - 3;

pub(crate) open spec fn cell(head: int, offset: int) -> int {
    (head + offset) % LIMBS as int
}

pub(crate) open spec fn occupied(words: Seq<MaybeUninit<u32>>, head: int, len: int) -> bool {
    words.len() == LIMBS && 0 <= head < LIMBS && 0 <= len < LIMBS &&
        forall|i: int| 0 <= i < len ==> (#[trigger] words[cell(head, i)]).as_option().is_some()
}

#[inline(always)]
fn slot(head: usize, offset: usize) -> (i: usize)
    requires head < LIMBS, offset < LIMBS,
    ensures i < LIMBS, i as int == cell(head as int, offset as int),
{
    let at = head + offset;
    let i = at & MASK;
    assert(i == at % 2048 && i < 2048) by (bit_vector) requires i == at & 2047;
    i
}

#[inline(always)]
pub(super) fn load(words: &Words, head: usize, offset: usize, Ghost(len): Ghost<int>) -> (v: u32)
    requires occupied(words@, head as int, len), offset < len,
    ensures words@[cell(head as int, offset as int)].as_option() == Some(v),
{
    let i = slot(head, offset);
    // SAFETY: the occupied-range invariant grants initialization of this cell.
    unsafe { words[i].assume_init() }
}

#[inline(always)]
pub(super) fn store(words: &mut Words, head: usize, offset: usize, v: u32)
    requires head < LIMBS, offset < LIMBS,
    ensures
        final(words)@[cell(head as int, offset as int)].as_option() == Some(v),
        forall|j: int| 0 <= j < LIMBS && j != offset ==>
            #[trigger] final(words)@[cell(head as int, j)] == old(words)@[cell(head as int, j)],
{
    let i = slot(head, offset);
    words[i] = MaybeUninit::new(v);
    assert forall|j: int| 0 <= j < LIMBS && j != offset implies
        #[trigger] words@[cell(head as int, j)] == old(words)@[cell(head as int, j)] by {
        assert(cell(head as int, j) != i);
    }
}

pub(crate) open spec fn word(words: Seq<MaybeUninit<u32>>, head: int, i: int) -> u32 {
    words[cell(head, i)].as_option().unwrap()
}

/// At saturation, musl replaces (a, b) by the one retained cell a | b.
/// Give the signed error before shifting the radix point, in units of b.
#[inline(always)]
fn merge_tail(a:u32,b:u32)->(r:u32)
    requires a<0x40000000,b<0x40000000,
    ensures r==a|b,r<0x40000000,
        -(b as int)<=r*1000000000-(a*1000000000+b)<=b*999999999,
        r==0 <==> a==0 && b==0,
{
    let r=a|b;
    assert(a|b<0x40000000 && a<=a|b && (a|b)-a<=b && ((a|b)==0 <==> a==0 && b==0))
        by(bit_vector) requires a<0x40000000,b<0x40000000;
    r
}

pub(crate) open spec fn filling(words: Seq<MaybeUninit<u32>>, full: int, partial: int) -> bool {
    0 <= full <= CAP && 0 <= partial < 9 && (full == CAP ==> partial == 0) &&
        occupied(words, 0, full + if partial == 0 { 0int } else { 1int }) &&
        (forall|i: int| 0 <= i < full ==> #[trigger] word(words, 0, i) < 1_000_000_000) &&
        (partial > 0 ==> word(words, 0, full) < pow(10, partial as nat))
}

/// The polynomial of the cells and the (unpadded) partial digit group.
pub(super) open spec fn coefficient(words: Seq<MaybeUninit<u32>>, full: int, partial: int) -> int {
    let high = value(words, 0, 0, full);
    if partial == 0 { high } else { high * pow(10, partial as nat) + word(words, 0, full) }
}

/// The saturated coefficient after replacing any nonzero omitted digit by a low bit.
pub(super) open spec fn mark_coefficient(v: int, nonzero: bool) -> int {
    let low = (v % 1_000_000_000) as u32;
    v - low + (low | if nonzero { 1u32 } else { 0u32 })
}

/// Append a significant digit without reading a fresh cell. At the cap,
/// subsequent nonzero digits set the low bit of the last retained cell.
#[inline(always)]
pub(super) fn push(words: &mut Words, full: usize, partial: u32, digit: u32) -> (r: (usize, u32))
    requires filling(old(words)@, full as int, partial as int), digit < 10,
    ensures filling(final(words)@, r.0 as int, r.1 as int),
        full < CAP ==> {
            let prev = if partial == 0 { 0int } else { word(old(words)@, 0, full as int) as int };
            word(final(words)@, 0, full as int) == prev * 10 + digit &&
            r == (if partial == 8 { ((full + 1) as usize, 0u32) } else { (full, (partial + 1) as u32) }) &&
            coefficient(final(words)@, r.0 as int, r.1 as int) ==
                coefficient(old(words)@, full as int, partial as int) * 10 + digit &&
            forall|i: int| 0 <= i < full ==> #[trigger] final(words)@[i] == old(words)@[i]
        },
        full == CAP ==> {
            r == (full, partial) &&
            word(final(words)@, 0, full as int - 1) ==
                (word(old(words)@, 0, full as int - 1) | if digit == 0 { 0u32 } else { 1u32 }) &&
            coefficient(final(words)@, full as int, 0) ==
                mark_coefficient(coefficient(old(words)@, full as int, 0), digit != 0) &&
            forall|i: int| 0 <= i < full - 1 ==> #[trigger] final(words)@[i] == old(words)@[i]
        },
{
    let ghost before = words@;
    if full == CAP {
        if digit != 0 {
            let i = full - 1;
            let a = load(words, 0, i, Ghost(full as int));
            assert(a == word(before, 0, i as int));
            assert(a < 1_000_000_000);
            let v = merge_tail(a, 1);
            assert(v < 1_000_000_000) by (bit_vector) requires a < 1_000_000_000, v == a | 1;
            store(words, 0, i, v);
            assert(word(words@, 0, full as int - 1) == a | 1);
            assert forall|j: int| 0 <= j < full - 1 implies
                #[trigger] words@[j] == before[j] by { assert(cell(0, j) == j); }
            assert forall|j: int| 0 <= j < full implies
                (#[trigger] words@[cell(0, j)]).as_option().is_some() by {
                if j != i { assert(before[cell(0, j)].as_option().is_some()); }
            }
            assert forall|j: int| 0 <= j < full implies
                #[trigger] word(words@, 0, j) < 1_000_000_000 by {
                if j != i { assert(word(before, 0, j) < 1_000_000_000); }
            }
            proof {
                value_frame(before, words@, 0, 0, i as int);
                value_push(before, 0, 0, i as int);
                value_push(words@, 0, 0, i as int);
                let q = coefficient(before, full as int, 0);
                assert(q % 1_000_000_000 == a);
                assert(coefficient(words@, full as int, 0) == q - a + v);
                assert(coefficient(words@, full as int, 0) == mark_coefficient(q, true));
            }
        } else {
            let ghost a = word(before, 0, full as int - 1);
            let ghost q = coefficient(before, full as int, 0);
            let ghost low = (q % 1_000_000_000) as u32;
            assert(a | 0u32 == a && low | 0u32 == low) by (bit_vector);
            assert(0 <= q % 1_000_000_000 < 1_000_000_000);
            assert(mark_coefficient(q, false) == q);
        }
        return (full, partial);
    }
    let a = if partial == 0 { 0 } else { load(words, 0, full, Ghost(full as int + 1)) };
    proof {
        lemma_pow1(10);
        vstd::arithmetic::power::lemma_pow0(10);
        assert(pow(10, 9) == 1_000_000_000) by { reveal_with_fuel(pow, 10); }
        lemma_pow_increases(10, partial as nat + 1, 9);
        lemma_pow_adds(10, partial as nat, 1);
        let p = pow(10, partial as nat);
        let q = pow(10, partial as nat + 1);
        if partial != 0 { assert(word(before, 0, full as int) == a); }
        assert(a < p);
        assert((a as int) * 10 + digit < q) by (nonlinear_arith) requires a < p, digit < 10, q == 10*p;
    }
    let v = a * 10 + digit;
    store(words, 0, full, v);
    assert forall|j: int| 0 <= j < full implies
        #[trigger] words@[j] == before[j] by { assert(cell(0, j) == j); }
    proof {
        let k = full as int;
        assert(word(words@, 0, k) == v);
        value_frame(before, words@, 0, 0, k);
        lemma_pow_adds(10, partial as nat, 1);
        lemma_pow1(10);
        vstd::arithmetic::power::lemma_pow0(10);
        let p = pow(10, partial as nat);
        let h = value(before, 0, 0, k);
        assert(coefficient(before, k, partial as int) == h*p + a);
        assert(h*(p*10) + v == (h*p + a)*10 + digit) by (nonlinear_arith)
            requires v == a*10 + digit;
        if partial == 8 {
            assert(pow(10, 9) == 1_000_000_000) by { reveal_with_fuel(pow, 10); }
            value_push(words@, 0, 0, k);
        }
    }
    assert forall|j: int| 0 <= j < full + 1 implies
        (#[trigger] words@[cell(0, j)]).as_option().is_some() by {
        if j < full { assert(before[cell(0, j)].as_option().is_some()); }
    }
    if partial == 8 {
        assert forall|j: int| 0 <= j < full + 1 implies
            #[trigger] word(words@, 0, j) < 1_000_000_000 by {
            if j < full { assert(word(before, 0, j) < 1_000_000_000); }
        }
        (full + 1, 0)
    } else {
        assert forall|j: int| 0 <= j < full implies
            #[trigger] word(words@, 0, j) < 1_000_000_000 by {
            assert(word(before, 0, j) < 1_000_000_000);
        }
        (full, partial + 1)
    }
}

/// The exact rational n/d is in this cell. Its sticky fact is n > start*d.
pub(super) open spec fn cut_cell(n: int, d: int, start: int, unit: int) -> bool {
    d > 0 && unit > 0 && start*d <= n < (start + unit)*d
}

/// Moving to a coarser aligned cut needs only the old sticky bit and
/// whether any whole finer units precede it in the new cell.
pub(super) proof fn coarsen_cut(n: int, d: int, start: int, unit: int, fine: int, count: int)
    requires 0 <= fine < count, cut_cell(n, d, start + fine*unit, unit),
    ensures cut_cell(n, d, start, count*unit),
        (n > start*d) <==> (fine > 0 || n > (start + fine*unit)*d),
{
    let lower = (start + fine*unit)*d;
    let upper = (start + (fine+1)*unit)*d;
    assert(upper == (start + fine*unit + unit)*d) by (nonlinear_arith)
        requires upper == (start + (fine+1)*unit)*d;
    assert(start*d <= lower && upper <= (start + count*unit)*d && count*unit > 0) by (nonlinear_arith)
        requires 0 <= fine < count, unit > 0, d > 0,
            lower == (start + fine*unit)*d, upper == (start + (fine+1)*unit)*d;
    assert(fine > 0 ==> start*d < lower) by (nonlinear_arith)
        requires unit > 0, d > 0, lower == (start + fine*unit)*d;
}

pub(super) open spec fn up_rank(point: int, head: int) -> int {
    2*(36-point) + if head == 1 { 1int } else { 0int }
}

/// A successful prepend moves the radix by nine. If it does not prepend,
/// the next sweep cannot stall: the head changed from one to at least 2^29.
pub(super) proof fn up_progress(point: int, head: int, after: int, new_head: int)
    requires point <= 27, 0 < head, 0 < new_head,
        after == point + 9 || after == point && head == 1 && new_head >= 536870912,
    ensures 0 <= up_rank(after, new_head) < up_rank(point, head),
{}

/// A leading zero removes a cell, moving the radix by nine. Within the
/// same radix position the first cell is at least halved.
pub(super) proof fn down_progress(point: int, head: int, after: int, new_head: int)
    requires 27 <= after <= point, 0 < head, 0 < new_head,
        after == point - 9 || after == point && new_head <= head / 2,
    ensures after < point || after == point && new_head < head,
{}

#[derive(Clone, Copy)]
pub(super) struct ScaleState {
    pub(super) head: usize,
    pub(super) len: usize,
    pub(super) point: i32,
    pub(super) exponent: i32,
    pub(super) sticky: bool,
    // M111 (FP80-RING-CUT): a scaling pass has replaced a full ring's
    // low cell. Lexical clipping does not set this bit.
    pub(super) merged: Ghost<bool>,
}

pub(super) open spec fn bounded_span(words: Seq<MaybeUninit<u32>>, head: int, len: int) -> bool {
    occupied(words, head, len) &&
        forall|j: int| 0 <= j < len ==> #[trigger] word(words, head, j) < 0x40000000
}

#[inline(always)]
fn prepend(words: &mut Words, head: usize, Ghost(len): Ghost<int>, carry: u32) -> (new_head: usize)
    requires bounded_span(old(words)@, head as int, len), len + 1 < LIMBS, 0 < carry < 0x40000000,
    ensures bounded_span(final(words)@, new_head as int, len + 1),
        word(final(words)@, new_head as int, 0) == carry,
        value(final(words)@, new_head as int, 0, len+1) ==
            carry * pow(1_000_000_000, len as nat) + value(old(words)@, head as int, 0, len),
        forall|j: int| 0 <= j < len ==> #[trigger] final(words)@[cell(new_head as int, j+1)] == old(words)@[cell(head as int, j)],
{
    let prev = head.wrapping_sub(1) & MASK;
    assert(prev == if head == 0 { 2047usize } else { head.wrapping_sub(1) }) by (bit_vector)
        requires head < 2048, prev == head.wrapping_sub(1) & 2047;
    let ghost before = words@;
    store(words, prev, 0, carry);
    assert forall|j: int| 0 <= j < len implies
        #[trigger] words@[cell(prev as int, j+1)] == before[cell(head as int, j)] by {
        assert(cell(prev as int, j+1) == cell(head as int, j));
    }
    assert forall|j: int| 0 <= j <= len implies
        (#[trigger] words@[cell(prev as int, j)]).as_option().is_some() by {
        if j != 0 { assert(before[cell(head as int, j-1)].as_option().is_some()); }
    }
    assert forall|j: int| 0 <= j <= len implies
        #[trigger] word(words@, prev as int, j) < 0x40000000 by {
        if j != 0 { assert(word(before, head as int, j-1) < 0x40000000); }
    }
    proof {
        assert forall|j: int| 1 <= j < len+1 implies
            #[trigger] words@[cell(prev as int, j)] == before[cell(head as int, j-1)] by {
            assert(cell(prev as int, j) == cell(head as int, j-1));
        }
        value_shift(before, words@, head as int, prev as int, 0, 1, len);
    }
    prev
}

/// Make room for a leading carry. The two policies select different
/// representatives at a full ring; neither treats a merged cell as a digit.
#[inline(always)]
fn drop_low(words: &mut Words, head: usize, len: usize, scan: bool) -> (sticky: bool)
    requires bounded_span(old(words)@, head as int, len as int), len >= 2,
    ensures bounded_span(final(words)@, head as int, len as int-1),
        sticky == (!scan && word(old(words)@, head as int, len as int-1) != 0),
        forall|j: int| 0 <= j < len as int-2 ==> #[trigger] word(final(words)@,head as int,j) == word(old(words)@,head as int,j),
        scan ==> word(final(words)@,head as int,len as int-2) ==
            (word(old(words)@,head as int,len as int-2) | word(old(words)@,head as int,len as int-1)),
        !scan ==> final(words)@ == old(words)@,
        !scan ==> value(old(words)@, head as int, 0, len as int) ==
            value(final(words)@, head as int, 0, len as int-1) * 1_000_000_000
                + word(old(words)@, head as int, len as int-1),
        scan ==> value(final(words)@, head as int, 0, len as int-1) ==
            value(old(words)@, head as int, 0, len as int-2) * 1_000_000_000
                + (word(old(words)@, head as int, len as int-2) | word(old(words)@, head as int, len as int-1)),
{
    let i = len-2;
    let b = prefix_cell(words, head, len, i+1);
    let ghost before = words@;
    if !scan {
        proof { value_push(before, head as int, 0, len as int-1); }
        return b != 0;
    }
    let a = prefix_cell(words, head, len, i);
    let v = merge_tail(a, b);
    store(words, head, i, v);
    assert forall|j: int| 0 <= j < len-1 implies
        (#[trigger] words@[cell(head as int, j)]).as_option().is_some() by {
        if j != i { assert(before[cell(head as int, j)].as_option().is_some()); }
    }
    assert forall|j: int| 0 <= j < len-1 implies
        #[trigger] word(words@, head as int, j) < 0x40000000 by {
        if j != i { assert(word(before, head as int, j) < 0x40000000); }
    }
    proof {
        value_frame(before, words@, head as int, 0, i as int);
        value_push(words@, head as int, 0, i as int);
    }
    false
}

/// Remove all trailing zero cells without changing the value at a fixed radix position.
#[inline(always)]
fn trim_low_zeros(words: &Words, head: usize, len: usize) -> (n: usize)
    requires bounded_span(words@, head as int, len as int), len > 0,
    ensures 1 <= n <= len, bounded_span(words@, head as int, n as int),
        n > 1 ==> word(words@, head as int, n as int-1) != 0,
        forall|j:int| n <= j < len ==> #[trigger] word(words@,head as int,j) == 0,
        value(words@, head as int, 0, len as int) ==
            value(words@, head as int, 0, n as int) * pow(1_000_000_000, (len-n) as nat),
{
    proof { vstd::arithmetic::power::lemma_pow0(1_000_000_000); }
    let mut n = len;
    while n > 1 && prefix_cell(words, head, len, n-1) == 0
        invariant bounded_span(words@, head as int, len as int), 1 <= n <= len,
            forall|j:int| n <= j < len ==> #[trigger] word(words@,head as int,j) == 0,
            value(words@, head as int, 0, len as int) ==
                value(words@, head as int, 0, n as int) * pow(1_000_000_000, (len-n) as nat),
        decreases n,
    {
        proof {
            let h = head as int;
            let i = n as int-1;
            let b = 1_000_000_000int;
            assert(word(words@, h, i) == 0);
            value_push(words@, h, 0, i);
            let p = pow(b, (len-n) as nat);
            lemma_pow1(b);
            lemma_pow_adds(b, (len-n) as nat, 1);
            let a = value(words@, h, 0, i);
            let v = value(words@, h, 0, len as int);
            assert(v == a * (p*b)) by (nonlinear_arith)
                requires v == (a*b)*p;
        }
        n -= 1;
    }
    n
}

/// Rebase the exact product by the zero cells removed by the sweep.
proof fn double_value(a: int, b: int, p: int, e: int, trim: nat)
    requires p >= -40_000, e >= -999_971, a*536870912 == b*pow(10, trim),
    ensures binary_magnitude(a, p, e) == binary_magnitude(b, p+trim, e-29),
{
    decimal_rebase(a*536870912, b, p, trim);
    let d = pow(10, (40_000+p) as nat);
    let x = decimal_magnitude(a, p);
    let y = decimal_magnitude(b, p+trim);
    assert(y == x*536870912) by (nonlinear_arith)
        requires x == a*d, y == (a*536870912)*d;
    let k = (1_000_000+e-29) as nat;
    let f = pow(2,k);
    assert(pow(2,29) == 536870912) by { reveal_with_fuel(pow, 30); }
    lemma_pow_adds(2,k,29);
    assert(x*(f*536870912) == y*f) by (nonlinear_arith) requires y == x*536870912;
}

/// The ring keeps one free slot to distinguish head from end.
#[inline(always)]
fn carry_merges(len: usize, carry: u32) -> (r: bool)
    ensures r == (len == LIMBS-1 && carry != 0),
{
    len == LIMBS-1 && carry != 0
}

/// Binary80 uses three base-10^9 cells before the point. The scale is exact
/// until the full ring has to replace its low cell.
pub(super) fn scale_up(words: &mut Words, mut s: ScaleState, scan: bool) -> (r: ScaleState)
    requires bounded_span(old(words)@, s.head as int, s.len as int),
        s.len > 0, word(old(words)@, s.head as int, 0) > 0,
        -16600 <= s.point <= 8235, s.point % 9 == 0, s.exponent == 0,
    ensures bounded_span(final(words)@, r.head as int, r.len as int),
        r.len > 0, word(final(words)@, r.head as int, 0) > 0,
        27 <= r.point <= 8235, r.point % 9 == 0,
        (s.sticky ==> r.sticky), (scan ==> r.sticky == s.sticky),
        !r.merged@ ==> !s.merged@ && magnitude(final(words)@, r) == magnitude(old(words)@, s),
        r.point == 27 ==> word(final(words)@, r.head as int, 0) >= 18,
        -1_000_000 <= r.exponent <= 0,
{
    if s.point > 27 { return s; }
    let mut head_word = load(words, s.head, 0, Ghost(s.len as int));
    assert(word(words@, s.head as int, 0) == head_word);
    let ghost budget = up_rank(s.point as int, head_word as int);
    let ghost sticky = s.sticky;
    let ghost original = magnitude(words@, s);
    let ghost merged = s.merged@;
    while s.point < 27 || s.point == 27 && head_word < 18
        invariant bounded_span(words@, s.head as int, s.len as int), s.len > 0,
            head_word > 0, head_word == word(words@, s.head as int, 0),
            sticky ==> s.sticky, scan ==> s.sticky == sticky,
            !s.merged@ ==> !merged && magnitude(words@, s) == original,
            -16600 <= s.point <= 36, s.point % 9 == 0,
            0 <= up_rank(s.point as int, head_word as int) <= budget <= 33273,
            0 <= -(s.exponent as int) <= 29*(budget-up_rank(s.point as int, head_word as int)),
        decreases up_rank(s.point as int, head_word as int),
    {
        let ghost earlier = s.point;
        let ghost earlier_word = head_word;
        let h = s.head;
        let ghost n = s.len as int;
        let ghost a = value(words@, h as int, 0, n);
        let carry = mul29(words, h, s.len, scan);
        assert(bounded_span(words@, h as int, s.len as int));
        let ghost product = value(words@, h as int, 0, n);
        s.len = trim_low_zeros(words, h, s.len);
        let ghost short = s.len as int;
        let ghost b = value(words@, h as int, 0, short);
        if carry != 0 {
            if carry_merges(s.len, carry) {
                s.sticky |= drop_low(words, h, s.len, scan);
                s.len -= 1;
                s.merged = Ghost(true);
            }
            s.head = prepend(words, h, Ghost(s.len as int), carry);
            s.len += 1;
            s.point += 9;
            head_word = carry;
        } else {
            head_word = load(words, h, 0, Ghost(s.len as int));
        }
        proof {
            up_progress(earlier as int, earlier_word as int, s.point as int, head_word as int);
            if !s.merged@ {
                let base = 1_000_000_000int;
                let delta = (n-short) as nat;
                let q = value(words@, s.head as int, 0, s.len as int);
                let f = pow(base, delta);
                let g = pow(base, short as nat);
                lemma_pow_adds(base, short as nat, delta);
                assert(pow(10,9) == base) by { reveal_with_fuel(pow, 10); }
                vstd::arithmetic::power::lemma_pow_multiplies(10, 9, delta);
                assert(q == b + carry*g);
                assert(a*536870912 == q*f) by (nonlinear_arith)
                    requires a*536870912 == product + carry*(g*f), product == b*f, q == b+carry*g;
                double_value(a, q, earlier as int-9*n, s.exponent as int, 9*delta);
                assert(s.point as int-9*s.len == earlier as int-9*n+9*delta);
            }
        }
        s.exponent -= 29;
    }
    s
}

#[inline(always)]
fn prefix_cell(words: &Words, head: usize, len: usize, i: usize) -> (r: u32)
    requires bounded_span(words@, head as int, len as int),
    ensures r < 0x40000000, r == if i < len { word(words@, head as int, i as int) } else { 0u32 },
{
    if i < len {
        let v = load(words, head, i, Ghost(len as int));
        assert(word(words@, head as int, i as int) == v);
        assert(word(words@, head as int, i as int) < 0x40000000);
        v
    } else { 0 }
}

#[inline(always)]
fn skip_head(head: usize, Ghost(span): Ghost<(Seq<MaybeUninit<u32>>, int)>) -> (next: usize)
    requires bounded_span(span.0, head as int, span.1), span.1 > 0,
    ensures bounded_span(span.0, next as int, span.1 - 1),
        span.1 > 1 ==> word(span.0, next as int, 0) == word(span.0, head as int, 1),
        forall|i:int| 0 <= i < span.1-1 ==> #[trigger] word(span.0,next as int,i) == word(span.0,head as int,i+1),
        word(span.0, head as int, 0) == 0 ==>
            value(span.0, head as int, 0, span.1) == value(span.0, next as int, 0, span.1-1),
{
    let next = slot(head, 1);
    assert(cell(next as int, 0) == cell(head as int, 1));
    assert forall|i: int| 0 <= i < span.1-1 implies
        (#[trigger] span.0[cell(next as int, i)]).as_option().is_some() by {
        assert(cell(next as int, i) == cell(head as int, i+1));
        assert(span.0[cell(head as int, i+1)].as_option().is_some());
    }
    assert forall|i: int| 0 <= i < span.1-1 implies
        #[trigger] word(span.0, next as int, i) < 0x40000000 by {
        assert(cell(next as int, i) == cell(head as int, i+1));
        assert(word(span.0, head as int, i+1) < 0x40000000);
    }
    proof {
        assert forall|j: int| 0 <= j < span.1-1 implies
            #[trigger] span.0[cell(next as int, j)] == span.0[cell(head as int, j+1)] by {
            assert(cell(next as int, j) == cell(head as int, j+1));
        }
        value_shift(span.0, span.0, head as int, next as int, 1, 0, span.1-1);
    }
    next
}

#[inline(always)]
fn append_carry(words: &mut Words, head: usize, len: usize, carry: u32, scan: bool) -> (r: (usize, bool))
    requires bounded_span(old(words)@, head as int, len as int), carry < 0x40000000,
    ensures bounded_span(final(words)@, head as int, r.0 as int),
        r.0 == (if len < LIMBS-1 && carry != 0 { (len+1) as usize } else { len }),
        r.1 == (!scan && len == LIMBS-1 && carry != 0),
        forall|j:int| 0<=j<len && !(scan && len == LIMBS-1 && carry != 0 && j == len as int-1) ==>
            #[trigger] word(final(words)@,head as int,j) == word(old(words)@,head as int,j),
        r.0 == len+1 ==> word(final(words)@,head as int,len as int) == carry,
        scan && len == LIMBS-1 && carry != 0 ==> word(final(words)@,head as int,len as int-1) ==
            (word(old(words)@,head as int,len as int-1) | 1),
        r.0 == len+1 ==> value(final(words)@, head as int, 0, r.0 as int) ==
            value(old(words)@, head as int, 0, len as int) * 1_000_000_000 + carry,
        (r.1 || carry == 0) ==> value(final(words)@, head as int, 0, len as int) ==
            value(old(words)@, head as int, 0, len as int),
        scan && len == LIMBS-1 && carry > 0 ==> value(final(words)@, head as int, 0, len as int) ==
            value(old(words)@, head as int, 0, len as int-1)*1_000_000_000
                + (word(old(words)@, head as int, len as int-1) | 1),
        len == 0 ==> (carry > 0 ==> r.0 == 1 && word(final(words)@, head as int, 0) == carry),
        len > 0 ==> word(final(words)@, head as int, 0) == word(old(words)@, head as int, 0),
{
    if carry == 0 { return (len, false); }
    let merge = carry_merges(len, carry);
    if !scan && merge { return (len, true); }
    let ghost before = words@;
    let i;
    let n;
    let value;
    if merge {
        i = len - 1;
        n = len;
        let tail = load(words, head, i, Ghost(len as int));
        assert(word(before, head as int, i as int) == tail);
        value = merge_tail(tail, 1);
    } else {
        i = len;
        n = len+1;
        value = carry;
    }
    store(words, head, i, value);
    assert forall|j: int| 0 <= j < n implies
        (#[trigger] words@[cell(head as int, j)]).as_option().is_some() &&
        #[trigger] word(words@, head as int, j) < 0x40000000 by {
        if j != i {
            assert(before[cell(head as int, j)].as_option().is_some());
            assert(word(before, head as int, j) < 0x40000000);
        }
    }
    proof {
        value_frame(before, words@, head as int, 0, i as int);
        value_push(words@, head as int, 0, i as int);
    }
    (n, false)
}

#[inline(always)]
fn decimal_shift(rem: i32) -> (r: (u32, u32))
    requires 1 <= rem <= 8,
    ensures r.0 > 0, 0 < r.1 <= 1_000_000_000, r.0 * r.1 == 1_000_000_000,
        r.0 == pow(10, (9-rem) as nat), r.1 == pow(10, rem as nat),
{
    proof { reveal_with_fuel(pow, 10); }
    match rem {
        1 => (100_000_000, 10),
        2 => (10_000_000, 100),
        3 => (1_000_000, 1000),
        4 => (100_000, 10_000),
        5 => (10_000, 100_000),
        6 => (1000, 1_000_000),
        7 => (100, 10_000_000),
        _ => (10, 100_000_000),
    }
}

/// Measure decimal magnitudes on a common grid finer than any input or
/// alignment exponent. This is a ghost integer, not a workspace.
pub(super) open spec fn decimal_magnitude(q: int, exponent: int) -> int {
    q * pow(10, (40_000 + exponent) as nat)
}

proof fn decimal_rebase(a: int, b: int, exponent: int, shift: nat)
    requires exponent >= -40_000, a == b * pow(10, shift),
    ensures decimal_magnitude(a, exponent) == decimal_magnitude(b, exponent+shift),
{
    let p = pow(10, (40_000 + exponent) as nat);
    let d = pow(10, shift);
    lemma_pow_adds(10, (40_000 + exponent) as nat, shift);
    assert(a * p == b * (p*d)) by (nonlinear_arith) requires a == b*d;
}

/// Pad the partial cell and start scaling at a whole radix-10^9 position.
pub(super) fn align(words: &mut Words, full: usize, partial: u32, point: i32, sticky: bool) -> (r: ScaleState)
    requires filling(old(words)@, full as int, partial as int),
        full > 0 || partial > 0, word(old(words)@, 0, 0) > 0,
        -16573 <= point <= 8222,
    ensures bounded_span(final(words)@, r.head as int, r.len as int),
        r.len > 0, word(final(words)@, r.head as int, 0) > 0,
        -16600 <= r.point <= 8235, r.point % 9 == 0, r.exponent == 0, r.sticky == sticky, !r.merged@,
        decimal_magnitude(value(final(words)@, r.head as int, 0, r.len as int), r.point as int - 9*r.len)
            == decimal_magnitude(coefficient(old(words)@, full as int, partial as int), point as int - 9*full - partial),
{
    let ghost original = words@;
    let ghost start_q = coefficient(original, full as int, partial as int);
    let ghost start_exp = point as int - 9*full - partial;
    let mut len = full;
    if partial != 0 {
        let mut place = partial;
        let mut v = load(words, 0, full, Ghost(full as int + 1));
        assert(word(words@, 0, full as int) == v);
        let ghost before = words@;
        let ghost unpadded = v as int;
        proof {
            vstd::arithmetic::power::lemma_pow0(10);
            assert(pow(10, 9) == 1_000_000_000) by { reveal_with_fuel(pow, 10); }
        }
        while place < 9
            invariant partial <= place <= 9, v < pow(10, place as nat),
                pow(10, 9) == 1_000_000_000, full == 0 ==> v > 0,
                v == unpadded * pow(10, (place-partial) as nat),
            decreases 9-place,
        {
            proof {
                lemma_pow1(10);
                lemma_pow_adds(10, place as nat, 1);
                lemma_pow_increases(10, place as nat+1, 9);
                lemma_pow_adds(10, (place-partial) as nat, 1);
                let p = pow(10, (place-partial) as nat);
                assert(v * 10 == unpadded * (p*10)) by (nonlinear_arith) requires v == unpadded*p;
            }
            v *= 10;
            place += 1;
        }
        store(words, 0, full, v);
        len += 1;
        assert forall|i: int| 0 <= i < len implies
            (#[trigger] words@[cell(0, i)]).as_option().is_some() by {
            if i != full { assert(before[cell(0, i)].as_option().is_some()); }
        }
        assert forall|i: int| 0 <= i < len implies
            #[trigger] word(words@, 0, i) < 1_000_000_000 by {
            if i != full { assert(word(before, 0, i) < 1_000_000_000); }
        }
        assert(decimal_magnitude(value(words@, 0, 0, len as int), point as int-9*len)
            == decimal_magnitude(start_q, start_exp)) by {
            let k = full as int;
            value_frame(before, words@, 0, 0, k);
            value_push(words@, 0, 0, k);
            let q = value(words@, 0, 0, len as int);
            let h = value(before, 0, 0, k);
            let p = pow(10, partial as nat);
            let m = pow(10, (9-partial) as nat);
            lemma_pow_adds(10, partial as nat, (9-partial) as nat);
            assert(q == start_q * m) by (nonlinear_arith)
                requires q == h*(p*m)+v, v == unpadded*m, start_q == h*p+unpadded;
            decimal_rebase(q, start_q, point as int-9*len, (9-partial) as nat);
        }
    }
    let mut s = ScaleState { head: 0, len: trim_low_zeros(words, 0, len), point, exponent: 0, sticky, merged: Ghost(false) };
    assert(decimal_magnitude(value(words@, 0, 0, len as int), point as int-9*len)
        == decimal_magnitude(value(words@, 0, 0, s.len as int), point as int-9*s.len)) by {
        assert(pow(10,9) == 1_000_000_000) by { reveal_with_fuel(pow, 10); }
        vstd::arithmetic::power::lemma_pow_multiplies(10, 9, (len-s.len) as nat);
        decimal_rebase(value(words@, 0, 0, len as int), value(words@, 0, 0, s.len as int),
            point as int-9*len, (9*(len-s.len)) as nat);
    }
    // The positive offset is a whole number of radix-10^9 places.
    let rem = (s.point + 16605) % 9;
    if rem != 0 {
        let (power, unit) = decimal_shift(rem);
        let ghost old_exp = s.point as int-9*s.len;
        let ghost dividend = value(words@, 0, 0, s.len as int);
        let carry = div_pass(words, 0, s.len, power, unit, 0);
        let ghost quotient = value(words@, 0, 0, s.len as int);
        if prefix_cell(words, 0, s.len, 0) == 0 {
            s.head = skip_head(0, Ghost((words@, s.len as int)));
            s.len -= 1;
            s.point -= 9;
        }
        assert(value(words@, s.head as int, 0, s.len as int) == quotient);
        let (new_len, _) = append_carry(words, s.head, s.len, carry, false);
        s.len = new_len;
        s.point += 9-rem;
        assert(decimal_magnitude(value(words@, s.head as int, 0, s.len as int), s.point as int-9*s.len)
            == decimal_magnitude(dividend, old_exp)) by {
            let q = value(words@, s.head as int, 0, s.len as int);
            let e = s.point as int-9*s.len;
            if carry == 0 {
                assert(dividend == quotient * power) by (nonlinear_arith)
                    requires dividend*unit == quotient*1_000_000_000, power*unit == 1_000_000_000, unit > 0;
                decimal_rebase(dividend, q, old_exp, (9-rem) as nat);
                assert(e == old_exp+9-rem);
            } else {
                decimal_rebase(q, dividend, e, rem as nat);
                assert(e+rem == old_exp);
            }
        }
    }
    s
}

pub(super) open spec fn padding(words: Seq<MaybeUninit<u32>>, head: int, len: int, i: int) -> u32 {
    if i < len { word(words, head, i) } else { 0 }
}

pub(super) open spec fn fits80(a: u32, b: u32, c: u32) -> bool {
    a < 18 || a == 18 && (b < 446744073 || b == 446744073 && c <= 709551615)
}

pub(super) open spec fn mantissa80(words: Seq<MaybeUninit<u32>>, head: int, len: int) -> int {
    (padding(words, head, len, 0) * 1_000_000_000 + padding(words, head, len, 1)) * 1_000_000_000
        + padding(words, head, len, 2)
}

/// A common rational grid for the two independent scale factors.
pub(super) open spec fn binary_magnitude(q: int, place: int, exponent: int) -> int {
    decimal_magnitude(q, place) * pow(2, (1_000_000 + exponent) as nat)
}

pub(super) open spec fn magnitude(words: Seq<MaybeUninit<u32>>, s: ScaleState) -> int {
    binary_magnitude(value(words, s.head as int, 0, s.len as int), s.point as int - 9*s.len, s.exponent as int)
}

/// Shift the binary factor and, if a carry was appended, one decimal cell.
proof fn halve_value(a: int, b: int, p: int, e: int, shift: nat, extended: bool)
    requires p >= -39_991, e >= -1_000_000,
        b * pow(2, shift) == a * (if extended { 1_000_000_000int } else { 1int }),
    ensures binary_magnitude(a, p, e) ==
        binary_magnitude(b, p - if extended { 9int } else { 0int }, e + shift),
{
    let delta = if extended { 9int } else { 0int };
    let f = pow(2, shift);
    if extended {
        assert(pow(10,9) == 1_000_000_000) by { reveal_with_fuel(pow, 10); }
        decimal_rebase(b*f, a, p-delta, 9);
    } else { assert(b*f == a); }
    let d = pow(10, (40_000+p-delta) as nat);
    let u = decimal_magnitude(a, p);
    let v = decimal_magnitude(b, p-delta);
    assert(u == v*f) by (nonlinear_arith) requires u == (b*f)*d, v == b*d;
    let g = pow(2, (1_000_000+e) as nat);
    lemma_pow_adds(2, (1_000_000+e) as nat, shift);
    assert(u*g == v*(g*f)) by (nonlinear_arith) requires u == v*f;
}

proof fn exact_half_pass(a: int, q: int, b: int, c: int, p: int, e: int, shift: nat, power: int, unit: int)
    requires p >= -39_991, e >= -1_000_000,
        shift == 1 && power == 2 || shift == 9 && power == 512,
        unit > 0, power * unit == 1_000_000_000, a * unit == q * 1_000_000_000 + c,
        b == (if c == 0 { q } else { q * 1_000_000_000 + c }),
    ensures binary_magnitude(a, p, e) ==
        binary_magnitude(b, p - if c == 0 { 0int } else { 9int }, e+shift),
{
    assert(pow(2,1) == 2 && pow(2,9) == 512) by { reveal_with_fuel(pow, 10); }
    if c == 0 {
        assert(b*power == a) by (nonlinear_arith)
            requires a*unit == q*1_000_000_000, b == q, power*unit == 1_000_000_000, unit > 0;
    } else {
        assert(b*power == a*1_000_000_000) by (nonlinear_arith)
            requires b == a*unit, unit*power == 1_000_000_000;
    }
    halve_value(a, b, p, e, shift, c != 0);
}

/// Downscale to three whole cells whose integer fits in a binary80 mantissa.
pub(super) fn scale_down(words: &mut Words, initial: ScaleState, scan: bool) -> (r: ScaleState)
    requires bounded_span(old(words)@, initial.head as int, initial.len as int),
        initial.len > 0, word(old(words)@, initial.head as int, 0) > 0,
        27 <= initial.point <= 8235, initial.point % 9 == 0, -1_000_000 <= initial.exponent <= 0,
    ensures bounded_span(final(words)@, r.head as int, r.len as int),
        r.point == 27, r.len > 0, word(final(words)@, r.head as int, 0) > 0,
        (initial.sticky ==> r.sticky), (scan ==> r.sticky == initial.sticky),
        fits80(padding(final(words)@, r.head as int, r.len as int, 0),
            padding(final(words)@, r.head as int, r.len as int, 1),
            padding(final(words)@, r.head as int, r.len as int, 2)),
        -1_000_000 <= r.exponent <= 1_400_000,
        !r.merged@ ==> !initial.merged@ && magnitude(final(words)@, r) == magnitude(old(words)@, initial),
{
    let ghost initial_words = words@;
    let ghost initial_value = magnitude(initial_words, initial);
    let ghost initially_merged = initial.merged@;
    let mut s = initial;
    let mut head_word = prefix_cell(words, s.head, s.len, 0);
    let ghost mut bits = 30nat;
    proof { assert(pow(2, 30) == 0x40000000) by { reveal_with_fuel(pow, 31); } }
    let ghost budget = (s.point as int - 27)*4 + bits;
    let ghost start_exp = s.exponent as int;
    loop
        invariant bounded_span(words@, s.head as int, s.len as int), s.len > 0,
            head_word > 0, head_word == word(words@, s.head as int, 0),
            27 <= s.point <= 8235, s.point % 9 == 0,
            initial.sticky ==> s.sticky, scan ==> s.sticky == initial.sticky,
            initial_words == old(words)@, initial_value == magnitude(initial_words, initial),
            initially_merged == initial.merged@,
            !s.merged@ ==> !initially_merged && magnitude(words@, s) == initial_value,
            1 <= bits <= 30, head_word < pow(2,bits), pow(2, 30) == 0x40000000,
            -1_000_000 <= start_exp <= 0, start_exp <= s.exponent,
            0 <= (s.point as int - 27)*4 + bits <= budget <= 32862,
            s.exponent as int <= start_exp + 9*(budget - ((s.point as int - 27)*4+bits)),
        decreases (s.point as int - 27)*4 + bits,
    {
        if s.point == 27 {
            let b = prefix_cell(words, s.head, s.len, 1);
            let c = prefix_cell(words, s.head, s.len, 2);
            if head_word < 18 || head_word == 18 && (b < 446744073 || b == 446744073 && c <= 709551615) {
                assert(!s.merged@ ==> !initial.merged@ && magnitude(words@, s) == magnitude(old(words)@, initial));
                return s;
            }
        }
        let ghost old_point = s.point;
        let ghost old_word = head_word;
        let ghost place = s.point as int - 9*s.len;
        let ghost dividend = value(words@, s.head as int, 0, s.len as int);
        let h = s.head;
        // Group exact halves only where none can remove the head, finish early, or clip a carry.
        let (power, unit, shift) = if s.point > 36 || s.len <= LIMBS-10 &&
            (s.point == 36 && head_word >= 512 || s.point == 27 && head_word >= 9216) {
            (512u32, 1953125u32, 9i32)
        } else { (2, 500000000, 1) };
        let carry = div_pass(words, h, s.len, power, unit, shift);
        let ghost quotient = value(words@, h as int, 0, s.len as int);
        let first = prefix_cell(words, h, s.len, 0);
        if first == 0 {
            assert(s.point > 27);
            s.head = skip_head(h, Ghost((words@, s.len as int)));
            s.len -= 1;
            s.point -= 9;
            proof { bits = 30; }
        } else {
            proof {
                lemma_pow1(2);
                vstd::arithmetic::power::lemma_pow0(2);
                lemma_pow_adds(2, (bits - 1) as nat, 1);
                assert(first <= old_word / 2);
                assert(bits >= 2);
                assert(first < pow(2,(bits - 1) as nat));
                bits = (bits - 1) as nat;
            }
        }
        assert(value(words@, s.head as int, 0, s.len as int) == quotient);
        let ghost next_merged = s.merged@ || s.len == LIMBS-1 && carry != 0;
        let (len, dropped) = append_carry(words, s.head, s.len, carry, scan);
        s.len = len;
        s.sticky |= dropped;
        head_word = prefix_cell(words, s.head, s.len, 0);
        proof {
            down_progress(old_point as int, old_word as int, s.point as int, head_word as int);
            if !next_merged {
                let q = value(words@, s.head as int, 0, s.len as int);
                assert(q == if carry == 0 { quotient } else { quotient*1_000_000_000+carry });
                assert(s.point as int-9*s.len == place - if carry == 0 { 0int } else { 9int });
                exact_half_pass(dividend, quotient, q, carry as int, place, s.exponent as int, shift as nat,
                    power as int, unit as int);
            }
        }
        s.merged = Ghost(next_merged);
        s.exponent += shift;
    }
}

pub(super) open spec fn tail80(words: Seq<MaybeUninit<u32>>, head: int, len: int, sticky: bool, scan: bool) -> u64 {
    let d = padding(words, head, len, 3);
    let more = if scan { len > 4 }
        else { sticky || exists|i: int| 4 <= i < len && #[trigger] word(words, head, i) != 0 };
    if d == 0 && !more { 0 }
    else if d < 500000000 { 1 }
    else if d == 500000000 && !more { 2 }
    else { 3 }
}

fn later_nonzero(words: &Words, head: usize, len: usize) -> (r: bool)
    requires bounded_span(words@, head as int, len as int),
    ensures r == (exists|i: int| 4 <= i < len && #[trigger] word(words@, head as int, i) != 0),
{
    let mut i = 4usize;
    while i < len
        invariant bounded_span(words@, head as int, len as int),
            4 <= i <= if len < 4 { 4usize } else { len },
            forall|j: int| 4 <= j < i && j < len ==> #[trigger] word(words@, head as int, j) == 0,
        decreases len as int - i as int,
    {
        let v = prefix_cell(words, head, len, i);
        if v != 0 {
            assert(exists|j: int| 4 <= j < len && #[trigger] word(words@, head as int, j) != 0) by { let j = i as int; };
            return true;
        }
        i += 1;
    }
    false
}

pub(super) open spec fn quarter_order(num: int, den: int) -> int {
    if num == 0 { 0 }
    else if 2*num < den { 1 }
    else if 2*num == den { 2 }
    else { 3 }
}

proof fn quarter_cell(cell: int, rest: int, unit: int, more: bool)
    requires 0 <= cell, 0 <= rest < unit, more == (rest > 0),
    ensures quarter_order(cell*unit + rest, 1_000_000_000*unit) ==
        if cell == 0 && !more {0int} else if cell < 500_000_000 {1}
        else if cell == 500_000_000 && !more {2} else {3},
{
    if cell < 500_000_000 {
        assert(2*(cell*unit+rest) < 1_000_000_000*unit &&
            (cell*unit+rest == 0 <==> cell == 0 && rest == 0)) by (nonlinear_arith)
            requires 0 <= cell < 500_000_000, 0 <= rest < unit;
    } else {
        assert(0 < cell*unit+rest && 2*(cell*unit+rest) >= 1_000_000_000*unit &&
            (2*(cell*unit+rest) == 1_000_000_000*unit <==> cell == 500_000_000 && rest == 0)) by (nonlinear_arith)
            requires cell >= 500_000_000, unit > 0, rest >= 0;
    }
}

pub(crate) struct Cut80 {
    pub(crate) cells: [u32; 3],
    /// Quarter marker, with bit 2 set when a fractional cell is present.
    pub(crate) tail: u32,
    pub(crate) exponent: i32,
}

/// Read the half-cell marker at the normalized position. This is a statement
/// about the retained words, not about the exact value before clipping.
pub(super) fn cut80(words: &Words, s: &ScaleState, scan: bool) -> (r: Cut80)
    requires bounded_span(words@, s.head as int, s.len as int), s.point == 27,
        fits80(padding(words@, s.head as int, s.len as int, 0),
            padding(words@, s.head as int, s.len as int, 1),
            padding(words@, s.head as int, s.len as int, 2)),
        -1_000_000 <= s.exponent <= 1_400_000,
    ensures
        r.cells@[0] == padding(words@, s.head as int, s.len as int, 0),
        r.cells@[1] == padding(words@, s.head as int, s.len as int, 1),
        r.cells@[2] == padding(words@, s.head as int, s.len as int, 2),
        r.cells@[0]*1_000_000_000int*1_000_000_000int + r.cells@[1]*1_000_000_000int + r.cells@[2]
            == mantissa80(words@, s.head as int, s.len as int) <= u64::MAX,
        r.tail == tail80(words@, s.head as int, s.len as int, s.sticky, scan) + if s.len > 3 { 4int } else { 0int },
        r.exponent == s.exponent,
        scan && s.len >= 4 ==> {
            let h = s.head as int;
            let n = s.len as int;
            let unit = pow(1_000_000_000, (n-4) as nat);
            let rest = value(words@, h, 4, n);
            0 <= rest < unit && (n > 4 <==> rest > 0) ==>
                r.tail == 4 + quarter_order(value(words@, h, 3, n), unit*1_000_000_000)
        },
{
    let a = prefix_cell(words, s.head, s.len, 0);
    let b = prefix_cell(words, s.head, s.len, 1);
    let c = prefix_cell(words, s.head, s.len, 2);
    assert(fits80(a, b, c));
    assert(a*1_000_000_000int*1_000_000_000int + b*1_000_000_000int + c <= u64::MAX);
    let t = prefix_cell(words, s.head, s.len, 3);
    let more = if scan { s.len > 4 }
        else { s.sticky || (t == 0 || t == 500_000_000) && later_nonzero(words, s.head, s.len) };
    let tail = if t < 500_000_000 { (t != 0 || more) as u32 }
        else if t == 500_000_000 && !more { 2 }
        else { 3 };
    proof {
        if scan && s.len >= 4 {
            let h = s.head as int;
            let n = s.len as int;
            let unit = pow(1_000_000_000, (n-4) as nat);
            let rest = value(words@, h, 4, n);
            if 0 <= rest < unit && (n > 4 <==> rest > 0) {
                assert(value(words@, h, 3, n) == t*unit+rest);
                quarter_cell(t as int, rest, unit, n > 4);
            }
        }
    }
    Cut80 { cells: [a, b, c], tail: tail + if s.len > 3 { 4 } else { 0 }, exponent: s.exponent }
}

/// Significant digit count, retained coefficient, and separately omitted tail
/// for a supplied decimal projection. The lexical front accounts for the point.
pub(super) open spec fn digit_prefix(s: Seq<u8>, n: nat, scan: bool) -> (int, int, bool, int)
    decreases n,
{
    if n == 0 { (0, 0, false, 0) } else {
        let (k, v, tail, nz) = digit_prefix(s, (n-1) as nat, scan);
        let d = s[n as int-1] as int - 48;
        if d < 0 || d > 9 || k == 0 && d == 0 { (k, v, tail, nz) }
        else if k < 9*CAP { (k+1, v*10+d, tail, if d != 0 { k+1 } else { nz }) }
        else if scan { (k, mark_coefficient(v, d != 0), tail, if d != 0 { k } else { nz }) }
        else { (k, v, tail || d != 0, if d != 0 { k } else { nz }) }
    }
}

/// Pack the supplied span, retaining exactly the coefficient of the prefix
/// model. The external sticky bit applies only after the retained cells fill.
fn pack80(words: &mut Words, src: CompactSource<'_>, sticky: bool, scan: bool) -> (r: Option<(usize, u32, usize)>)
    ensures r.is_some() ==> {
        let (full, part, nz) = r.unwrap();
        let prefix = digit_prefix(src.decimal_view(), src.decimal_view().len(), scan);
        let marked = scan && sticky && full == CAP;
        filling(final(words)@, full as int, part as int) &&
            (full > 0 || part > 0) && word(final(words)@, 0, 0) > 0 &&
            9*full + part == prefix.0 && 0 < nz <= prefix.0 && nz == prefix.3 &&
            coefficient(final(words)@, full as int, part as int) ==
                (if marked { mark_coefficient(prefix.1, true) } else { prefix.1 })
    },
{
    let mut full = 0usize;
    let mut partial = 0u32;
    let mut nz = 0usize;
    let mut i = 0usize;
    let n = src.decimal_len();
    while i < n
        invariant i <= n == src.decimal_view().len(), filling(words@, full as int, partial as int),
            full > 0 || partial > 0 ==> word(words@, 0, 0) > 0,
            9*full + partial == digit_prefix(src.decimal_view(), i as nat, scan).0,
            coefficient(words@, full as int, partial as int) == digit_prefix(src.decimal_view(), i as nat, scan).1,
            nz == digit_prefix(src.decimal_view(), i as nat, scan).3,
            0 <= nz <= 9*full + partial, (nz == 0) <==> (full == 0 && partial == 0),
        decreases n-i,
    {
        let c = src.decimal_at(i);
        let ghost prefix = digit_prefix(src.decimal_view(), i as nat, scan);
        i += 1;
        proof { reveal_with_fuel(digit_prefix, 2); }
        if c == b'.' { continue; }
        let d = digit(c);
        if d >= 10 { return None; }
        assert(d == c as int-48);
        if full == 0 && partial == 0 && d == 0 { continue; }
        if d != 0 {
            nz = 9*full + partial as usize + if full == CAP { 0 } else { 1 };
        }
        if full != CAP || scan {
            let ghost before = words@;
            let next = push(words, full, partial, d);
            proof {
                assert(9*next.0 + next.1 == if full == CAP { prefix.0 } else { prefix.0 + 1 });
                assert(cell(0, 0) == 0);
                if full == 0 {
                    if partial == 0 { assert(d > 0); }
                    else { assert(word(before, 0, 0) > 0); }
                    assert(word(words@, 0, 0) > 0);
                } else {
                    assert(words@[0] == before[0]);
                }
            }
            full = next.0;
            partial = next.1;
        }
    }
    if full == 0 && partial == 0 { return None; }
    if scan && sticky && full == CAP {
        let ghost before = words@;
        let next = push(words, full, partial, 1);
        assert(words@[0] == before[0]);
        full = next.0;
        partial = next.1;
    }
    Some((full, partial, nz))
}

pub(crate) enum Decimal80 {
    Short(u32, u32, u32),
    Cut(Cut80),
}

#[inline(always)]
fn short_operand(point:i32)->(r:(u32,u32))
    requires 1<=point<18,
    ensures 0<r.0<=100_000_000,
        if point==9 {r==(1u32,0u32)}
        else if point<9 {r.1==1 && r.0==pow(10,(9-point) as nat)}
        else {r.1==2 && r.0==pow(10,(point-9) as nat)},
{
    if point==9 { return (1,0); }
    let shift=if point<9 {point} else {point-9};
    let (power,unit)=decimal_shift(shift);
    proof {
        assert(pow(10,8)==100_000_000) by {reveal_with_fuel(pow,9);}
        if shift<8 {lemma_pow_increases(10, shift as nat,8);}
        if shift>1 {lemma_pow_increases(10,(9-shift) as nat,8);}
    }
    if point<9 {(power,1)} else {(unit,2)}
}

/// A prepacked long item has a full head cell. Musl's `lnz < 9 && lnz <= rp`
/// requires zero following cells and at least `9 - min(rp, 8)` head zeroes.
#[inline(never)]
pub(crate) fn prepacked_short80(words:&Words,full:usize,partial:u32,point:i32)->(r:Option<(u32,u32,u32)>)
    requires filling(words@,full as int,partial as int),
        full>0 || partial>0, word(words@,0,0)>0,
    ensures r.is_some() <==> {
        let len=full as int+if partial==0 {0int} else {1int};
        full>0 && 1<=point<18 &&
        word(words@,0,0) as int % pow(10,(if point<9 {9-point} else {1}) as nat)==0 &&
        (forall|j:int|1<=j<len ==> #[trigger] word(words@,0,j)==0)
    },
    r.is_some() ==> {
        let (first,factor,op)=r.unwrap();
        first==word(words@,0,0) && 0<first<1_000_000_000 && 0<factor<=100_000_000 &&
        (if point==9 {factor==1 && op==0}
         else if point<9 {op==1 && factor==pow(10,(9-point) as nat)}
         else {op==2 && factor==pow(10,(point-9) as nat)})
    },
{
    if full==0 || !matches!(point,1..=17) {return None;}
    let len=full+if partial==0 {0} else {1};
    let first=load(words,0,0,Ghost(len as int));
    let (factor,op)=short_operand(point);
    let modulus=if point<9 {factor} else {10};
    proof {assert(pow(10,1)==10) by(compute);}
    if !first.is_multiple_of(modulus) {return None;}
    let mut j=1;
    while j<len
        invariant 1<=j<=len, occupied(words@,0,len as int),
            len as int==full as int+if partial==0 {0int} else {1int},
            forall|k:int|1<=k<j ==> #[trigger] word(words@,0,k)==0,
        decreases len-j,
    {
        let cell=load(words,0,j,Ghost(len as int));
        if cell!=0 {
            proof {
                assert(word(words@,0,j as int)==cell);
                assert(!(forall|k:int|1<=k<len ==> #[trigger] word(words@,0,k)==0)) by {let k=j as int;}
            }
            return None;
        }
        j+=1;
    }
    Some((first,factor,op))
}

/// Scale filled limbs in place, shared with the scanner's prepacked input.
#[inline(never)]
pub(crate) fn scale80(words: &mut Words, full: usize, partial: u32, point: i32) -> Cut80
    requires filling(old(words)@, full as int, partial as int),
        full > 0 || partial > 0, word(old(words)@, 0, 0) > 0, -16573 <= point <= 8222,
{
    let ghost q = coefficient(words@, full as int, partial as int);
    let aligned = align(words, full, partial, point, false);
    proof { vstd::arithmetic::power::lemma_pow0(2); }
    let ghost initial = magnitude(words@, aligned);
    let up = scale_up(words, aligned, true);
    let scaled = scale_down(words, up, true);
    assert(!scaled.merged@ ==> magnitude(words@, scaled) == initial);
    assert(initial == binary_magnitude(q, point as int-9*full-partial, 0));
    cut80(words, &scaled, true)
}

/// Normalize a bounded decimal span supplied by the lexical front. Reject
/// an invalid span without taking a reference to uninitialized word storage.
pub(crate) fn normalize80(src: CompactSource<'_>, point: i32, sticky: bool) -> (r: Option<Decimal80>)
    ensures match r {
        Some(Decimal80::Short(word, factor, op)) =>
            !sticky && 0 < word < 1_000_000_000 && 0 < factor <= 100_000_000 &&
            (if op == 0 { factor == 1 }
             else if op == 1 { 1 <= point < 9 && factor == pow(10, (9-point) as nat) }
             else { op == 2 && 9 < point < 18 && factor == pow(10, (point-9) as nat) }),
        _ => true,
    },
{
    if !matches!(point, -16573..=8222) { return None; }
    let mut words = [MaybeUninit::uninit(); LIMBS];
    if let Some((full, partial, nz)) = pack80(&mut words, src, sticky, true) {
        let digits = 9*full + partial as usize;
        if !sticky && (digits < 10 && point == digits as i32 || nz < 9 && nz as i32 <= point && point < 18) {
            let first = load(&words, 0, 0, Ghost(full as int + if partial == 0 { 0int } else { 1int }));
            proof {
                assert(first == word(words@, 0, 0) > 0);
                if full == 0 {
                    lemma_pow_increases(10, partial as nat, 9);
                    assert(pow(10,9) == 1_000_000_000) by { reveal_with_fuel(pow, 10); }
                }
                assert(first < 1_000_000_000);
            }
            if digits < 10 && point == digits as i32 {
                return Some(Decimal80::Short(first, 1, 0));
            }
            let first = if full != 0 { first } else {
                let (pad, _) = decimal_shift(partial as i32);
                let ghost p = pow(10, partial as nat);
                assert(0 < first*pad < 1_000_000_000) by (nonlinear_arith)
                    requires 0 < first < p, pad > 0, p*pad == 1_000_000_000;
                first * pad
            };
            let (factor,op)=short_operand(point);
            return Some(Decimal80::Short(first,factor,op));
        }
        Some(Decimal80::Cut(scale80(&mut words, full, partial, point)))
    } else {
        None
    }
}

pub(super) open spec fn value(words: Seq<MaybeUninit<u32>>, head: int, lo: int, hi: int) -> int
    decreases hi - lo,
{
    if lo >= hi { 0 } else {
        word(words, head, lo) * pow(1_000_000_000, (hi - lo - 1) as nat)
            + value(words, head, lo + 1, hi)
    }
}

proof fn value_shift(before: Seq<MaybeUninit<u32>>, after: Seq<MaybeUninit<u32>>, h: int, t: int, at: int, to: int, n: int)
    requires before.len() == LIMBS, after.len() == LIMBS, n >= 0,
        forall|i: int| to <= i < to+n ==>
            #[trigger] after[cell(t, i)] == before[cell(h, at+i-to)],
    ensures value(after, t, to, to+n) == value(before, h, at, at+n),
    decreases n,
{
    if n > 0 {
        assert(after[cell(t, to)] == before[cell(h, at)]);
        value_shift(before, after, h, t, at+1, to+1, n-1);
    }
}

proof fn value_frame(before: Seq<MaybeUninit<u32>>, after: Seq<MaybeUninit<u32>>, head: int, lo: int, hi: int)
    requires forall|j: int| lo <= j < hi ==>
        #[trigger] after[cell(head, j)] == before[cell(head, j)],
    ensures value(after, head, lo, hi) == value(before, head, lo, hi),
    decreases hi - lo,
{
    if lo < hi {
        assert(after[cell(head, lo)] == before[cell(head, lo)]);
        value_frame(before, after, head, lo + 1, hi);
    }
}

spec fn up_cell(v: u32, c: int, scan: bool) -> (int, int) {
    let t = v*536870912int+c;
    if t > 1_000_000_000 || !scan && t == 1_000_000_000 {
        (t % 1_000_000_000, t / 1_000_000_000)
    } else { (t, 0) }
}

/// The carry entering the prefix of length `i`, from the cells beyond it.
#[verifier::opaque]
spec fn upward_carry(w: Seq<MaybeUninit<u32>>, h: int, i: int, len: int, scan: bool) -> int
    decreases len-i,
{
    if i >= len { 0 }
    else { up_cell(word(w,h,i), upward_carry(w,h,i+1,len,scan), scan).1 }
}

/// Multiply the occupied span by 2^29, leaving the leading carry separate.
/// No truncation or interpretation of the exponent is done in this pass.
fn mul29(words: &mut Words, head: usize, len: usize, scan: bool) -> (carry: u32)
    requires occupied(old(words)@, head as int, len as int),
        forall|j: int| 0 <= j < len ==> #[trigger] word(old(words)@, head as int, j) < 0x40000000,
    ensures occupied(final(words)@, head as int, len as int), carry < 0x40000000,
        (forall|j: int| 0 <= j < len ==> #[trigger] word(old(words)@, head as int, j) <= 1_000_000_000)
            ==> carry <= 536870912,
        forall|j: int| 0 <= j < len ==> #[trigger] word(final(words)@, head as int, j) <= 1_000_000_000,
        !scan ==> forall|j: int| 0 <= j < len ==> #[trigger] word(final(words)@, head as int, j) < 1_000_000_000,
        carry == upward_carry(old(words)@, head as int, 0, len as int, scan),
        forall|j: int| 0 <= j < len ==> #[trigger] word(final(words)@, head as int, j) as int ==
            up_cell(word(old(words)@, head as int, j), upward_carry(old(words)@, head as int, j+1, len as int, scan), scan).0,
        len > 0 && carry == 0 && word(old(words)@, head as int, 0) > 0 ==>
            word(old(words)@, head as int, 0) == 1 && word(final(words)@, head as int, 0) >= 536870912,
        value(old(words)@, head as int, 0, len as int) * 536870912 ==
            value(final(words)@, head as int, 0, len as int) + carry * pow(1_000_000_000, len as nat),
{
    let ghost original = words@;
    let ghost ordinary = forall|j: int| 0 <= j < len ==> #[trigger] word(original, head as int, j) <= 1_000_000_000;
    let mut k = len;
    let mut carry = 0;
    proof { reveal(upward_carry); }
    while k != 0
        invariant k <= len < LIMBS, head < LIMBS, carry < 0x40000000,
            carry == upward_carry(original, head as int, k as int, len as int, scan),
            forall|j: int| k <= j < len ==> #[trigger] word(words@, head as int, j) as int ==
                up_cell(word(original, head as int, j), upward_carry(original, head as int, j+1, len as int, scan), scan).0,
            original.len() == LIMBS, ordinary ==> carry <= 536870912,
            ordinary == (forall|j: int| 0 <= j < len ==> #[trigger] word(original, head as int, j) <= 1_000_000_000),
            occupied(words@, head as int, len as int),
            forall|j: int| 0 <= j < len ==> #[trigger] word(words@, head as int, j) < 0x40000000,
            forall|j: int| k <= j < len ==> #[trigger] word(words@, head as int, j) <= 1_000_000_000,
            !scan ==> forall|j: int| k <= j < len ==> #[trigger] word(words@, head as int, j) < 1_000_000_000,
            k == 0 && len > 0 && carry == 0 && word(original, head as int, 0) > 0 ==>
                word(original, head as int, 0) == 1 && word(words@, head as int, 0) >= 536870912,
            forall|j: int| 0 <= j < k ==>
                #[trigger] words@[cell(head as int, j)] == original[cell(head as int, j)],
            value(original, head as int, k as int, len as int) * 536870912 ==
                value(words@, head as int, k as int, len as int) + carry * pow(1_000_000_000, (len - k) as nat),
        decreases k,
    {
        k -= 1;
        let ghost before = words@;
        let v = load(words, head, k, Ghost(len as int));
        proof {
            let h = head as int;
            let i = k as int;
            assert(word(before, h, i) == v);
            assert(word(before, h, i) < 0x40000000);
            assert(original[cell(h, i)] == before[cell(h, i)]);
            if ordinary { assert(word(original, h, i) <= 1_000_000_000); }
        }
        let step = double_step(v, carry);
        let next = if !scan && step.0 == 1_000_000_000 { (0, step.1 + 1) } else { step };
        proof {
            let h = head as int;
            let i = k as int;
            let n = len as int;
            let t = up_cell(v, carry as int, scan);
            assert(t.0 == next.0 && t.1 == next.1);
            assert(upward_carry(original,h,i,n,scan) == next.1) by { reveal(upward_carry); }
        }
        assert(v * 536870912 + carry == next.1 * 1_000_000_000 + next.0);
        store(words, head, k, next.0);
        proof {
            let h = head as int;
            let i = k as int;
            let n = len as int;
            assert forall|j: int| 0 <= j < len implies
                (#[trigger] words@[cell(h, j)]).as_option().is_some() by {
                if j != i { assert(before[cell(h, j)].as_option().is_some()); }
            }
            assert forall|j: int| 0 <= j < len implies
                #[trigger] word(words@, h, j) < 0x40000000 by {
                if j == i { assert(word(words@, h, j) == next.0); }
                else { assert(word(before, h, j) < 0x40000000); }
            }
            assert forall|j: int| k <= j < len implies
                #[trigger] word(words@, h, j) as int ==
                    up_cell(word(original,h,j), upward_carry(original,h,j+1,n,scan), scan).0 by {
                if j == i { assert(word(words@, h, i) == next.0); }
                else { assert(word(words@, h, j) == word(before, h, j)); }
            }
            assert forall|j: int| k <= j < len implies
                #[trigger] word(words@, h, j) <= 1_000_000_000 by {
                if j == i { assert(word(words@, h, j) == next.0); }
                else { assert(word(before, h, j) <= 1_000_000_000); }
            }
            value_frame(before, words@, h, i + 1, n);
            if !scan {
                assert forall|j: int| k <= j < len implies
                    #[trigger] word(words@, h, j) < 1_000_000_000 by {
                    if j == i { assert(word(words@, h, j) == next.0); }
                    else { assert(word(before, h, j) < 1_000_000_000); }
                }
            }
            let b = 1_000_000_000int;
            let f = 536870912int;
            let p = pow(b, (n - i - 1) as nat);
            lemma_pow_adds(b, (n - i - 1) as nat, 1);
            lemma_pow1(b);
            let old_rest = value(original, h, i + 1, n);
            let new_rest = value(words@, h, i + 1, n);
            let x = value(original, h, i, n);
            let y = value(words@, h, i, n);
            let c = carry as int;
            let q = next.0 as int;
            let r = next.1 as int;
            if k == 0 && next.1 == 0 && v > 0 {
                assert(v == 1 && next.0 >= 536870912);
            }
            assert(x * f == y + r * (b * p)) by (nonlinear_arith)
                requires x == v * p + old_rest, y == q * p + new_rest,
                    old_rest * f == new_rest + c * p, v * f + c == r * b + q;
        }
        carry = next.1;
    }
    carry
}

proof fn value_push(words: Seq<MaybeUninit<u32>>, head: int, lo: int, hi: int)
    requires lo <= hi,
    ensures value(words, head, lo, hi + 1) == value(words, head, lo, hi) * 1_000_000_000 + word(words, head, hi),
    decreases hi - lo,
{
    let b = 1_000_000_000int;
    if lo == hi {
        vstd::arithmetic::power::lemma_pow0(b);
        assert(value(words, head, hi + 1, hi + 1) == 0);
        assert(value(words, head, lo, hi + 1) == word(words, head, hi));
    } else {
        value_push(words, head, lo + 1, hi);
        lemma_pow1(b);
        lemma_pow_adds(b, (hi - lo - 1) as nat, 1);
        let t = word(words, head, lo) as int;
        let p = pow(b, (hi - lo - 1) as nat);
        let a = value(words, head, lo + 1, hi);
        let d = word(words, head, hi) as int;
        let v = value(words, head, lo, hi + 1);
        assert(value(words, head, lo, hi) == t*p + a);
        assert(v == (t * p + a) * b + d) by (nonlinear_arith)
            requires v == t * (p*b) + (a*b + d);
    }
}

spec fn down_carry(w: Seq<MaybeUninit<u32>>, h: int, i: int, power: int, unit: int) -> int {
    if i == 0 { 0 } else { unit * (word(w,h,i-1) as int % power) }
}

#[verifier::opaque]
spec fn divided_words(a: Seq<MaybeUninit<u32>>, b: Seq<MaybeUninit<u32>>, h: int,
    len: int, power: int, unit: int, carry: int) -> bool
{
    carry == down_carry(a,h,len,power,unit) &&
        forall|j: int| 0 <= j < len ==> #[trigger] word(b,h,j) as int ==
            word(a,h,j) as int / power + down_carry(a,h,j,power,unit)
}

/// Divide the occupied span by a power of ten (alignment) or two (scaling).
/// The returned cell extends the result by one place; it is not yet stored.
#[inline(never)]
fn div_pass(words: &mut Words, head: usize, len: usize, power: u32, unit: u32, shift: i32) -> (carry: u32)
    requires occupied(old(words)@, head as int, len as int),
        0 < power, 0 < unit <= 1_000_000_000, power * unit == 1_000_000_000,
        shift == 0 || shift == 1 && unit == 500_000_000 || shift == 9 && unit == 1953125,
        forall|j: int| 0 <= j < len ==> #[trigger] word(old(words)@, head as int, j) < 0x40000000,
        shift == 0 ==> forall|j: int| 0 <= j < len ==> #[trigger] word(old(words)@, head as int, j) <= 1_000_000_000,
    ensures occupied(final(words)@, head as int, len as int), carry <= 1_000_000_000 - unit,
        divided_words(old(words)@,final(words)@,head as int,len as int,power as int,unit as int,carry as int),
        forall|j: int| 0 <= j < len ==> #[trigger] word(final(words)@, head as int, j) < 0x40000000,
        len > 0 && shift > 0 ==> word(final(words)@, head as int, 0) as int ==
            word(old(words)@, head as int, 0) as int / (if shift == 1 { 2int } else { 512 }),
        len > 0 && word(old(words)@, head as int, 0) > 0 && word(final(words)@, head as int, 0) == 0 ==>
            if len == 1 { carry > 0 } else { word(final(words)@, head as int, 1) > 0 },
        value(old(words)@, head as int, 0, len as int) * unit ==
            value(final(words)@, head as int, 0, len as int) * 1_000_000_000 + carry,
{
    let ghost original = words@;
    let mut k = 0usize;
    let mut carry = 0u32;
    while k < len
        invariant k <= len < LIMBS, head < LIMBS, carry <= 1_000_000_000 - unit,
            carry == down_carry(original,head as int,k as int,power as int,unit as int),
            forall|j: int| 0 <= j < k ==> #[trigger] word(words@, head as int, j) as int ==
                word(original,head as int,j) as int / power as int + down_carry(original,head as int,j,power as int,unit as int),
            original.len() == LIMBS, k == 0 ==> carry == 0,
            k > 0 && shift > 0 ==> word(words@, head as int, 0) as int ==
                word(original, head as int, 0) as int / (if shift == 1 { 2int } else { 512 }),
            k > 0 && word(original, head as int, 0) > 0 && word(words@, head as int, 0) == 0 ==>
                if k == 1 { carry > 0 } else { word(words@, head as int, 1) > 0 },
            0 < power, 0 < unit <= 1_000_000_000, power * unit == 1_000_000_000,
            shift == 0 || shift == 1 && unit == 500_000_000 || shift == 9 && unit == 1953125,
            occupied(words@, head as int, len as int),
            forall|j: int| 0 <= j < len ==> #[trigger] word(words@, head as int, j) < 0x40000000,
            shift == 0 ==> forall|j: int| 0 <= j < len ==> #[trigger] word(original, head as int, j) <= 1_000_000_000,
            forall|j: int| k <= j < len ==>
                #[trigger] words@[cell(head as int, j)] == original[cell(head as int, j)],
            value(original, head as int, 0, k as int) * unit ==
                value(words@, head as int, 0, k as int) * 1_000_000_000 + carry,
        decreases len - k,
    {
        let ghost before = words@;
        let v = load(words, head, k, Ghost(len as int));
        assert(word(before, head as int, k as int) == v);
        assert(word(before, head as int, k as int) < 0x40000000);
        proof {
            let h = head as int;
            let i = k as int;
            assert(original[cell(h, i)] == before[cell(h, i)]);
            if shift == 0 { assert(word(original, h, i) <= 1_000_000_000); }
        }
        let next = if shift == 0 { divide_step(v, power, unit, carry) } else { halve_step(v, shift, carry) };
        store(words, head, k, next.0);
        proof {
            let h = head as int;
            let i = k as int;
            assert(original[cell(h, i)] == before[cell(h, i)]);
            assert(shift == 1 ==> power == 2);
            assert(shift == 9 ==> power == 512);
            assert(next.0 as int == v as int / power as int + carry);
            assert(next.1 == down_carry(original,h,i+1,power as int,unit as int));
            assert forall|j:int| 0<=j<=i implies #[trigger] word(words@,h,j) as int ==
                word(original,h,j) as int / power as int + down_carry(original,h,j,power as int,unit as int) by {
                if j==i { assert(word(words@,h,i)==next.0); }
                else { assert(word(words@,h,j) == word(before,h,j)); }
            }
            if k == 0 {
                assert(word(words@, h, 0) == next.0);
                if v > 0 && next.0 == 0 {
                    assert(v * unit > 0) by (nonlinear_arith) requires v > 0, unit > 0;
                }
            } else {
                assert(words@[cell(h, 0)] == before[cell(h, 0)]);
                if k == 1 { assert(word(words@, h, 1) == next.0); }
                else { assert(words@[cell(h, 1)] == before[cell(h, 1)]); }
            }
            assert forall|j: int| 0 <= j < len implies
                (#[trigger] words@[cell(h, j)]).as_option().is_some() by {
                if j != i { assert(before[cell(h, j)].as_option().is_some()); }
            }
            assert forall|j: int| 0 <= j < len implies
                #[trigger] word(words@, h, j) < 0x40000000 by {
                if j == i { assert(word(words@, h, j) == next.0); }
                else { assert(word(before, h, j) < 0x40000000); }
            }
            value_frame(before, words@, h, 0, i);
            value_push(original, h, 0, i);
            value_push(words@, h, 0, i);
            let b = 1_000_000_000int;
            let a = value(original, h, 0, i);
            let d = value(words@, h, 0, i);
            let x = value(original, h, 0, i + 1);
            let y = value(words@, h, 0, i + 1);
            let c = carry as int;
            let q = next.0 as int;
            let r = next.1 as int;
            assert(x * unit == y * b + r) by (nonlinear_arith)
                requires x == a*b + v, y == d*b + q, a * unit == d*b + c,
                    v * unit + c*b == q*b + r;
        }
        carry = next.1;
        k += 1;
    }
    proof { reveal(divided_words); }
    carry
}
}
