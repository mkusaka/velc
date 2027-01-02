//! The right to use an array of a C caller.
//!
//! Scan entries borrow caller extents under I14. An exclusive write loan
//! starts at its destination. Read views can start at different offsets in the
//! same shared extent; neither view duplicates any cell permission.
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

    /// A zero-length extent does not own a cell, even at an arbitrary address.
    pub(crate) proof fn empty(p: *mut T) -> (tracked r: Self)
        ensures r.start() == p, r.image().len() == 0,
    {
        assert(0 * width_of::<T>() == 0) by(nonlinear_arith);
        Self { cells: Map::tracked_empty(), base: p, n: 0 }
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

    pub(crate) closed spec fn read_origin(self, p: *const T) -> int {
        if p as *mut T == self.start() || width_of::<T>() == 0 { 0 }
        else { (p@.addr - self.start()@.addr) / width_of::<T>() }
    }

    /// An initialized read view may start inside this extent. An empty one needs no bytes.
    pub(crate) open spec fn shows_read(self, p: *const T, view: Seq<T>) -> bool {
        view.len() == 0 || self.shows(p, view) || {
            let k = self.read_origin(p);
            &&& 0 <= k && k + view.len() <= self.image().len()
            &&& p as *mut T == place(self.start(), k)
            &&& forall |i: int| 0 <= i < view.len() ==> self.image()[k+i] == Some(#[trigger] view[i])
        }
    }

    pub(crate) proof fn read_window(tracked &self, p: *const T, view: Seq<T>)
        requires self.shows_read(p, view),
        ensures p@.addr + view.len() * width_of::<T>() <= usize::MAX,
            view.len() > 0 ==> 0 <= self.read_origin(p) && self.read_origin(p) + view.len() <= self.image().len(),
            in_allocation(p as *mut T, view.len() * width_of::<T>()),
            forall |i: int| 0 <= i < view.len() ==>
                #[trigger] place(p as *mut T, i) == place(self.start(), self.read_origin(p) + i),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        use_type_invariant(self);
        if view.len() > 0 {
            let k = self.read_origin(p);
            let w = width_of::<T>();
            assert((p as *mut T)@ == p@);
            if self.shows(p, view) {
                assert(p as *mut T == self.base && k == 0);
                assert(k*w == 0) by (nonlinear_arith) requires k == 0;
            } else {
                assert(p as *mut T == place(self.base, k));
                inside::<T>(self.base@.addr as int, k, self.n as int);
                assert(place(self.base, k)@.addr == self.base@.addr + k*w);
                assert(place(self.base, k)@.provenance == self.base@.provenance);
            }
            assert(p@.addr == self.base@.addr + k*w && p@.provenance == self.base@.provenance);
            vstd::arithmetic::mul::lemma_mul_inequality(k+view.len(), self.n as int, w);
            vstd::arithmetic::mul::lemma_mul_nonnegative(view.len() as int, w);
            assert((k+view.len())*w == k*w + view.len()*w) by (nonlinear_arith);
            assert forall |i: int| 0 <= i < view.len() implies
                #[trigger] place(p as *mut T, i) == place(self.start(), k+i) by {
                inside::<T>(self.base@.addr as int, k+i, self.n as int);
                assert((k+i)*w == k*w+i*w) by (nonlinear_arith);
            }
        }
    }

    /// The same read loan covers a suffix at a different start.
    pub(crate) proof fn lends_suffix(tracked &self, p: *const T, view: Seq<T>, k: int)
        requires self.shows(p, view), 0 <= k <= view.len(), width_of::<T>() > 0,
        ensures self.shows_read(place(p as *mut T, k) as *const T, view.skip(k)),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        use_type_invariant(self);
        let w = width_of::<T>();
        let tail = place(p as *mut T, k) as *const T;
        inside::<T>(p@.addr as int, k, self.n as int);
        if k > 0 {
            assert(k*w > 0) by (nonlinear_arith) requires k > 0, w > 0;
            assert(tail@.addr == p@.addr + k*w && tail@.addr > p@.addr);
            assert(tail as *mut T != self.start());
            assert(tail@.addr - self.start()@.addr == k*w);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k*w, w, k, 0);
            assert(self.read_origin(tail) == k);
        } else {
            assert(k*w == 0) by (nonlinear_arith) requires k == 0;
            assert(place(p as *mut T, k) == p as *mut T);
            assert(tail as *mut T == self.start());
        }
        assert(self.read_origin(tail) == k);
        assert forall |j: int| 0 <= j < view.skip(k).len() implies
            self.image()[k+j] == Some(#[trigger] view.skip(k)[j]) by {
            assert(view[k+j] == view.skip(k)[j]);
        }
    }

    pub(crate) proof fn read_prefix(tracked &self, p: *const T, view: Seq<T>, n: nat)
        requires self.shows_read(p, view), n <= view.len(),
        ensures self.shows_read(p, view.take(n as int)),
    {
        let k = self.read_origin(p);
        let prefix = view.take(n as int);
        assert forall |i: int| 0 <= i < prefix.len() implies
            self.image()[k+i] == Some(#[trigger] prefix[i]) by {
            assert(prefix[i] == view[i]);
        }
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
        ensures crate::strings::block::word_right(*m, p, view),
    {
        broadcast use vstd::layout::layout_of_primitives;
        use_type_invariant(self);
        assert(width_of::<i32>() == 4);
        assert forall |i: int| #![trigger self.cells.dom().contains(i)] #![trigger self.cells[i]]
            0 <= i < view.len() implies self.cells.dom().contains(i) &&
            self.cells[i].ptr()@.addr == p@.addr + 4 * i && self.cells[i].ptr()@.provenance == p@.provenance &&
            self.cells[i].is_init() && self.cells[i].value() == view[i] by {
            inside::<i32>(self.base@.addr as int, i, self.n as int);
            assert(self.image()[i] == Some(view[i]));
            assert(self.cells[i].ptr() == place(self.base, i));
            assert(self.cells[i].opt_value() == MemContents::Init(view[i]));
        }
        assert(crate::strings::block::word_right(self.cells, p, view));
        &self.cells
    }
}

