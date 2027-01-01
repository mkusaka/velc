//! The right to use an array of a C caller.
//!
//! Verified code cannot make an `Extent`. The scan entries borrow one for each array
//! as a precondition. Unverified entries make them from the same promise of the caller:
//! see I1 in docs/assumptions.md. Arrays that a call writes have an `Extent` of their own, lent
//! mutably, so what was known of the contents ends with a store. Arrays that it only
//! reads are shared, and may overlap or be the same.
#[cfg(not(verus_keep_ghost))]
use core::marker::PhantomData;
#[cfg(verus_keep_ghost)]
use velc_base::caller::in_allocation;
use velc_base::caller::ptr_add;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{ptr_mut_from_data, MemContents, PtrData};
use vstd::{
    prelude::*,
    raw_ptr::{ptr_mut_write, ptr_ref, PointsTo},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub(crate) struct Extent<T>(PhantomData<T>);

verus! {

/// The elements of one array, each with the right to use it.
#[cfg(verus_keep_ghost)]
pub(crate) tracked struct Extent<T> {
    tracked cells: Map<int, PointsTo<T>>,
    ghost base: *mut T,
    ghost n: nat,
}

pub(crate) open spec fn width_of<T>() -> int {
    vstd::layout::size_of::<T>() as int
}

/// The address of element `i`.
pub(crate) open spec fn place<T>(base: *mut T, i: int) -> *mut T {
    ptr_mut_from_data(PtrData { addr: (base@.addr + i * width_of::<T>()) as usize, ..base@ })
}

/// The address of an element does not wrap.
proof fn inside<T>(start: int, i: int, n: int)
    requires 0 <= i <= n, 0 <= start, start + n * width_of::<T>() <= usize::MAX,
    ensures 0 <= i * width_of::<T>(), start + i * width_of::<T>() <= usize::MAX,
{
    vstd::arithmetic::mul::lemma_mul_inequality(i, n, width_of::<T>());
    vstd::arithmetic::mul::lemma_mul_nonnegative(i, width_of::<T>());
}

impl<T> Extent<T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.base@.addr + self.n * width_of::<T>() <= usize::MAX
        &&& in_allocation(self.base, self.n * width_of::<T>())
        &&& forall|i: int| #![trigger self.cells.dom().contains(i)] #![trigger self.cells[i]]
            0 <= i < self.n ==> self.cells.dom().contains(i) && self.cells[i].ptr() == place(self.base, i)
    }

    /// The pointer to the first element.
    pub(crate) closed spec fn start(self) -> *mut T {
        self.base
    }

    /// What is in the array. An element need not have a value.
    pub(crate) closed spec fn image(self) -> Seq<Option<T>> {
        Seq::new(self.n, |i: int| match self.cells[i].opt_value() {
            MemContents::Init(v) => Some(v),
            MemContents::Uninit => None,
        })
    }

    /// `p` is the array, and it begins with the values of `view`.
    pub(crate) open spec fn shows(self, p: *const T, view: Seq<T>) -> bool {
        &&& self.start() == p as *mut T
        &&& view.len() <= self.image().len()
        &&& forall|i: int| 0 <= i < view.len() ==> self.image()[i] == Some(#[trigger] view[i])
    }

    /// Only an array without elements can be at address zero, or unaligned.
    pub(crate) proof fn place_of(tracked &self)
        ensures
            self.start()@.addr + self.image().len() * width_of::<T>() <= usize::MAX,
            self.image().len() > 0 ==> self.start()@.addr != 0
                && self.start()@.addr as nat % vstd::layout::align_of::<T>() == 0,
    {
        use_type_invariant(self);
        if self.n > 0 {
            let tracked first = self.cells.tracked_borrow(0);
            first.is_nonnull();
            first.is_aligned();
            assert(0 * width_of::<T>() == 0) by (nonlinear_arith);
            assert(self.cells[0].ptr()@.addr == self.base@.addr);
        }
    }

    /// Takes the elements from `k` on away.
    pub(crate) proof fn split_off(tracked &mut self, k: int) -> (tracked tail: Self)
        requires 0 <= k <= old(self).image().len(),
        ensures
            final(self).start() == old(self).start(),
            final(self).image() == old(self).image().take(k),
            tail.start() == place(old(self).start(), k),
            tail.image() == old(self).image().skip(k),
    {
        use_type_invariant(&*self);
        let n = self.n;
        let all = self.cells;
        let base = self.base;
        inside::<T>(base@.addr as int, k, n as int);
        vstd::arithmetic::mul::lemma_mul_inequality(k, n as int, width_of::<T>());
        assert(in_allocation(base, k * width_of::<T>()));
        self.n = k as nat;
        let tracked back = self.cells.tracked_remove_keys(vstd::set_lib::set_int_range(k, n as int));
        let tracked cells = Map::tracked_map_keys(back,
            Map::new(vstd::set_lib::set_int_range(0, n - k), |i: int| i + k));
        assert((n - k) * width_of::<T>() + k * width_of::<T>() == n * width_of::<T>()) by (nonlinear_arith);
        vstd::arithmetic::mul::lemma_mul_nonnegative(n - k, width_of::<T>());
        assert(in_allocation(place(base, k), (n - k) * width_of::<T>()));
        assert forall|i: int| 0 <= i < n - k implies cells.dom().contains(i)
            && (#[trigger] cells[i]).ptr() == place(place(base, k), i) by {
            assert(all.dom().contains(i + k));
            assert(cells[i] == all[i + k]);
            inside::<T>(base@.addr as int, i + k, n as int);
            assert((i + k) * width_of::<T>() == i * width_of::<T>() + k * width_of::<T>()) by (nonlinear_arith);
        }
        let tracked tail = Extent { cells, base: place(base, k), n: (n - k) as nat };
        assert(self.image() =~= old(self).image().take(k));
        assert(tail.image() =~= old(self).image().skip(k));
        tail
    }

    /// Gives the elements behind the last one back.
    pub(crate) proof fn join(tracked &mut self, tracked tail: Self)
        requires tail.start() == place(old(self).start(), old(self).image().len() as int),
            old(self).start()@.addr + (old(self).image().len() + tail.image().len()) * width_of::<T>() <= usize::MAX,
        ensures
            final(self).start() == old(self).start(),
            final(self).image() == old(self).image() + tail.image(),
    {
        use_type_invariant(&*self);
        use_type_invariant(&tail);
        let k = self.n as int;
        let m = tail.n as int;
        let base = self.base;
        let front = self.cells;
        let w = width_of::<T>();
        inside::<T>(base@.addr as int, k as int, k as int);
        vstd::arithmetic::mul::lemma_mul_nonnegative(k as int, w);
        vstd::arithmetic::mul::lemma_mul_nonnegative(m as int, w);
        assert((k + m) * w == k * w + m * w) by (nonlinear_arith);
        assert(in_allocation(base, (k + m) * w));
        let tracked Extent { cells, .. } = tail;
        let tracked moved = Map::tracked_map_keys(cells,
            Map::new(vstd::set_lib::set_int_range(k, k + m), |i: int| i - k));
        self.cells.tracked_union_prefer_right(moved);
        assert forall|i: int| 0 <= i < k + m implies self.cells.dom().contains(i)
            && (#[trigger] self.cells[i]).ptr() == place(base, i) by {
            inside::<T>(base@.addr as int, i, k + m);
            if i < k {
                assert(front.dom().contains(i));
                assert(self.cells[i] == front[i]);
            } else {
                inside::<T>(base@.addr as int, k, k + m);
                assert(cells.dom().contains(i - k));
                assert(self.cells[i] == cells[i - k]);
                assert((i - k) * width_of::<T>() + k * width_of::<T>() == i * width_of::<T>()) by (nonlinear_arith);
            }
        }
        self.n = (k + m) as nat;
        assert(self.image() =~= old(self).image() + tail.image());
    }
}

#[cfg(target_arch = "aarch64")]
impl Extent<i32> {
    /// Borrow the initialized prefix without copying its permissions.
    pub(crate) proof fn read_words(tracked &self, p: *const i32, view: Seq<i32>) -> (tracked m: &Map<int, PointsTo<i32>>)
        requires self.shows(p, view),
        ensures forall |i: int| 0 <= i < view.len() ==> #[trigger] m.dom().contains(i) &&
            m[i].ptr()@.addr == p@.addr + 4 * i && m[i].ptr()@.provenance == p@.provenance &&
            m[i].is_init() && m[i].value() == #[trigger] view[i],
    {
        broadcast use vstd::layout::layout_of_primitives;
        use_type_invariant(self);
        assert(width_of::<i32>() == 4);
        assert forall |i: int| 0 <= i < view.len() implies self.cells.dom().contains(i) &&
            self.cells[i].ptr()@.addr == p@.addr + 4 * i && self.cells[i].ptr()@.provenance == p@.provenance &&
            self.cells[i].is_init() && self.cells[i].value() == #[trigger] view[i] by {
            inside::<i32>(self.base@.addr as int, i, self.n as int);
            assert(self.image()[i] == Some(view[i]));
            assert(self.cells[i].ptr() == place(self.base, i));
            assert(self.cells[i].opt_value() == MemContents::Init(view[i]));
        }
        &self.cells
    }
}

