//! What the masks of a vector comparison say. A mask of four words has 16 bits for
//! each word, the first one in the lowest bits.
use vstd::prelude::*;

verus! {

/// The mask marks word `j`.
pub(crate) open spec fn word_mark(mask: u64, j: int) -> bool {
    (mask >> ((16 * j) as u64)) & 0xffff != 0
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
