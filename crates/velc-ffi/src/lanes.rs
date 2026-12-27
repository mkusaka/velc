//! What the masks of a vector comparison say. A mask of 16 bytes has four bits for each
//! byte, one of four words 16 bits for each word. The first lane is in the lowest bits.
use vstd::prelude::*;

verus! {

/// The mask marks byte `j`.
pub(crate) open spec fn byte_mark(mask: u64, j: int) -> bool {
    (mask >> ((4 * j) as u64)) & 0xf != 0
}

/// The mask marks word `j`.
pub(crate) open spec fn word_mark(mask: u64, j: int) -> bool {
    (mask >> ((16 * j) as u64)) & 0xffff != 0
}

/// The first marked byte, or 16.
#[inline(always)]
pub(crate) fn first_byte(mask: u64) -> (r: usize)
    ensures
        r <= 16, r < 16 ==> byte_mark(mask, r as int),
        forall|j: int| 0 <= j < r ==> !#[trigger] byte_mark(mask, j),
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let r = if mask == 0 { 16 } else { (mask.trailing_zeros() / 4) as usize };
    proof { byte_marks(mask, r as int); }
    r
}

/// The same for loops that go on from the result, whatever it is.
#[inline(always)]
pub(crate) fn first_or_end(mask: u64) -> (r: usize)
    ensures
        r <= 16, r < 16 ==> byte_mark(mask, r as int),
        forall|j: int| 0 <= j < r ==> !#[trigger] byte_mark(mask, j),
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let r = (mask.trailing_zeros() / 4) as usize;
    proof { byte_marks(mask, r as int); }
    r
}

/// As `first_byte` for a block whose first `left` bytes do not count.
#[inline(always)]
pub(crate) fn first_byte_from(mask: u64, left: usize) -> (r: usize)
    requires left < 16,
    ensures
        r <= 16 - left, r < 16 - left ==> byte_mark(mask, left + r),
        forall|j: int| left <= j < left + r ==> !#[trigger] byte_mark(mask, j),
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let rest = mask >> (4 * left);
    let r = if rest == 0 { 16 - left } else { (rest.trailing_zeros() / 4) as usize };
    proof {
        let l = left as u64;
        assert forall|j: int| 0 <= j < 16 implies
            #[trigger] byte_mark(rest, j) == (j + left < 16 && byte_mark(mask, left + j)) by {
            let k = j as u64;
            if j + left < 16 {
                assert(((mask >> (4 * l)) >> (4 * k)) & 0xf == (mask >> (4 * (l + k))) & 0xf) by (bit_vector)
                    requires l + k < 16;
            } else {
                assert(((mask >> (4 * l)) >> (4 * k)) & 0xf == 0) by (bit_vector)
                    requires l + k >= 16, l < 16, k < 16;
            }
        }
        if rest != 0 { byte_marks(rest, (rest.trailing_zeros() / 4) as int); }
        else {
            assert forall|j: int| 0 <= j < 16 implies !#[trigger] byte_mark(rest, j) by {
                let k = j as u64;
                assert((0u64 >> (4 * k)) & 0xf == 0) by (bit_vector);
            }
        }
        assert forall|j: int| left <= j < left + r implies !#[trigger] byte_mark(mask, j) by {
            assert(!byte_mark(rest, j - left));
        }
    }
    r
}