impl Extent<u8> {
    /// Lend the scanner the existing permissions, including their provenance.
    pub(crate) proof fn read(tracked &self, p: *const u8, view: Seq<u8>) -> (tracked r: &crate::strings::length::Rights)
        requires self.shows(p, view),
        ensures crate::strings::length::scan_right(*r, p, view),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        self.bytes_of();
        use_type_invariant(self);
        assert(p@.addr == self.start()@.addr);
        assert(p@.addr + view.len() <= usize::MAX);
        assert(width_of::<u8>() == 1) by { broadcast use vstd::layout::layout_of_primitives; }
        assert(self.n * width_of::<u8>() == self.n) by (nonlinear_arith)
            requires width_of::<u8>() == 1;
        assert(in_allocation(p as *mut u8, view.len() as int));
        assert forall|i: int| 0 <= i < view.len() implies self.cells.dom().contains(i) &&
            self.cells[i].ptr() == crate::caller::place(p as *mut u8, i) &&
            self.cells[i].is_init() && (#[trigger] self.cells[i]).value() == view[i] by {
            assert(self.image()[i] == Some(view[i]));
            assert(self.cells[i].ptr() == place(self.base, i));
            assert(self.cells[i].opt_value() == MemContents::Init(view[i]));
        }
        assert(crate::strings::length::scan_right(self.cells, p, view));
        &self.cells
    }

    /// As `place_of`: the size of an element is one.
    pub(crate) proof fn bytes_of(tracked &self)
        ensures
            width_of::<u8>() == 1,
            self.start()@.addr + self.image().len() <= usize::MAX,
            self.image().len() > 0 ==> self.start()@.addr != 0,
            forall|i: int| 0 <= i <= self.image().len() ==>
                (#[trigger] place(self.start(), i))@.addr == self.start()@.addr + i,
    {
        broadcast use vstd::layout::layout_of_primitives;
        self.place_of();
        assert(width_of::<u8>() == 1);
        let w = width_of::<u8>();
        let n = self.image().len();
        assert(n * w == n) by (nonlinear_arith) requires w == 1;
    }
}

