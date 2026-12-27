//! Packed relative relocations.
use super::memory::{Row, get};
#[cfg(verus_keep_ghost)]
use super::records::given;
use super::records::words;
use super::stores::RELATIVE;
use core::ptr;
use vstd::prelude::*;

verus! {

/// Where the words after word `k` of the table go on.
pub open spec fn relr_place(row: Row<usize>, base: usize, k: int) -> usize
    decreases k,
{
    if k <= 0 { 0 } else if row.at(k - 1) & 1 == 0 {
        base.wrapping_add(row.at(k - 1)).wrapping_add(8)
    } else {
        relr_place(row, base, k - 1).wrapping_add(504)
    }
}

/// Word `k` of the table names this place, by itself or by bit `b + 1`.
pub open spec fn relr_names(row: Row<usize>, base: usize, k: int, b: usize, at: usize) -> bool {
    if row.at(k) & 1 == 0 {
        at == base.wrapping_add(row.at(k))
    } else {
        &&& b < 63 && (row.at(k) >> ((b + 1) as usize)) & 1 != 0
        &&& at == relr_place(row, base, k).wrapping_add((8 * b) as usize)
    }
}

/// Add the base to every word that the table names.
///
/// # Safety
/// The precondition: the table of `bytes` bytes is there, from a multiple of
/// eight on. It names words of the object, which may be written. musl trusts a
/// file as much.
pub unsafe fn packed(base: usize, table: *const usize, bytes: usize)
    requires given(table, bytes),
{
    let n = bytes / 8;
    let row = unsafe { words(table, bytes) };
    let mut place: usize = 0;
    let mut k: usize = 0;
    while k < n
        invariant row@.holds(table, n as int), k <= n, place == relr_place(*row@, base, k as int),
        decreases n - k,
    {
        let word = get(table, k, Ghost(n as int), row);
        if word & 1 == 0 {
            place = base.wrapping_add(word);
            unsafe { adjust(place, base, Ghost((table, n as int, k as int, 0usize)), row) };
            place = place.wrapping_add(8);
        } else {
            let mut b: usize = 0;
            while b < 63
                invariant
                    b <= 63, row@.holds(table, n as int), k < n, word == row@.at(k as int), word & 1 != 0, place == relr_place(*row@, base, k as int),
                decreases 63 - b,
            {
                if (word >> (b + 1)) & 1 != 0 {
                    unsafe { adjust(place.wrapping_add(8 * b), base, Ghost((table, n as int, k as int, b)), row) };
                }
                b += 1;
            }
            place = place.wrapping_add(504);
        }
        k += 1;
    }
}

/// The relative relocations of a RELA table, all others left alone. This is
/// the first code of the interpreter: nothing in it needs a relocated address.
///
/// # Safety
/// As for `packed`.
#[inline(always)]
pub unsafe fn relative(base: usize, table: *const usize, bytes: usize)
    requires given(table, bytes),
{
    let n = bytes / 24;
    let ghost cells = bytes as int / 8;
    let row = unsafe { words(table, bytes) };
    let mut k: usize = 0;
    while k < n
        invariant row@.holds(table, cells), k <= n, 3 * n <= cells <= usize::MAX,
        decreases n - k,
    {
        let info = get(table, 3 * k + 1, Ghost(cells), row);
        if info as u32 == RELATIVE {
            let offset = get(table, 3 * k, Ghost(cells), row);
            let addend = get(table, 3 * k + 2, Ghost(cells), row);
            unsafe { settle(base.wrapping_add(offset), base.wrapping_add(addend), Ghost(base), Ghost((table, cells, k as int)), row) };
        }
        k += 1;
    }
}

/// Entry `k` of a RELA table is relative and has this place and this value.
pub open spec fn rela_names(row: Row<usize>, base: usize, k: int, at: usize, value: usize) -> bool {
    &&& row.at(3 * k + 1) as u32 == RELATIVE
    &&& at == base.wrapping_add(row.at(3 * k)) && value == base.wrapping_add(row.at(3 * k + 2))
}

/// Store a word at any address. The places come from the table, so the loop
/// cannot become a call.
///
/// # Safety
/// As for `adjust`.
#[verifier::external_body]
#[inline(always)]
unsafe fn settle(at: usize, value: usize, Ghost(base): Ghost<usize>, Ghost(from): Ghost<(*const usize, int, int)>,
    Tracked(row): Tracked<&Row<usize>>)
    requires row.holds(from.0, from.1), 0 <= 3 * from.2 < from.1 - 2, rela_names(*row, base, from.2, at, value),
{
    // SAFETY: as for `adjust`.
    unsafe { ptr::with_exposed_provenance_mut::<usize>(at).write_unaligned(value) }
}

/// Add `base` to the word at `at`.
///
/// # Safety
/// The precondition says that the table names it; that such a word may be
/// written is the promise of `packed`. It can have any address.
#[verifier::external_body]
#[inline(always)]
unsafe fn adjust(at: usize, base: usize, Ghost(from): Ghost<(*const usize, int, int, usize)>,
    Tracked(row): Tracked<&Row<usize>>)
    requires row.holds(from.0, from.1), 0 <= from.2 < from.1, relr_names(*row, base, from.2, from.3, at),
{
    let at = ptr::with_exposed_provenance_mut::<usize>(at);
    // SAFETY: as above.
    unsafe { at.write_unaligned(at.read_unaligned().wrapping_add(base)) }
}

}
