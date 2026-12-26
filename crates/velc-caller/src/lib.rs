//! Memory of a C caller, included by path like `velc-gate`.
//!
//! A pointer of the caller becomes a `Room`, a `Text`, or a slice at the C entry.
//! What the caller promises is stated by the functions `lend`, `string`, `prefix`,
//! `bytes` and `filled`, which are trusted. Behind them Verus proves that every access stays in
//! the array, and that a string is not read past its end.
#![allow(dead_code)]
use core::{arch::asm, ffi::CStr, marker::PhantomData, mem::MaybeUninit, ptr, slice};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{MemContents, PtrData, ptr_mut_from_data};
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub(crate) struct Cells<T>(PhantomData<T>);

verus! {

/// The right to use some elements of an array.
#[cfg(verus_keep_ghost)]
pub(crate) tracked struct Cells<T> {
    pub(crate) tracked map: Map<int, PointsTo<T>>,
}

pub(crate) open spec fn width<T>() -> int {
    vstd::layout::size_of::<T>() as int
}

/// The address of element `i`.
pub(crate) open spec fn place<T>(data: *mut T, i: int) -> *mut T {
    ptr_mut_from_data(PtrData { addr: (data@.addr + i * width::<T>()) as usize, ..data@ })
}

/// These are the first `n` elements at `data`.
pub(crate) open spec fn holds<T>(cells: Cells<T>, data: *mut T, n: int) -> bool {
    &&& data@.addr + n * width::<T>() <= usize::MAX
    &&& forall|i: int| #![trigger cells.map.dom().contains(i)] #![trigger cells.map[i]] 0 <= i < n ==>
        cells.map.dom().contains(i) && cells.map[i].ptr() == place(data, i)
}

/// An array with `n` elements, which may have no value.
pub(crate) struct Room<'a, T> {
    data: *mut T,
    n: usize,
    cells: Tracked<Cells<T>>,
    life: PhantomData<&'a mut T>,
}

