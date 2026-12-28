//! Packed relative relocations.
#[cfg(verus_keep_ghost)]
use super::memory::Row;
use super::memory::get;
#[cfg(verus_keep_ghost)]
use super::records::given;
use super::records::words;
use super::stores::RELATIVE;
use core::ptr;
use vstd::prelude::*;

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Work;

verus! {

/// The object that the loader put at `base` has this table: the caller says so.
pub uninterp spec fn table_of(base: usize, table: *const usize) -> bool;

/// A table of relocations that is worked off once, in its order. Whoever writes to a place
/// has to show that the next relocation names it, and then goes on to the one after.
#[cfg(verus_keep_ghost)]
pub tracked struct Work {
    tracked row: &'static Row<usize>,
    ghost table: *const usize,
    ghost cells: int,
    ghost base: usize,
    /// The next relocation: word and bit, or entry.
    ghost next: (int, int),
}

#[cfg(verus_keep_ghost)]
impl Work {
    pub closed spec fn file_words(self) -> Row<usize> { *self.row }
    pub closed spec fn origin(self) -> usize { self.base }
    pub closed spec fn due(self) -> (int, int) { self.next }
    pub closed spec fn works_off(self, table: *const usize, cells: int) -> bool {
        self.table == table && self.cells == cells && self.row.holds(table, cells)
    }

    /// All but the next one is as it was.
    pub open spec fn onward(self, before: Self) -> bool {
        &&& self.file_words() == before.file_words() && self.origin() == before.origin()
        &&& forall|t: *const usize, n: int| self.works_off(t, n) == before.works_off(t, n)
    }

    proof fn new(tracked row: &'static Row<usize>, base: usize, table: *const usize, cells: int) -> (tracked r: Self)
        requires row.holds(table, cells), table_of(base, table),
        ensures r.file_words() == *row, r.origin() == base, r.works_off(table, cells), r.due() == (0int, 0int),
    {
        Work { row, table, cells, base, next: (0, 0) }
    }

    /// The next bit of a word names nothing.
    proof fn pass_bit(tracked &mut self)
        requires
            0 <= old(self).due().1 < 63, old(self).file_words().at(old(self).due().0) & 1 != 0,
            (old(self).file_words().at(old(self).due().0) >> ((old(self).due().1 + 1) as usize)) & 1 == 0,
        ensures final(self).onward(*old(self)), final(self).due() == (old(self).due().0, old(self).due().1 + 1),
    {
        self.next = (self.next.0, self.next.1 + 1);
    }

    /// All bits of a word are done.
    proof fn pass_word(tracked &mut self)
        requires old(self).due().1 == 63,
        ensures final(self).onward(*old(self)), final(self).due() == (old(self).due().0 + 1, 0int),
    {
        self.next = (self.next.0 + 1, 0);
    }

    /// The next entry of a RELA table is not relative.
    proof fn pass_entry(tracked &mut self)
        requires old(self).due().1 == 0, old(self).file_words().at(3 * old(self).due().0 + 1) as u32 != RELATIVE,
        ensures final(self).onward(*old(self)), final(self).due() == (old(self).due().0 + 1, 0int),
    {
        self.next = (self.next.0 + 1, 0);
    }
}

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
/// eight on, and is that of the object at `base`. It names words of the object, which
/// may be written. musl trusts a file as much.
pub unsafe fn packed(base: usize, table: *const usize, bytes: usize)
    requires given(table, bytes), table_of(base, table),
{
    let n = bytes / 8;
    let row = unsafe { words(table, bytes) };
    let tracked mut work = Work::new(*row.borrow(), base, table, bytes as int / 8);
    let mut place: usize = 0;
    let mut k: usize = 0;
    while k < n
        invariant
            row@.holds(table, n as int), k <= n, place == relr_place(*row@, base, k as int),
            work.file_words() == *row@, work.origin() == base, work.works_off(table, n as int), work.due() == (k as int, 0int),
        decreases n - k,
    {
        let word = get(table, k, Ghost(n as int), row);
        if word & 1 == 0 {
            place = base.wrapping_add(word);
            unsafe { adjust(place, base, Ghost(table), Ghost(n as int), Tracked(&mut work)) };
            place = place.wrapping_add(8);
        } else {
            let mut b: usize = 0;
            while b < 63
                invariant
                    b <= 63, row@.holds(table, n as int), k < n, word == row@.at(k as int), word & 1 != 0, place == relr_place(*row@, base, k as int),
                    work.file_words() == *row@, work.origin() == base, work.works_off(table, n as int), work.due() == (k as int, b as int),
                decreases 63 - b,
            {
                if (word >> (b + 1)) & 1 != 0 {
                    unsafe { adjust(place.wrapping_add(8 * b), base, Ghost(table), Ghost(n as int), Tracked(&mut work)) };
                } else {
                    proof { work.pass_bit(); }
                }
                b += 1;
            }
            proof { work.pass_word(); }
            place = place.wrapping_add(504);
        }
        k += 1;
    }
    // Each word that the table names has the base once.
    assert(work.due() == (n as int, 0int));
}

/// The relative relocations of a RELA table, all others left alone. This is
/// the first code of the interpreter: nothing in it needs a relocated address.
///
/// # Safety
/// As for `packed`.
#[inline(always)]
pub unsafe fn relative(base: usize, table: *const usize, bytes: usize)
    requires given(table, bytes), table_of(base, table),
{
    let n = bytes / 24;
    let ghost cells = bytes as int / 8;
    let row = unsafe { words(table, bytes) };
    let tracked mut work = Work::new(*row.borrow(), base, table, cells);
    let mut k: usize = 0;
    while k < n
        invariant
            row@.holds(table, cells), k <= n, 3 * n <= cells <= usize::MAX,
            work.file_words() == *row@, work.origin() == base, work.works_off(table, cells), work.due() == (k as int, 0int),
        decreases n - k,
    {
        let info = get(table, 3 * k + 1, Ghost(cells), row);
        if info as u32 == RELATIVE {
            let offset = get(table, 3 * k, Ghost(cells), row);
            let addend = get(table, 3 * k + 2, Ghost(cells), row);
            unsafe { settle(base.wrapping_add(offset), base.wrapping_add(addend), Ghost(table), Ghost(cells), Tracked(&mut work)) };
        } else {
            proof { work.pass_entry(); }
        }
        k += 1;
    }
    // Each relative one was done once.
    assert(work.due() == (n as int, 0int));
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
unsafe fn settle(at: usize, value: usize, Ghost(table): Ghost<*const usize>, Ghost(cells): Ghost<int>, Tracked(work): Tracked<&mut Work>)
    requires
        old(work).works_off(table, cells), old(work).due().1 == 0, 0 <= 3 * old(work).due().0 < cells - 2,
        rela_names(old(work).file_words(), old(work).origin(), old(work).due().0, at, value),
    ensures final(work).onward(*old(work)), final(work).due() == (old(work).due().0 + 1, 0int),
{
    // SAFETY: as for `adjust`.
    unsafe { ptr::with_exposed_provenance_mut::<usize>(at).write_unaligned(value) }
}

/// Add `base` to the word at `at`.
///
/// # Safety
/// The precondition says that the next relocation of the table names it; that such a word may be
/// written is the promise of `packed`. It can have any address.
#[verifier::external_body]
#[inline(always)]
unsafe fn adjust(at: usize, base: usize, Ghost(table): Ghost<*const usize>, Ghost(cells): Ghost<int>, Tracked(work): Tracked<&mut Work>)
    requires
        old(work).works_off(table, cells), base == old(work).origin(), 0 <= old(work).due().0 < cells, 0 <= old(work).due().1 < 63,
        relr_names(old(work).file_words(), base, old(work).due().0, old(work).due().1 as usize, at),
        old(work).file_words().at(old(work).due().0) & 1 == 0 ==> old(work).due().1 == 0,
    ensures
        final(work).onward(*old(work)),
        final(work).due() == if old(work).file_words().at(old(work).due().0) & 1 == 0 { (old(work).due().0 + 1, 0int) }
            else { (old(work).due().0, old(work).due().1 + 1) },
{
    let at = ptr::with_exposed_provenance_mut::<usize>(at);
    // SAFETY: as above.
    unsafe { at.write_unaligned(at.read_unaligned().wrapping_add(base)) }
}

}