/// The address of element `i` in the borrowed array.
#[inline(always)]
pub(crate) fn element<T>(p: *mut T, i: usize, Tracked(mem): Tracked<&Extent<T>>) -> (r: *mut T)
    requires mem.start() == p, i < mem.image().len(),
    ensures r == place(p, i as int),
    opens_invariants none
    no_unwind
{
    proof {
        use_type_invariant(mem);
        inside::<T>(p@.addr as int, i as int, mem.n as int);
        vstd::arithmetic::mul::lemma_mul_inequality(i as int, mem.n as int, width_of::<T>());
    }
    // SAFETY: the offset stays inside the borrowed array.
    unsafe { ptr_add(p, i) }
}

/// Element `i`.
#[inline(always)]
pub(crate) fn load<T: Copy>(p: *const T, i: usize, Tracked(mem): Tracked<&Extent<T>>,
    Ghost(view): Ghost<Seq<T>>) -> (v: T)
    requires mem.shows(p, view), i < view.len(),
    ensures v == view[i as int],
{
    proof { use_type_invariant(mem); assert(mem.image()[i as int] == Some(view[i as int])); }
    let q = element(p as *mut T, i, Tracked(mem));
    *ptr_ref(q as *const T, Tracked(mem.cells.tracked_borrow(i as int)))
}