impl<'a, T> Room<'a, T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        holds(self.cells@, self.data, self.n as int)
    }

    /// What is in the array.
    pub(crate) closed spec fn all(self) -> Seq<MemContents<T>> {
        Seq::new(self.n as nat, |i: int| self.cells@.map[i].opt_value())
    }

    /// The address of the first element.
    pub(crate) closed spec fn start(self) -> int {
        self.data@.addr as int
    }

    /// # Safety
    /// As for `lend`.
    #[inline(always)]
    pub(crate) unsafe fn new(data: *mut T, n: usize) -> (r: Self)
        ensures r.all().len() == n, r.start() == data@.addr,
    {
        let cells = unsafe { lend(data, n) };
        Self { data, n, cells, life: PhantomData }
    }

    /// Memory whose permission the caller has.
    #[inline(always)]
    pub(crate) fn of(data: *mut T, n: usize, Tracked(map): Tracked<Map<int, PointsTo<T>>>) -> (r: Self)
        requires
            data@.addr + n * width::<T>() <= usize::MAX,
            forall|i: int| 0 <= i < n ==> map.dom().contains(i) && (#[trigger] map[i]).ptr() == place(data, i),
        ensures r.all().len() == n, r.start() == data@.addr,
    {
        let tracked cells = Cells { map };
        Self { data, n, cells: Tracked(cells), life: PhantomData }
    }

    /// A slice. What is stored here can be read from the slice afterwards; the
    /// proof does not carry the values over.
    #[verifier::external_body]
    #[inline(always)]
    pub(crate) fn over(data: &'a mut [T]) -> (r: Self)
        ensures r.all().len() == old(data).len(),
    {
        let n = data.len();
        Self { data: data.as_mut_ptr(), n, cells: Tracked::assume_new(), life: PhantomData }
    }

    /// The number of elements is a `usize`.
    pub(crate) proof fn fits(&self)
        ensures self.all().len() <= usize::MAX,
    {
    }

    #[inline(always)]
    pub(crate) fn len(&self) -> (r: usize)
        ensures r == self.all().len(),
    {
        self.n
    }

    #[inline(always)]
    pub(crate) fn addr(&self) -> (r: usize)
        ensures r == self.start(),
    {
        self.data.addr()
    }

    /// Where element `i` is, or the end of the array.
    #[inline(always)]
    pub(crate) fn spot(&self, i: usize) -> (r: *mut T)
        requires i <= self.all().len(),
        ensures r@.addr == self.start() + i * width::<T>(),
    {
        proof {
            use_type_invariant(self);
            inside::<T>(self.data@.addr as int, i as int, self.n as int);
        }
        self.data.with_addr(self.data.addr() + i * size_of::<T>())
    }

    /// The first `k` elements and the others.
    #[inline(always)]
    pub(crate) fn split(self, k: usize) -> (r: (Self, Self))
        requires k <= self.all().len(),
        ensures
            r.0.all().len() == k, r.0.start() == self.start(),
            r.1.all().len() == self.all().len() - k, r.1.start() == self.start() + k * width::<T>(),
    {
        proof {
            use_type_invariant(&self);
            inside::<T>(self.data@.addr as int, k as int, self.n as int);
        }
        let data = self.data;
        let n = self.n;
        let Tracked(cells) = self.cells;
        let behind = data.with_addr(data.addr() + k * size_of::<T>());
        let tracked first;
        let tracked second;
        proof {
            let tracked Cells { map } = cells;
            let ghost all = map;
            let tracked mut map = map;
            let ghost left = vstd::set_lib::set_int_range(0, k as int);
            let tracked front = map.tracked_remove_keys(left);
            first = Cells { map: front };
            let tracked back = Map::tracked_map_keys(map, Map::new(vstd::set_lib::set_int_range(0, n - k), |i: int| i + k));
            second = Cells { map: back };
            assert forall|i: int| 0 <= i < n - k implies back.dom().contains(i) && (#[trigger] back[i]).ptr() == place(behind, i) by {
                assert(all.dom().contains(i + k));
                assert(back[i] == all[i + k]);
                inside::<T>(data@.addr as int, i + k, n as int);
                assert((i + k) * width::<T>() == i * width::<T>() + k * width::<T>()) by (nonlinear_arith);
            }
            assert(k * width::<T>() + (n - k) * width::<T>() == n * width::<T>()) by (nonlinear_arith);
            vstd::arithmetic::mul::lemma_mul_nonnegative(n - k, width::<T>());
        }
        (
            Self { data, n: k, cells: Tracked(first), life: PhantomData },
            Self { data: behind, n: n - k, cells: Tracked(second), life: PhantomData },
        )
    }

    /// The array itself, if every element has a value.
    #[verifier::external_body]
    #[inline(always)]
    pub(crate) fn array<const N: usize>(self) -> (r: &'a mut [T; N])
        requires self.all().len() == N, N > 0,
            forall|i: int| 0 <= i < N ==> (#[trigger] self.all()[i]).is_init(),
        ensures forall|i: int| 0 <= i < N ==> #[trigger] r@[i] == self.all()[i].value(),
    {
        // SAFETY: the room has the right to `N` elements with values for `'a`, and
        // ends here.
        unsafe { &mut *self.data.cast() }
    }

    /// Element `i`, which has a value.
    #[inline(always)]
    pub(crate) fn get(&self, i: usize) -> (r: T)
        where T: Copy
        requires i < self.all().len(), self.all()[i as int].is_init(),
        ensures r == self.all()[i as int].value(),
    {
        proof {
            use_type_invariant(self);
            inside::<T>(self.data@.addr as int, i as int, self.n as int);
            assert(self.cells@.map.dom().contains(i as int));
        }
        let p = self.data.with_addr(self.data.addr() + i * size_of::<T>());
        *ptr_ref(p as *const T, Tracked(self.cells.borrow().map.tracked_borrow(i as int)))
    }

    /// Stores into element `i`.
    #[inline(always)]
    pub(crate) fn set(&mut self, i: usize, v: T)
        requires i < old(self).all().len(),
        ensures
            final(self).all() == old(self).all().update(i as int, MemContents::Init(v)),
            final(self).start() == old(self).start(),
    {
        proof { use_type_invariant(&*self); }
        put(self.data, i, v, Ghost(self.n as int), Tracked(self.cells.borrow_mut()));
        proof { assert(self.all() =~= old(self).all().update(i as int, MemContents::Init(v))); }
    }
}

/// Stores into element `i`.
#[inline(always)]
pub(crate) fn put<T>(data: *mut T, i: usize, v: T, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&mut Cells<T>>)
    requires holds(*old(cells), data, n), i < n,
    ensures
        holds(*final(cells), data, n), final(cells).map[i as int].opt_value() == MemContents::Init(v),
        forall|j: int| 0 <= j < n && j != i ==> #[trigger] final(cells).map[j] == old(cells).map[j],
    opens_invariants none
    no_unwind
{
    proof { inside::<T>(data@.addr as int, i as int, n); }
    assert(cells.map.dom().contains(i as int));
    let tracked mut one = cells.map.tracked_remove(i as int);
    ptr_mut_write(data.with_addr(data.addr() + i * size_of::<T>()), Tracked(&mut one), v);
    proof { cells.map.tracked_insert(i as int, one); }
}

/// The address of an element does not wrap.
pub(crate) proof fn inside<T>(start: int, i: int, n: int)
    requires 0 <= i <= n, 0 <= start, start + n * width::<T>() <= usize::MAX,
    ensures 0 <= i * width::<T>(), start + i * width::<T>() <= usize::MAX,
{
    vstd::arithmetic::mul::lemma_mul_inequality(i, n, width::<T>());
    vstd::arithmetic::mul::lemma_mul_nonnegative(i, width::<T>());
}

/// What a copy of `from` to the start of `old` leaves.
pub(crate) open spec fn copied<T>(now: Seq<MemContents<T>>, old: Seq<MemContents<T>>, from: Seq<T>) -> bool {
    copied_at(now, old, 0, from)
}

/// What a copy of `from` to element `k` of `old` leaves.
pub(crate) open spec fn copied_at<T>(now: Seq<MemContents<T>>, old: Seq<MemContents<T>>, k: int, from: Seq<T>) -> bool {
    &&& now.len() == old.len()
    &&& forall|i: int| 0 <= i < now.len() ==> #[trigger] now[i]
        == if k <= i < k + from.len() { MemContents::Init(from[i - k]) } else { old[i] }
}

impl<'a> Room<'a, u8> {
    /// The same bytes as an array of pointers.
    #[verifier::external_body]
    #[inline(always)]
    pub(crate) fn pointers(self) -> (r: Room<'a, *mut u8>)
        requires self.start() % 8 == 0, self.all().len() % 8 == 0,
        ensures r.all().len() * 8 == self.all().len(), r.start() == self.start(),
    {
        Room { data: self.data.cast(), n: self.n / 8, cells: Tracked::assume_new(), life: PhantomData }
    }

    /// `memcpy` to the start.
    #[inline(always)]
    pub(crate) fn copy(&mut self, from: &[u8])
        requires from.len() <= old(self).all().len(),
        ensures copied(final(self).all(), old(self).all(), from@), final(self).start() == old(self).start(),
    {
        self.copy_at(0, from)
    }

    /// `memcpy` to element `k`.
    #[inline(always)]
    pub(crate) fn copy_at(&mut self, k: usize, from: &[u8])
        requires k + from.len() <= old(self).all().len(),
        ensures copied_at(final(self).all(), old(self).all(), k as int, from@), final(self).start() == old(self).start(),
    {
        proof { use_type_invariant(&*self); }
        copy(from, self.data, k, Ghost(self.n as int), Tracked(self.cells.borrow_mut()));
    }
}

/// `memcpy`. A text that may only be read and an array that this call may write
/// do not overlap.
#[verifier::external_body]
#[inline(always)]
pub(crate) fn copy(from: &[u8], to: *mut u8, k: usize, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&mut Cells<u8>>)
    requires k + from.len() <= n, holds(*old(cells), to, n),
    ensures
        holds(*final(cells), to, n),
        forall|i: int| 0 <= i < n ==> (#[trigger] final(cells).map[i]).opt_value()
            == if k <= i < k + from.len() { MemContents::Init(from@[i - k]) } else { old(cells).map[i].opt_value() },
    opens_invariants none
    no_unwind
{
    // SAFETY: the precondition.
    unsafe { ptr::copy_nonoverlapping(from.as_ptr(), to.add(k), from.len()) }
}

/// The array of a C caller.
///
/// # Safety
/// `data` has `n` elements, which may be written, and nobody else uses them
/// during `'a`. They need not have a value. If `n` is zero, `data` is not used.
#[verifier::external_body]
#[inline(always)]
unsafe fn lend<T>(data: *mut T, n: usize) -> (r: Tracked<Cells<T>>)
    ensures holds(r@, data, n as int),
{
    let _ = (data, n);
    Tracked::assume_new()
}

/// Where a C caller can have an array of `n` elements.
pub(crate) open spec fn lendable<T>(data: *mut T, n: int) -> bool {
    n == 0 || {
        &&& data@.addr != 0
        &&& data@.addr as int % vstd::layout::align_of::<T>() as int == 0
        &&& data@.addr + n * width::<T>() <= usize::MAX
    }
}

/// The bytes of the array of a C caller, whatever they are. Bytes without a value and
/// padding are values of this type.
///
/// # Safety
/// As for `lend`.
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn lend_raw(data: *mut MaybeUninit<u8>, n: usize) -> (r: Tracked<Cells<MaybeUninit<u8>>>)
    requires lendable(data, n as int),
    ensures
        holds(r@, data, n as int),
        forall|i: int| #![trigger r@.map[i]] 0 <= i < n ==> r@.map[i].is_init(),
{
    let _ = (data, n);
    Tracked::assume_new()
}

/// The same for an array that is only read.
///
/// # Safety
/// `data` has `n` bytes, which nobody changes during `'a`.
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn show_raw<'a>(data: *const MaybeUninit<u8>, n: usize) -> (r: Tracked<&'a Cells<MaybeUninit<u8>>>)
    requires lendable(data as *mut MaybeUninit<u8>, n as int),
    ensures
        holds(*r@, data as *mut MaybeUninit<u8>, n as int),
        forall|i: int| #![trigger r@.map[i]] 0 <= i < n ==> r@.map[i].is_init(),
{
    let _ = (data, n);
    Tracked::assume_new()
}

/// What a string of these elements ends with.
pub(crate) trait End: Sized {
    spec fn end(self) -> bool;
}
impl End for u8 {
    #[inline(always)]
    open spec fn end(self) -> bool { self == 0 }
}
impl End for i32 {
    #[inline(always)]
    open spec fn end(self) -> bool { self == 0 }
}
impl End for *mut u8 {
    #[inline(always)]
    open spec fn end(self) -> bool { self@.addr == 0 }
}

/// A string that ends with the first element for which `end` holds, from some
/// element on. It is read only as far as it is needed.
pub(crate) struct Text<'a, T: End> {
    at: *const T,
    n: Ghost<int>,
    cells: Tracked<&'a Cells<T>>,
    from: Ghost<int>,
    base: Ghost<*mut T>,
}

/// `at` is element `i` of the `n` elements at `base`.
pub(crate) open spec fn within<T>(cells: Cells<T>, base: *mut T, n: int, at: *const T, i: int) -> bool {
    holds(cells, base, n) && at as *mut T == place(base, i)
}

/// `n` elements for which `end` does not hold, and then one for which it does.
pub(crate) open spec fn ends<T: End>(cells: Cells<T>, n: int) -> bool {
    &&& 0 <= n
    &&& forall|i: int| #![trigger cells.map[i]] 0 <= i <= n ==>
        cells.map[i].is_init() && (cells.map[i].value().end() <==> i == n)
}

/// The first `n` elements.
pub(crate) open spec fn content<T>(cells: Cells<T>, n: int) -> Seq<T> {
    Seq::new(n as nat, |i: int| cells.map[i].value())
}

impl<'a> Text<'a, u8> {
    /// # Safety
    /// As for `string`.
    #[inline(always)]
    pub(crate) unsafe fn bytes(at: *const u8) -> (r: Self)
        ensures r.rest().len() < usize::MAX,
    {
        broadcast use vstd::layout::layout_of_primitives;
        unsafe { Self::new(at) }
    }
}
impl<'a> Text<'a, u8> {
    /// The characters that are left, measured.
    #[verifier::external_body]
    #[inline(always)]
    pub(crate) fn slice(&self) -> (r: &'a [u8])
        ensures r@ == self.rest(), r.len() < isize::MAX,
    {
        // SAFETY: the string ends, and nobody changes it during `'a`.
        unsafe { CStr::from_ptr(self.at.cast()).to_bytes() }
    }

    /// The string from the address `to` on, which a function of C found in it.
    #[inline(always)]
    pub(crate) fn beyond(&self, to: usize) -> (r: Self)
        requires self.start() <= to <= self.start() + self.rest().len(),
        ensures r.start() == to, r.rest() == self.rest().skip(to - self.start()),
    {
        proof { use_type_invariant(self); }
        broadcast use vstd::layout::layout_of_primitives;
        let ghost k = to - self.at@.addr;
        proof {
            assert(width::<u8>() == 1);
            inside::<u8>(self.base@@.addr as int, self.from@, self.n@ + 1);
            inside::<u8>(self.base@@.addr as int, self.from@ + k, self.n@ + 1);
        }
        let at = self.at.with_addr(to);
        let r = Self { at, n: self.n, cells: self.cells, from: Ghost(self.from@ + k), base: self.base };
        proof { assert(r.rest() =~= self.rest().skip(k)); }
        r
    }
}
impl<'a> Text<'a, u8> {
    /// The characters that are left and the zero behind them.
    pub(crate) open spec fn whole(self) -> Seq<u8> {
        self.rest().push(0u8)
    }

    /// The character `i` places on, or the zero.
    #[inline(always)]
    pub(crate) fn look(&self, i: usize) -> (r: u8)
        requires i < self.whole().len(),
        ensures r == self.whole()[i as int], self.whole().len() <= usize::MAX,
    {
        broadcast use vstd::layout::layout_of_primitives;
        proof {
            use_type_invariant(self);
            assert(place(self.base@, self.from@ + i)@.addr == self.at@.addr + i);
        }
        let Tracked(cells) = self.cells;
        *ptr_ref(self.at.with_addr(self.at.addr() + i), Tracked(cells.map.tracked_borrow(self.from@ + i)))
    }

    /// Goes past `k` characters.
    #[inline(always)]
    pub(crate) fn pass(&mut self, k: usize)
        requires k <= old(self).rest().len(),
        ensures final(self).rest() == old(self).rest().skip(k as int),
    {
        broadcast use vstd::layout::layout_of_primitives;
        proof {
            use_type_invariant(&*self);
            assert(place(self.base@, self.from@ + k)@.addr == self.at@.addr + k);
        }
        let at = self.at.with_addr(self.at.addr() + k);
        *self = Self { at, n: self.n, cells: self.cells, from: Ghost(self.from@ + k), base: self.base };
        proof { assert(self.rest() =~= old(self).rest().skip(k as int)); }
    }

    /// The next `k` characters.
    #[verifier::external_body]
    #[inline(always)]
    pub(crate) fn first(&self, k: usize) -> (r: &'a [u8])
        requires k <= self.rest().len(),
        ensures r@ == self.rest().take(k as int),
    {
        // SAFETY: the string has so many, and nobody changes them during `'a`.
        unsafe { slice::from_raw_parts(self.at, k) }
    }
}
impl<'a> Text<'a, i32> {
    /// # Safety
    /// As for `string`.
    #[inline(always)]
    pub(crate) unsafe fn wide(at: *const i32) -> (r: Self)
        ensures r.rest().len() < usize::MAX,
    {
        broadcast use vstd::layout::layout_of_primitives;
        unsafe { Self::new(at) }
    }
}
impl<'a> Text<'a, i32> {
    /// The characters and the end are in memory, so four times as many still are a number.
    pub(crate) proof fn limits(tracked &self)
        ensures 4 * (self.rest().len() + 1) <= usize::MAX,
    {
        broadcast use vstd::layout::layout_of_primitives;
        use_type_invariant(self);
        assert(width::<i32>() == 4);
    }
}
impl<'a> Text<'a, *mut u8> {
    /// # Safety
    /// As for `string`; a null pointer ends the array.
    #[inline(always)]
    pub(crate) unsafe fn pointers(at: *const *mut u8) -> (r: Self)
        ensures r.rest().len() < usize::MAX,
    {
        broadcast use {vstd::layout::layout_of_primitives, vstd::layout::layout_of_references_and_pointers_for_sized_types};
        assert(vstd::layout::size_of::<*mut u8>() == vstd::layout::size_of::<usize>());
        unsafe { Self::new(at) }
    }
}

impl<'a, T: End> Text<'a, T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& within(*self.cells@, self.base@, self.n@ + 1, self.at, self.from@)
        &&& ends(*self.cells@, self.n@)
        &&& 0 <= self.from@ <= self.n@
    }

    /// The characters that are left, without the last one.
    pub(crate) closed spec fn rest(self) -> Seq<T> {
        Seq::new((self.n@ - self.from@) as nat, |i: int| self.cells@.map[self.from@ + i].value())
    }

    /// The address of the next character.
    pub(crate) closed spec fn start(self) -> int {
        self.at@.addr as int
    }

    /// # Safety
    /// As for `string`.
    #[inline(always)]
    unsafe fn new(at: *const T) -> (r: Self)
        ensures width::<T>() > 0 ==> r.rest().len() < usize::MAX,
    {
        let (n, cells) = unsafe { string(at) };
        let ghost base = at as *mut T;
        assert(place(base, 0) == base);
        proof { inside::<T>(at@.addr as int, n@, n@ + 1); }
        assert(width::<T>() > 0 ==> n@ + 1 <= (n@ + 1) * width::<T>()) by (nonlinear_arith) requires n@ >= 0;
        Self { at, n, cells, from: Ghost(0), base: Ghost(base) }
    }

    /// The string of `n` characters at `at`, whose permission the caller has.
    #[inline(always)]
    pub(crate) fn known(at: *const T, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&'a Cells<T>>) -> (r: Self)
        requires holds(*cells, at as *mut T, n + 1), ends(*cells, n),
        ensures r.rest() == content(*cells, n),
    {
        let ghost base = at as *mut T;
        assert(place(base, 0) == base);
        let r = Self { at, n: Ghost(n), cells: Tracked(cells), from: Ghost(0), base: Ghost(base) };
        proof { assert(r.rest() =~= content(*cells, n)); }
        r
    }

    /// The same string as an array that ends early for sure.
    #[inline(always)]
    pub(crate) fn span(&self) -> (r: Span<'a, T>)
        requires self.rest().len() < usize::MAX,
        ensures r.rest() == self.rest(), r.left() == usize::MAX, r.start() == self.start(),
    {
        proof { use_type_invariant(self); }
        let r = Span {
            at: self.at, most: Ghost(usize::MAX + self.from@), n: self.n, cells: self.cells, from: self.from, base: self.base,
        };
        proof { assert(r.rest() =~= self.rest()); }
        r
    }

    /// The same string, to go through it once more.
    #[inline(always)]
    pub(crate) fn again(&self) -> (r: Self)
        ensures r.rest() == self.rest(),
    {
        proof { use_type_invariant(self); }
        Self { at: self.at, n: self.n, cells: self.cells, from: self.from, base: self.base }
    }

    /// The next character, or the one at the end.
    #[inline(always)]
    pub(crate) fn peek(&self) -> (r: &'a T)
        ensures (*r).end() <==> self.rest().len() == 0, !(*r).end() ==> *r == self.rest()[0],
    {
        proof { use_type_invariant(self); }
        let Tracked(cells) = self.cells;
        ptr_ref(self.at, Tracked(cells.map.tracked_borrow(self.from@)))
    }

    /// The character `i` places on, or the one at the end.
    #[inline(always)]
    pub(crate) fn char_at(&self, i: usize) -> (r: T)
        where T: Copy
        requires i <= self.rest().len(),
        ensures r.end() <==> i == self.rest().len(), !r.end() ==> r == self.rest()[i as int],
    {
        proof {
            use_type_invariant(self);
            let base = self.base@;
            inside::<T>(base@.addr as int, self.from@ + i, self.n@ + 1);
            inside::<T>(base@.addr as int, self.from@, self.n@ + 1);
            assert((self.from@ + i) * width::<T>() == self.from@ * width::<T>() + i * width::<T>()) by (nonlinear_arith);
        }
        let Tracked(cells) = self.cells;
        *ptr_ref(self.at.with_addr(self.at.addr() + i * size_of::<T>()), Tracked(cells.map.tracked_borrow(self.from@ + i)))
    }

    /// The place of the next character, for a function of C.
    #[inline(always)]
    pub(crate) fn place(&self) -> *const T {
        self.at
    }

    /// `place`, for a function of C whose result `beyond` gets.
    #[inline(always)]
    pub(crate) fn pointer(&self) -> (r: *const T)
        ensures r@.addr == self.start(),
    {
        self.at
    }

    /// Goes past the next character.
    #[inline(always)]
    pub(crate) fn skip(&mut self)
        requires old(self).rest().len() > 0,
        ensures final(self).rest() == old(self).rest().skip(1),
    {
        proof {
            use_type_invariant(&*self);
            let base = self.base@;
            inside::<T>(base@.addr as int, self.from@, self.n@ + 1);
            inside::<T>(base@.addr as int, self.from@ + 1, self.n@ + 1);
            assert((self.from@ + 1) * width::<T>() == self.from@ * width::<T>() + width::<T>()) by (nonlinear_arith);
            assert(place(base, self.from@ + 1)@.addr == self.at@.addr + width::<T>());
        }
        let at = self.at.with_addr(self.at.addr() + size_of::<T>());
        *self = Self { at, n: self.n, cells: self.cells, from: Ghost(self.from@ + 1), base: self.base };
        proof { assert(self.rest() =~= old(self).rest().skip(1)); }
    }
}

/// The string of a C caller.
///
/// # Safety
/// `at` is aligned. The characters from there up to the first that ends it have a value
/// and do not change during `'a`.
#[verifier::external_body]
#[inline(always)]
unsafe fn string<'a, T: End>(at: *const T) -> (r: (Ghost<int>, Tracked<&'a Cells<T>>))
    ensures holds(*r.1@, at as *mut T, r.0@ + 1), ends(*r.1@, r.0@),
{
    let _ = at;
    (Ghost::assume_new(), Tracked::assume_new())
}

/// `n` bytes that are not zero, and then a zero, unless `n` is `most`: then
/// nothing is known about what follows.
pub(crate) open spec fn bounded(cells: Cells<u8>, at: *const u8, most: int, n: int) -> bool {
    &&& 0 <= n <= most
    &&& holds(cells, at as *mut u8, if n < most { n + 1 } else { n })
    &&& forall|i: int| #![trigger cells.map[i]] 0 <= i <= n && i < most ==>
        cells.map[i].is_init() && (cells.map[i].value() == 0 <==> i == n)
}

/// The string of a C caller, or only the `most` bytes in front of its end.
///
/// # Safety
/// The bytes from `at` up to the first zero, but at most `most`, have a value
/// and do not change during `'a`.
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn prefix<'a>(at: *const u8, most: usize) -> (r: (Ghost<int>, Tracked<&'a Cells<u8>>))
    ensures bounded(*r.1@, at, most as int, r.0@),
{
    let _ = (at, most);
    (Ghost::assume_new(), Tracked::assume_new())
}

/// How many bytes there are, without a look at one behind them.
#[inline(always)]
pub(crate) fn length(at: *const u8, most: usize, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&Cells<u8>>)
    -> (r: usize)
    requires bounded(*cells, at, most as int, n),
    ensures r == n,
{
    broadcast use vstd::layout::layout_of_primitives;
    let mut i = 0;
    while i < most
        invariant bounded(*cells, at, most as int, n), i <= n,
        ensures i == n,
        decreases most - i,
    {
        proof {
            if i < n { assert(cells.map[i as int].value() != 0); }
            assert(cells.map.dom().contains(i as int));
            let there = if n < most { n + 1 } else { n };
            assert(i * width::<u8>() == i && there * width::<u8>() == there) by (nonlinear_arith)
                requires width::<u8>() == 1;
            assert(place(at as *mut u8, i as int)@.addr == at@.addr + i);
        }
        if *ptr_ref(at.with_addr(at.addr() + i), Tracked(cells.map.tracked_borrow(i as int))) == 0 {
            break;
        }
        i += 1;
    }
    i
}

/// The elements up to the first for which `end` holds, but at most `most`. If none of
/// these ends it, nothing is known about what follows.
pub(crate) open spec fn spans<T: End>(cells: Cells<T>, base: *mut T, most: int, n: int) -> bool {
    &&& 0 <= n <= most
    &&& holds(cells, base, if n < most { n + 1 } else { n })
    &&& forall|i: int| #![trigger cells.map[i]] 0 <= i <= n && i < most ==>
        cells.map[i].is_init() && (cells.map[i].value().end() <==> i == n)
}

/// An element of a C caller can be here.
pub(crate) open spec fn based<T>(at: *const T) -> bool {
    at@.addr != 0 && at@.addr as int % vstd::layout::align_of::<T>() as int == 0
}

/// An array that may end early, like the bytes that `mbrtowc` gets.
pub(crate) struct Span<'a, T: End> {
    at: *const T,
    most: Ghost<int>,
    n: Ghost<int>,
    cells: Tracked<&'a Cells<T>>,
    from: Ghost<int>,
    base: Ghost<*mut T>,
}

impl<'a, T: End> Span<'a, T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& spans(*self.cells@, self.base@, self.most@, self.n@)
        &&& 0 <= self.from@ <= self.n@
        &&& self.at as *mut T == place(self.base@, self.from@)
    }

    /// The elements that are left, without the one that ends them.
    pub(crate) closed spec fn rest(self) -> Seq<T> {
        Seq::new((self.n@ - self.from@) as nat, |i: int| self.cells@.map[self.from@ + i].value())
    }

    /// How many elements are left of those that the caller allowed.
    pub(crate) closed spec fn left(self) -> int {
        self.most@ - self.from@
    }

    /// The address of the next element.
    pub(crate) closed spec fn start(self) -> int {
        self.at@.addr as int
    }

    /// # Safety
    /// As for `bounds`.
    #[inline(always)]
    pub(crate) unsafe fn new(at: *const T, most: usize) -> (r: Self)
        requires most == 0 || based(at),
        ensures r.left() == most, r.rest().len() <= most, r.start() == at@.addr,
    {
        let (n, cells) = unsafe { bounds(at, most) };
        let ghost base = at as *mut T;
        assert(0 * width::<T>() == 0);
        assert(place(base, 0)@ == base@);
        assert(place(base, 0) == base);
        Self { at, most: Ghost(most as int), n, cells, from: Ghost(0), base: Ghost(base) }
    }

    /// Never more elements than were allowed, and one behind them if there are fewer.
    pub(crate) proof fn limits(tracked &self)
        ensures 0 <= self.rest().len() <= self.left(),
    {
        use_type_invariant(self);
    }

    /// None of the elements that are left ends them.
    pub(crate) proof fn apart(tracked &self)
        ensures forall|i: int| 0 <= i < self.rest().len() ==> !(#[trigger] self.rest()[i]).end(),
    {
        use_type_invariant(self);
    }

    /// The element `i` places on, or the one that ends them.
    #[inline(always)]
    pub(crate) fn item(&self, i: usize) -> (r: T)
        where T: Copy
        requires i <= self.rest().len(), i < self.left(),
        ensures r.end() <==> i == self.rest().len(), i < self.rest().len() ==> r == self.rest()[i as int],
    {
        proof {
            use_type_invariant(self);
            let base = self.base@;
            let there = if self.n@ < self.most@ { self.n@ + 1 } else { self.n@ };
            inside::<T>(base@.addr as int, self.from@ + i, there);
            inside::<T>(base@.addr as int, self.from@, there);
            assert((self.from@ + i) * width::<T>() == self.from@ * width::<T>() + i * width::<T>()) by (nonlinear_arith);
            assert(self.cells@.map.dom().contains(self.from@ + i));
        }
        let Tracked(cells) = self.cells;
        *ptr_ref(self.at.with_addr(self.at.addr() + i * size_of::<T>()), Tracked(cells.map.tracked_borrow(self.from@ + i)))
    }

    /// Where element `i` is.
    #[inline(always)]
    pub(crate) fn address(&self, i: usize) -> (r: *const T)
        requires i <= self.rest().len(),
        ensures r@.addr == self.start() + i * width::<T>(),
    {
        proof {
            use_type_invariant(self);
            let base = self.base@;
            let there = if self.n@ < self.most@ { self.n@ + 1 } else { self.n@ };
            inside::<T>(base@.addr as int, self.from@ + i, there);
            inside::<T>(base@.addr as int, self.from@, there);
            assert((self.from@ + i) * width::<T>() == self.from@ * width::<T>() + i * width::<T>()) by (nonlinear_arith);
        }
        self.at.with_addr(self.at.addr() + i * size_of::<T>())
    }

    /// Goes past `k` elements.
    #[inline(always)]
    pub(crate) fn advance(&mut self, k: usize)
        requires k <= old(self).rest().len(),
        ensures
            final(self).rest() == old(self).rest().skip(k as int), final(self).left() == old(self).left() - k,
            final(self).start() == old(self).start() + k * width::<T>(),
    {
        proof {
            use_type_invariant(&*self);
            let base = self.base@;
            let there = if self.n@ < self.most@ { self.n@ + 1 } else { self.n@ };
            inside::<T>(base@.addr as int, self.from@, there);
            inside::<T>(base@.addr as int, self.from@ + k, there);
            assert((self.from@ + k) * width::<T>() == self.from@ * width::<T>() + k * width::<T>()) by (nonlinear_arith);
        }
        let at = self.at.with_addr(self.at.addr() + k * size_of::<T>());
        *self = Self { at, most: self.most, n: self.n, cells: self.cells, from: Ghost(self.from@ + k), base: self.base };
        proof { assert(self.rest() =~= old(self).rest().skip(k as int)); }
    }
}