impl Extent<u8> {
    /// A suffix of an existing read view uses the same cells.
    pub(crate) proof fn lends_read_bytes(tracked &self, p: *const u8, view: Seq<u8>, k: int)
        requires self.shows_read(p, view), 0 <= k < view.len(),
        ensures self.shows_read(place(p as *mut u8, k) as *const u8, view.skip(k)),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        crate::caller::layouts();
        self.read_window(p, view);
        self.place_of();
        let i = self.read_origin(p);
        let tail = place(p as *mut u8, k) as *const u8;
        assert(tail as *mut u8 == place(self.start(), i+k));
        assert(tail@.addr == self.start()@.addr + i+k);
        assert(self.read_origin(tail) == i+k);
        assert forall |j: int| 0 <= j < view.skip(k).len() implies
            self.image()[i+k+j] == Some(#[trigger] view.skip(k)[j]) by {
            assert(view.skip(k)[j] == view[k+j]);
            if self.shows(p, view) { assert(i == 0); }
        }
    }

    /// Lend the scanner the existing permissions, including their provenance.
    pub(crate) proof fn read(tracked &self, p: *const u8, view: Seq<u8>) -> (tracked r: &crate::strings::length::Rights)
        requires self.shows_read(p, view),
        ensures crate::strings::length::scan_right(*r, p, view),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        crate::caller::layouts();
        self.bytes_of();
        self.read_window(p, view);
        use_type_invariant(self);
        let from = if view.len() == 0 { 0 } else { self.read_origin(p) };
        assert forall|j: int| #![trigger self.cells.dom().contains(j)] #![trigger self.cells[j]]
            from <= j < from + view.len() implies self.cells.dom().contains(j) &&
            self.cells[j].ptr() == crate::caller::place(p as *mut u8, j-from) &&
            self.cells[j].is_init() && self.cells[j].value() == view[j-from] by {
            let i = j-from;
            assert(self.image()[from+i] == Some(view[i]));
            assert(self.cells[j].ptr() == place(self.base, j));
            assert(self.cells[j].opt_value() == MemContents::Init(view[i]));
        }
        assert(crate::strings::length::scan_lanes(self.cells, p, view, from));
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
pub(crate) fn read_element<T>(p: *const T, i: usize, Tracked(mem): Tracked<&Extent<T>>,
    Ghost(view): Ghost<Seq<T>>) -> (r: *mut T)
    requires mem.shows_read(p, view), i < view.len(),
    ensures r == place(p as *mut T, i as int),
    opens_invariants none
    no_unwind
{
    proof {
        mem.read_window(p, view);
        vstd::arithmetic::mul::lemma_mul_inequality(i as int, view.len() as int, width_of::<T>());
        vstd::arithmetic::mul::lemma_mul_nonnegative(i as int, width_of::<T>());
        assert(in_allocation(p as *mut T, i * width_of::<T>()));
    }
    // SAFETY: the checked view lies inside the original array.
    unsafe { ptr_add(p as *mut T, i) }
}

/// Element `i` of a read view, sharing the owner's original cell permission.
#[inline(always)]
pub(crate) fn load<T: Copy>(p: *const T, i: usize, Tracked(mem): Tracked<&Extent<T>>,
    Ghost(view): Ghost<Seq<T>>) -> (v: T)
    requires mem.shows_read(p, view), i < view.len(),
    ensures v == view[i as int],
{
    let q = read_element(p, i, Tracked(mem), Ghost(view));
    load_at(q, Ghost(p), Ghost(i as int), Tracked(mem), Ghost(view))
}

/// Look up the original cell for an address already computed by the caller.
#[inline(always)]
pub(crate) fn load_at<T: Copy>(q: *mut T, Ghost(p): Ghost<*const T>, Ghost(i): Ghost<int>,
    Tracked(mem): Tracked<&Extent<T>>, Ghost(view): Ghost<Seq<T>>) -> (v: T)
    requires mem.shows_read(p, view), 0 <= i < view.len(), q == place(p as *mut T, i),
    ensures v == view[i],
{
    let ghost k = mem.read_origin(p) + i;
    proof {
        use_type_invariant(mem);
        mem.read_window(p, view);
        assert(mem.image()[k] == Some(view[i]));
        assert(mem.cells[k].ptr() == place(p as *mut T, i));
    }
    *ptr_ref(q as *const T, Tracked(mem.cells.tracked_borrow(k)))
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