/// Stores into element `i`. Nothing that was known of it before is true of `final(mem)`.
#[inline(always)]
pub(crate) fn store<T>(p: *mut T, i: usize, v: T, Tracked(mem): Tracked<&mut Extent<T>>)
    requires old(mem).start() == p, i < old(mem).image().len(),
    ensures final(mem).start() == p, final(mem).image() == old(mem).image().update(i as int, Some(v)),
{
    proof {
        use_type_invariant(&*mem);
        assert(mem.cells[i as int].ptr() == place(p, i as int));
    }
    put(element(p, i, Tracked(&*mem)), Ghost(i as int), v, Tracked(&mut mem.cells));
    proof { assert(mem.image() =~= old(mem).image().update(i as int, Some(v))); }
}

/// Copy a measured prefix without rescanning it for a terminator.
#[inline(always)]
pub(crate) fn copy_prefix<T: Copy>(d: *mut T, s: *const T, n: usize,
    Tracked(dst): Tracked<&mut Extent<T>>, Tracked(src): Tracked<&Extent<T>>, Ghost(view): Ghost<Seq<T>>)
    requires src.shows(s, view), old(dst).start() == d, n <= view.len(), n <= old(dst).image().len(),
    ensures final(dst).start() == d, final(dst).image().len() == old(dst).image().len(),
        forall |k: int| 0 <= k < final(dst).image().len() ==> #[trigger] final(dst).image()[k] ==
            if k < n { Some(view[k]) } else { old(dst).image()[k] },
{
    let mut i = 0;
    while i < n
        invariant src.shows(s, view), dst.start() == d, i <= n <= view.len(),
            n <= dst.image().len() == old(dst).image().len(),
            forall |k: int| 0 <= k < dst.image().len() ==> #[trigger] dst.image()[k] ==
                if k < i { Some(view[k]) } else { old(dst).image()[k] },
        decreases n - i,
    {
        let value = load(s, i, Tracked(src), Ghost(view));
        store(d, i, value, Tracked(&mut *dst));
        i += 1;
    }
}

#[inline(always)]
fn put<T>(at: *mut T, Ghost(i): Ghost<int>, v: T, Tracked(cells): Tracked<&mut Map<int, PointsTo<T>>>)
    requires old(cells).dom().contains(i), old(cells)[i].ptr() == at,
    ensures
        final(cells).dom() == old(cells).dom(),
        final(cells)[i].ptr() == at, final(cells)[i].opt_value() == MemContents::Init(v),
        forall|j: int| j != i ==> #[trigger] final(cells)[j] == old(cells)[j],
    opens_invariants none
    no_unwind
{
    let tracked mut cell = cells.tracked_remove(i);
    ptr_mut_write(at, Tracked(&mut cell), v);
    proof {
        cells.tracked_insert(i, cell);
        assert(cells.dom() =~= old(cells).dom());
    }
}
}