impl<'a> Span<'a, i32> {
    /// The characters are in memory, so four times as many still are a number.
    pub(crate) proof fn room(tracked &self)
        ensures 4 * self.rest().len() <= usize::MAX,
    {
        broadcast use vstd::layout::layout_of_primitives;
        use_type_invariant(self);
        assert(width::<i32>() == 4);
        inside::<i32>(self.base@@.addr as int, self.n@, if self.n@ < self.most@ { self.n@ + 1 } else { self.n@ });
    }
}

/// The array of a C caller that may end early.
///
/// # Safety
/// The elements from `at` up to the first that ends them, but at most `most`, have a
/// value and do not change during `'a`. If `most` is zero, `at` is not used.
#[verifier::external_body]
#[inline(always)]
unsafe fn bounds<'a, T: End>(at: *const T, most: usize) -> (r: (Ghost<int>, Tracked<&'a Cells<T>>))
    requires most == 0 || based(at),
    ensures spans(*r.1@, at as *mut T, most as int, r.0@),
{
    let _ = (at, most);
    (Ghost::assume_new(), Tracked::assume_new())
}

/// The string at the start of a slice.
#[verifier::external_body]
#[inline(always)]
pub(crate) fn ended<'a>(s: &'a [u8], Ghost(n): Ghost<int>) -> (r: Text<'a, u8>)
    requires 0 <= n < s.len(), s@[n] == 0,
    ensures r.rest().len() <= n,
{
    // SAFETY: there is a zero in the slice.
    unsafe { Text::bytes(s.as_ptr()) }
}

/// The string of a C caller, measured.
///
/// # Safety
/// As for `string`.
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn measured<'a>(at: *const u8) -> (r: &'a [u8])
    ensures forall|i: int| 0 <= i < r.len() ==> #[trigger] r@[i] != 0,
{
    // SAFETY: the contract.
    unsafe { CStr::from_ptr(at.cast()).to_bytes() }
}

