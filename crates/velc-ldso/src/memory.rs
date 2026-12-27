//! Memory that somebody else described: rows of equal cells and C strings.
//!
//! A `Row` is the right to read. It is made from nothing only where the text
//! says who promises the memory; every read below has to show that its cell is
//! one of the row.
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{PtrData, ptr_mut_from_data};
use vstd::{
    prelude::*,
    raw_ptr::{ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Row<T>(core::marker::PhantomData<T>);

verus! {

/// Cells that have a value and that nobody changes meanwhile, by index.
#[cfg(verus_keep_ghost)]
pub tracked struct Row<T> {
    pub tracked cells: Map<int, vstd::raw_ptr::PointsTo<T>>,
}

/// The address of cell `i` of a row at `p`.
pub open spec fn place<T>(p: *const T, i: int) -> *mut T {
    ptr_mut_from_data(PtrData { addr: (p@.addr + i * vstd::layout::size_of::<T>()) as usize, ..(p as *mut T)@ })
}

#[cfg(verus_keep_ghost)]
impl<T> Row<T> {
    /// The right to no cell.
    pub proof fn nothing() -> (tracked r: Self)
        ensures forall|p: *const T| #[trigger] r.holds(p, 0),
    {
        Row { cells: Map::tracked_empty() }
    }

    /// Here are the first `n` cells at `p`.
    pub open spec fn holds(self, p: *const T, n: int) -> bool {
        &&& 0 <= n && p@.addr + n * vstd::layout::size_of::<T>() <= usize::MAX
        &&& forall|i: int| 0 <= i < n ==> {
            &&& #[trigger] self.cells.dom().contains(i)
            &&& self.cells[i].ptr() == place(p, i)
            &&& self.cells[i].is_init()
        }
    }

    pub open spec fn at(self, i: int) -> T {
        self.cells[i].value()
    }
}

#[cfg(verus_keep_ghost)]
impl Row<u8> {
    /// The `n` bytes at `p` end with a zero byte.
    pub open spec fn text(self, p: *const u8, n: int) -> bool {
        &&& self.holds(p, n)
        &&& n > 0 && self.at(n - 1) == 0
    }

    /// The string at `a` here and the one at `b` in `other` are equal, and
    /// end after `k` bytes.
    pub open spec fn agrees(self, a: int, other: Row<u8>, b: int, k: int) -> bool {
        &&& 0 <= k && self.at(a + k) == 0 && other.at(b + k) == 0
        &&& forall|i: int| 0 <= i < k ==> #[trigger] self.at(a + i) == other.at(b + i) && self.at(a + i) != 0
    }

    pub open spec fn same(self, a: int, other: Row<u8>, b: int) -> bool {
        exists|k: int| #[trigger] self.agrees(a, other, b, k)
    }
}

/// Cell `i` of the row.
#[inline(always)]
pub fn cell<T>(p: *const T, i: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&Row<T>>) -> (at: *const T)
    requires row.holds(p, n), i <= n,
    ensures at as *mut T == place(p, i as int), at@.addr == p@.addr + i * vstd::layout::size_of::<T>(),
    opens_invariants none
    no_unwind
{
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        let w = vstd::layout::size_of::<T>() as int;
        assert(i * w <= n * w) by (nonlinear_arith) requires 0 <= i <= n, 0 <= w;
        assert(0 <= i * w) by (nonlinear_arith) requires 0 <= i, 0 <= w;
    }
    p.with_addr(p.addr() + i * size_of::<T>())
}

/// Read cell `i`.
#[inline(always)]
pub fn get<T: Copy>(p: *const T, i: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&Row<T>>) -> (v: T)
    requires row.holds(p, n), i < n,
    ensures v == row.at(i as int),
    opens_invariants none
    no_unwind
{
    let at = cell(p, i, Ghost(n), Tracked(row));
    *ptr_ref(at, Tracked(row.cells.tracked_borrow(i as int)))
}

/// Store into cell `i`.
#[inline(always)]
pub fn put<T>(p: *const T, i: usize, v: T, Ghost(n): Ghost<int>, Tracked(row): Tracked<&mut Row<T>>)
    requires old(row).holds(p, n), i < n,
    ensures
        final(row).holds(p, n), final(row).at(i as int) == v,
        forall|j: int| 0 <= j < n && j != i ==> #[trigger] final(row).at(j) == old(row).at(j),
    opens_invariants none
    no_unwind
{
    let at = cell(p, i, Ghost(n), Tracked(&*row));
    let tracked mut one = row.cells.tracked_remove(i as int);
    ptr_mut_write(at as *mut T, Tracked(&mut one), v);
    proof { row.cells.tracked_insert(i as int, one); }
}

/// The little-endian half word that starts at byte `i`.
pub open spec fn half(row: Row<u8>, i: int) -> u32 {
    (row.at(i) as u32) | (row.at(i + 1) as u32) << 8 | (row.at(i + 2) as u32) << 16 | (row.at(i + 3) as u32) << 24
}

/// The little-endian word that starts at byte `i`.
pub open spec fn word(row: Row<u8>, i: int) -> usize {
    (row.at(i) as usize) | (row.at(i + 1) as usize) << 8 | (row.at(i + 2) as usize) << 16
        | (row.at(i + 3) as usize) << 24 | (row.at(i + 4) as usize) << 32 | (row.at(i + 5) as usize) << 40
        | (row.at(i + 6) as usize) << 48 | (row.at(i + 7) as usize) << 56
}

/// Read four bytes.
#[inline(always)]
pub fn load_half(at: *const u8, i: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&Row<u8>>) -> (r: u32)
    requires row.holds(at, n), i + 4 <= n, n <= usize::MAX,
    ensures r == half(*row, i as int),
{
    (get(at, i, Ghost(n), Tracked(row)) as u32) | (get(at, i + 1, Ghost(n), Tracked(row)) as u32) << 8
        | (get(at, i + 2, Ghost(n), Tracked(row)) as u32) << 16 | (get(at, i + 3, Ghost(n), Tracked(row)) as u32) << 24
}

/// Read a word at any alignment.
#[inline(always)]
pub fn load(at: *const u8, i: usize, Ghost(n): Ghost<int>, Tracked(row): Tracked<&Row<u8>>) -> (r: usize)
    requires row.holds(at, n), i + 8 <= n, n <= usize::MAX,
    ensures r == word(*row, i as int),
{
    (get(at, i, Ghost(n), Tracked(row)) as usize) | (get(at, i + 1, Ghost(n), Tracked(row)) as usize) << 8
        | (get(at, i + 2, Ghost(n), Tracked(row)) as usize) << 16 | (get(at, i + 3, Ghost(n), Tracked(row)) as usize) << 24
        | (get(at, i + 4, Ghost(n), Tracked(row)) as usize) << 32 | (get(at, i + 5, Ghost(n), Tracked(row)) as usize) << 40
        | (get(at, i + 6, Ghost(n), Tracked(row)) as usize) << 48 | (get(at, i + 7, Ghost(n), Tracked(row)) as usize) << 56
}

/// Whether the C string at byte `a` of one text equals the one at `b` of another.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn same(p: *const u8, a: usize, Ghost(n): Ghost<int>, Tracked(left): Tracked<&Row<u8>>,
    q: *const u8, b: usize, Ghost(m): Ghost<int>, Tracked(right): Tracked<&Row<u8>>) -> (r: bool)
    requires left.text(p, n), a < n, right.text(q, m), b < m,
    ensures r == left.same(a as int, *right, b as int),
    opens_invariants none
    no_unwind
{
    let mut i: usize = 0;
    proof { broadcast use vstd::layout::layout_of_primitives; }
    loop
        invariant
            left.text(p, n), a + i < n, right.text(q, m), b + i < m,
            n <= usize::MAX, m <= usize::MAX,
            forall|j: int| 0 <= j < i ==> #[trigger] left.at(a + j) == right.at(b + j) && left.at(a + j) != 0,
        decreases n - a - i,
    {
        let x = get(p, a + i, Ghost(n), Tracked(left));
        let y = get(q, b + i, Ghost(m), Tracked(right));
        if x != y {
            proof {
                assert forall|k: int| !#[trigger] left.agrees(a as int, *right, b as int, k) by {
                    if left.agrees(a as int, *right, b as int, k) {
                        if k < i { assert(left.at(a + k) == right.at(b + k) && left.at(a + k) != 0); }
                        if k > i { assert(left.at(a + i as int) == right.at(b + i as int)); }
                    }
                }
            }
            return false;
        }
        if x == 0 {
            proof { assert(left.agrees(a as int, *right, b as int, i as int)); }
            return true;
        }
        i += 1;
    }
}

}