proof fn byte_marks(mask: u64, r: int)
    requires r == (if mask == 0 { 16 } else { mask.trailing_zeros() as int / 4 }),
    ensures
        r <= 16, r < 16 ==> byte_mark(mask, r),
        forall|j: int| 0 <= j < r ==> !#[trigger] byte_mark(mask, j),
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let t = mask.trailing_zeros() as u64;
    assert forall|j: int| 0 <= j < r implies !#[trigger] byte_mark(mask, j) by {
        let s = (4 * j) as u64;
        if mask == 0 {
            assert((0u64 >> s) & 0xf == 0) by (bit_vector);
        } else {
            assert((mask >> s) & 1 == 0);
            assert((mask >> ((s + 1) as u64)) & 1 == 0);
            assert((mask >> ((s + 2) as u64)) & 1 == 0);
            assert((mask >> ((s + 3) as u64)) & 1 == 0);
            assert((mask >> s) & 0xf == 0) by (bit_vector)
                requires s <= 60, (mask >> s) & 1 == 0, (mask >> ((s + 1) as u64)) & 1 == 0,
                    (mask >> ((s + 2) as u64)) & 1 == 0, (mask >> ((s + 3) as u64)) & 1 == 0;
        }
    }
    if mask != 0 {
        assert((mask >> t) & 1 == 1);
        assert((mask >> (4 * (t / 4))) & 0xf != 0) by (bit_vector) requires t < 64, (mask >> t) & 1 == 1;
    }
}

/// The first marked word, or 4.
#[inline(always)]
pub(crate) fn first_word(mask: u64) -> (r: usize)
    ensures
        r <= 4, r < 4 ==> word_mark(mask, r as int),
        forall|j: int| 0 <= j < r ==> !#[trigger] word_mark(mask, j),
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let r = if mask == 0 { 4 } else { (mask.trailing_zeros() / 16) as usize };
    proof { word_marks(mask, r as int); }
    r
}

/// As `first_word` for a block whose first `left` words do not count.
#[inline(always)]
pub(crate) fn first_word_from(mask: u64, left: usize) -> (r: usize)
    requires left < 4,
    ensures
        r <= 4 - left, r < 4 - left ==> word_mark(mask, left + r),
        forall|j: int| left <= j < left + r ==> !#[trigger] word_mark(mask, j),
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let rest = mask >> (16 * left);
    let r = if rest == 0 { 4 - left } else { (rest.trailing_zeros() / 16) as usize };
    proof {
        let l = left as u64;
        assert forall|j: int| 0 <= j < 4 implies
            #[trigger] word_mark(rest, j) == (j + left < 4 && word_mark(mask, left + j)) by {
            let k = j as u64;
            if j + left < 4 {
                assert(((mask >> (16 * l)) >> (16 * k)) & 0xffff == (mask >> (16 * (l + k))) & 0xffff) by (bit_vector)
                    requires l + k < 4;
            } else {
                assert(((mask >> (16 * l)) >> (16 * k)) & 0xffff == 0) by (bit_vector)
                    requires l + k >= 4, l < 4, k < 4;
            }
        }
        if rest != 0 { word_marks(rest, (rest.trailing_zeros() / 16) as int); }
        else {
            assert forall|j: int| 0 <= j < 4 implies !#[trigger] word_mark(rest, j) by {
                let k = j as u64;
                assert((0u64 >> (16 * k)) & 0xffff == 0) by (bit_vector);
            }
        }
        assert forall|j: int| left <= j < left + r implies !#[trigger] word_mark(mask, j) by {
            assert(!word_mark(rest, j - left));
        }
    }
    r
}

proof fn word_marks(mask: u64, r: int)
    requires r == (if mask == 0 { 4 } else { mask.trailing_zeros() as int / 16 }),
    ensures
        r <= 4, r < 4 ==> word_mark(mask, r),
        forall|j: int| 0 <= j < r ==> !#[trigger] word_mark(mask, j),
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let t = mask.trailing_zeros() as u64;
    let low = mask << sub(64, t);
    assert forall|j: int| 0 <= j < r implies !#[trigger] word_mark(mask, j) by {
        let s = (16 * j) as u64;
        if mask == 0 {
            assert((0u64 >> s) & 0xffff == 0) by (bit_vector);
        } else {
            assert(low == 0);
            assert((mask >> s) & 0xffff == 0) by (bit_vector)
                requires s + 16 <= t, t < 64, mask << sub(64, t) == 0;
        }
    }
    if mask != 0 {
        assert((mask >> t) & 1 == 1);
        assert((mask >> (16 * (t / 16))) & 0xffff != 0) by (bit_vector) requires t < 64, (mask >> t) & 1 == 1;
    }
}
}