/// The same, but no byte from `most` on is read.
///
/// # Safety
/// As for `string`, or `at` has `most` bytes with a value that nobody changes
/// during `'a`.
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn limited<'a>(at: *const u8, most: usize) -> (r: &'a [u8])
    ensures r.len() <= most, forall|i: int| 0 <= i < r.len() ==> #[trigger] r@[i] != 0,
{
    let mut n = 0;
    // SAFETY: the bytes before were not zero.
    while n < most && unsafe { at.add(n).read() } != 0 {
        n += 1;
    }
    // SAFETY: these bytes were read.
    unsafe { slice::from_raw_parts(at, n) }
}

/// Bytes of a C caller that this call reads.
///
/// # Safety
/// If `n` is not zero, `data` has `n` bytes with a value that nobody changes
/// during `'a`.
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn bytes<'a>(data: *const u8, n: usize) -> (r: &'a [u8])
    ensures r.len() == n, n <= isize::MAX,
{
    if n == 0 { return &[]; }
    // SAFETY: the contract.
    unsafe { slice::from_raw_parts(data, n) }
}

/// The array of a C caller as a slice. A slice asks for bytes with a value, and
/// a C caller need not have given them one, so they are unknown from here on.
///
/// # Safety
/// `data` has `n` bytes, which may be written, and nobody else uses them during `'a`.
#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn filled<'a>(data: *mut u8, n: usize) -> (r: &'a mut [u8])
    requires n > 0,
    ensures r.len() == n,
{
    // SAFETY: no instructions. For the compiler this may write the buffer, so
    // its bytes have values from here on, whatever they are.
    unsafe { asm!("/* {0} */", in(reg) data, options(nostack, preserves_flags)) };
    // SAFETY: the contract, and the bytes have values.
    unsafe { slice::from_raw_parts_mut(data, n) }
}

/// Element `i`, for a proven index that the compiler would check again. Only
/// verified code may call this.
#[inline(always)]
pub(crate) fn at<T>(s: &[T], i: usize) -> (r: &T)
    requires i < s.len(),
    ensures *r == s@[i as int],
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked(i) }
}

/// The same for writing.
#[inline(always)]
pub(crate) fn at_mut<T>(s: &mut [T], i: usize) -> (r: &mut T)
    requires i < old(s).len(),
    ensures *r == old(s)@[i as int], final(s)@ == old(s)@.update(i as int, *final(r)),
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked_mut(i) }
}

/// The first `k` elements, also without a check that a proof makes needless.
#[inline(always)]
pub(crate) fn head<T>(s: &[T], k: usize) -> (r: &[T])
    requires k <= s.len(),
    ensures r@ == s@.subrange(0, k as int),
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked(..k) }
}

/// The elements from `k` on.
#[inline(always)]
pub(crate) fn tail<T>(s: &[T], k: usize) -> (r: &[T])
    requires k <= s.len(),
    ensures r@ == s@.subrange(k as int, s.len() as int),
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked(k..) }
}

/// The same for writing.
#[inline(always)]
pub(crate) fn tail_mut<T>(s: &mut [T], k: usize) -> (r: &mut [T])
    requires k <= old(s).len(),
    ensures r@ == old(s)@.subrange(k as int, old(s).len() as int), final(s).len() == old(s).len(),
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked_mut(k..) }
}

}
