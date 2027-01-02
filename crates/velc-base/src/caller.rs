//! Memory of a C caller.
//!
//! A pointer of the caller becomes a `Room`, a `Text`, or a slice at the C entry.
//! What the caller promises is stated by the functions `lend`, `lend_valued`, `show`,
//! `prefix`, `own_string` and `filled`, which are trusted. Each asks for what can be said
//! about the pointer: it is not null, it is aligned, and the array does not wrap. Behind
//! them Verus proves that every access stays in the array, and that a string is not read
//! past its end.
#![allow(dead_code)]
use core::{arch::asm, ffi::CStr, marker::PhantomData, ptr, slice};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::ptr_mut_from_data;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{MemContents, PointsToRaw, Provenance, PtrData};
use vstd::{
    prelude::*,
    raw_ptr::{ptr_mut_write, ptr_ref},
};

// Alone, because the two editions sort it differently.
use vstd::raw_ptr::PointsTo;

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Cells<T>(PhantomData<T>);

verus! {

global layout usize is size == 8, align == 8;

/// The right to use some elements of an array.
#[cfg(verus_keep_ghost)]
pub tracked struct Cells<T> {
    pub tracked map: Map<int, PointsTo<T>>,
}

#[inline(always)]
pub open spec fn width<T>() -> int {
    vstd::layout::size_of::<T>() as int
}

/// The address of element `i`.
#[inline(always)]
pub open spec fn place<T>(data: *mut T, i: int) -> *mut T {
    ptr_mut_from_data(PtrData { addr: (data@.addr + i * width::<T>()) as usize, ..data@ })
}

/// These are the first `n` elements at `data`.
#[inline(always)]
pub open spec fn holds<T>(cells: Cells<T>, data: *mut T, n: int) -> bool {
    &&& data@.addr + n * width::<T>() <= usize::MAX
    &&& forall|i: int| #![trigger cells.map.dom().contains(i)] #![trigger cells.map[i]] 0 <= i < n ==>
        cells.map.dom().contains(i) && cells.map[i].ptr() == place(data, i)
}

/// The first `n` elements have a value.
#[inline(always)]
pub open spec fn valued<T>(cells: Cells<T>, n: int) -> bool {
    forall|i: int| #![trigger cells.map[i]] 0 <= i < n ==> cells.map[i].is_init()
}

/// Not null, and at a multiple of the alignment.
#[inline(always)]
pub open spec fn aligned<T>(data: *mut T) -> bool {
    data@.addr != 0 && data@.addr as int % vstd::layout::align_of::<T>() as int == 0
}

/// A C caller can have `n` elements here.
#[inline(always)]
pub open spec fn lendable<T>(data: *mut T, n: int) -> bool {
    n == 0 || aligned(data) && data@.addr + n * width::<T>() <= usize::MAX
}

/// An element can be here: it ends in front of the end of the address space, too.
#[inline(always)]
pub open spec fn pointing<T>(data: *mut T) -> bool {
    lendable(data, 1)
}

/// The size of an array for which the C caller says `n`. A caller may say `SIZE_MAX` for
/// "large enough", but no array is larger than this.
#[inline(always)]
pub const fn extent(n: usize) -> (r: usize)
    ensures r <= n, r * 8 <= isize::MAX, n * 8 <= isize::MAX ==> r == n,
{
    if n <= isize::MAX as usize / 8 { n } else { isize::MAX as usize / 8 }
}

/// An array with `n` elements, which may have no value.
pub struct Room<'a, T> {
    data: *mut T,
    n: usize,
    cells: Tracked<Cells<T>>,
    life: PhantomData<&'a mut T>,
}

#[allow(clippy::len_without_is_empty)]
impl<'a, T> Room<'a, T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        holds(self.cells@, self.data, self.n as int)
    }

    /// What is in the array.
    #[inline(always)]
    pub closed spec fn all(self) -> Seq<MemContents<T>> {
        Seq::new(self.n as nat, |i: int| self.cells@.map[i].opt_value())
    }

    /// The address of the first element.
    #[inline(always)]
    pub closed spec fn start(self) -> int {
        self.data@.addr as int
    }

    /// # Safety
    /// As for `lend`.
    #[inline(always)]
    pub unsafe fn new(data: *mut T, n: usize) -> (r: Self)
        requires lendable(data, n as int),
        ensures r.all().len() == n, r.start() == data@.addr,
    {
        let cells = unsafe { lend(data, n) };
        Self { data, n, cells, life: PhantomData }
    }

    /// Memory whose permission the caller has.
    #[inline(always)]
    pub fn of(data: *mut T, n: usize, Tracked(map): Tracked<Map<int, PointsTo<T>>>) -> (r: Self)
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
    pub fn over(data: &'a mut [T]) -> (r: Self)
        ensures r.all().len() == old(data).len(),
    {
        let n = data.len();
        Self { data: data.as_mut_ptr(), n, cells: Tracked::assume_new(), life: PhantomData }
    }

    /// The number of elements is a `usize`.
    #[inline(always)]
    pub proof fn fits(&self)
        ensures self.all().len() <= usize::MAX,
    {
    }

    #[inline(always)]
    pub fn len(&self) -> (r: usize)
        ensures r == self.all().len(),
    {
        self.n
    }

    #[inline(always)]
    pub fn addr(&self) -> (r: usize)
        ensures r == self.start(),
    {
        self.data.addr()
    }

    /// Where element `i` is, or the end of the array.
    #[inline(always)]
    pub fn spot(&self, i: usize) -> (r: *mut T)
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
    pub fn split(self, k: usize) -> (r: (Self, Self))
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
    pub fn array<const N: usize>(self) -> (r: &'a mut [T; N])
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
    pub fn get(&self, i: usize) -> (r: T)
        where T: Copy
        requires i < self.all().len(), self.all()[i as int].is_init(),
        ensures r == self.all()[i as int].value(),
    {
        proof {
            use_type_invariant(self);
        }
        *look(self.data as *const T, i, Ghost(self.n as int), Tracked(self.cells.borrow()))
    }

    /// Stores into element `i`.
    #[inline(always)]
    pub fn set(&mut self, i: usize, v: T)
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
pub fn put<T>(data: *mut T, i: usize, v: T, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&mut Cells<T>>)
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
#[inline(always)]
pub proof fn inside<T>(start: int, i: int, n: int)
    requires 0 <= i <= n, 0 <= start, start + n * width::<T>() <= usize::MAX,
    ensures 0 <= i * width::<T>(), start + i * width::<T>() <= usize::MAX,
{
    vstd::arithmetic::mul::lemma_mul_inequality(i, n, width::<T>());
    vstd::arithmetic::mul::lemma_mul_nonnegative(i, width::<T>());
}

/// What a copy of `from` to the start of `old` leaves.
#[inline(always)]
pub open spec fn copied<T>(now: Seq<MemContents<T>>, old: Seq<MemContents<T>>, from: Seq<T>) -> bool {
    copied_at(now, old, 0, from)
}

/// What a copy of `from` to element `k` of `old` leaves.
#[inline(always)]
pub open spec fn copied_at<T>(now: Seq<MemContents<T>>, old: Seq<MemContents<T>>, k: int, from: Seq<T>) -> bool {
    &&& now.len() == old.len()
    &&& forall|i: int| 0 <= i < now.len() ==> #[trigger] now[i]
        == if k <= i < k + from.len() { MemContents::Init(from[i - k]) } else { old[i] }
}

impl<'a> Room<'a, u8> {
    /// The same bytes as an array of pointers, which have no value yet.
    #[inline(always)]
    pub fn pointers(self) -> (r: Room<'a, *mut u8>)
        requires self.start() % 8 == 0, self.all().len() % 8 == 0,
        ensures r.all().len() * 8 == self.all().len(), r.start() == self.start(),
    {
        proof { use_type_invariant(&self); layouts(); }
        let data = self.data;
        let n = self.n / 8;
        let Tracked(cells) = self.cells;
        let tracked words;
        proof { words = regroup(cells, data, n as int); }
        Room { data: data as *mut *mut u8, n, cells: Tracked(words), life: PhantomData }
    }

    /// `memcpy` to the start.
    #[inline(always)]
    pub fn copy(&mut self, from: &[u8])
        requires from.len() <= old(self).all().len(),
        ensures copied(final(self).all(), old(self).all(), from@), final(self).start() == old(self).start(),
    {
        self.copy_at(0, from)
    }

    /// `memcpy` to element `k`.
    #[inline(always)]
    pub fn copy_at(&mut self, k: usize, from: &[u8])
        requires k + from.len() <= old(self).all().len(),
        ensures copied_at(final(self).all(), old(self).all(), k as int, from@), final(self).start() == old(self).start(),
    {
        proof { use_type_invariant(&*self); }
        copy(from, self.data, k, Ghost(self.n as int), Tracked(self.cells.borrow_mut()));
    }
}

/// The sizes that a caller needs to show `pointing` and `lendable`.
#[inline(always)]
pub proof fn layouts()
    ensures
        width::<u8>() == 1, vstd::layout::align_of::<u8>() == 1,
        width::<*mut u8>() == 8, vstd::layout::align_of::<*mut u8>() == 8,
{
    broadcast use {
        vstd::layout::layout_of_primitives, vstd::layout::align_of_u8,
        vstd::layout::layout_of_references_and_pointers_for_sized_types,
    };
    assert(vstd::layout::size_of::<*mut u8>() == vstd::layout::size_of::<usize>());
    assert(vstd::layout::align_of::<*mut u8>() == vstd::layout::align_of::<usize>());
}

/// The rights to the bytes `from` to `to` without what is in them.
#[cfg(verus_keep_ghost)]
proof fn loose(tracked map: &mut Map<int, PointsTo<u8>>, data: *mut u8, from: int, to: int) -> (tracked r: PointsToRaw)
    requires
        0 <= from <= to, data@.addr + to <= usize::MAX,
        forall|i: int| #![trigger old(map).dom().contains(i)] from <= i < to ==>
            old(map).dom().contains(i) && old(map)[i].ptr() == place(data, i),
    ensures
        r.provenance() == data@.provenance, r.is_range(data@.addr + from, to - from),
        forall|i: int| i < from || to <= i ==> #[trigger] final(map).dom().contains(i) == old(map).dom().contains(i)
            && final(map)[i] == old(map)[i],
    decreases to - from,
{
    layouts();
    if from == to {
        let tracked r = PointsToRaw::empty(data@.provenance);
        assert(r.is_range(data@.addr + from, 0));
        return r;
    }
    let tracked mut rest = loose(map, data, from, to - 1);
    assert(old(map).dom().contains(to - 1));
    let tracked mut last = map.tracked_remove(to - 1);
    last.leak_contents();
    let tracked last = last.into_raw();
    let tracked r = rest.join(last);
    assert(r.is_range(data@.addr + from, to - from));
    r
}

/// Eight bytes each as the place of a pointer.
#[cfg(verus_keep_ghost)]
proof fn regroup(tracked cells: Cells<u8>, data: *mut u8, n: int) -> (tracked r: Cells<*mut u8>)
    requires 0 <= n, holds(cells, data, n * 8), data@.addr % 8 == 0,
    ensures holds(r, data as *mut *mut u8, n),
    decreases n,
{
    layouts();
    if n == 0 { return Cells { map: Map::tracked_empty() }; }
    let k = n - 1;
    let tracked Cells { mut map } = cells;
    let tracked word = loose(&mut map, data, k * 8, k * 8 + 8);
    let start = (data@.addr + k * 8) as usize;
    let tracked word = word.into_typed::<*mut u8>(start);
    let tracked rest = regroup(Cells { map }, data, k);
    let tracked Cells { map: mut words } = rest;
    words.tracked_insert(k, word);
    Cells { map: words }
}

/// `memcpy`. A text that may only be read and an array that this call may write
/// do not overlap. vstd has no contract for a copy of many elements at once.
#[allow(clippy::not_unsafe_ptr_arg_deref)] // The permission says who may write there.
#[verifier::external_body]
#[inline(always)]
pub fn copy(from: &[u8], to: *mut u8, k: usize, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&mut Cells<u8>>)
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

/// Element `i`.
#[inline(always)]
pub fn look<T>(data: *const T, i: usize, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&Cells<T>>) -> (r: &T)
    requires holds(*cells, data as *mut T, n), i < n, cells.map[i as int].is_init(),
    ensures *r == cells.map[i as int].value(),
    opens_invariants none
    no_unwind
{
    proof { inside::<T>(data@.addr as int, i as int, n); }
    assert(cells.map.dom().contains(i as int));
    ptr_ref(data.with_addr(data.addr() + i * size_of::<T>()), Tracked(cells.map.tracked_borrow(i as int)))
}

/// The array of a C caller.
///
/// # Safety
/// `data` has `n` elements, which may be written, and nobody else uses them
/// during `'a`. They need not have a value. If `n` is zero, `data` is not used.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn lend<T>(data: *mut T, n: usize) -> (r: Tracked<Cells<T>>)
    requires lendable(data, n as int),
    ensures holds(r@, data, n as int),
    opens_invariants none
{
    let _ = (data, n);
    Tracked::assume_new()
}

/// The array of a C caller, if every element has a value. Any byte, also padding, is a
/// value of `MaybeUninit<u8>`.
///
/// # Safety
/// As for `lend`, and every element has a value.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn lend_valued<T>(data: *mut T, n: usize) -> (r: Tracked<Cells<T>>)
    requires lendable(data, n as int),
    ensures holds(r@, data, n as int), valued(r@, n as int),
{
    let _ = (data, n);
    Tracked::assume_new()
}

/// The array of a C caller that is only read.
///
/// # Safety
/// `data` has `n` elements with a value, which nobody changes during `'a`. If `n` is
/// zero, `data` is not used.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn show<'a, T>(data: *const T, n: usize) -> (r: Tracked<&'a Cells<T>>)
    requires lendable(data as *mut T, n as int),
    ensures holds(*r@, data as *mut T, n as int), valued(*r@, n as int),
{
    let _ = (data, n);
    Tracked::assume_new()
}

/// What a string of these elements ends with.
pub trait End: Sized {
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
pub struct Text<'a, T: End> {
    at: *const T,
    n: Ghost<int>,
    cells: Tracked<&'a Cells<T>>,
    from: Ghost<int>,
    base: Ghost<*mut T>,
}

/// `at` is element `i` of the `n` elements at `base`.
#[inline(always)]
pub open spec fn within<T>(cells: Cells<T>, base: *mut T, n: int, at: *const T, i: int) -> bool {
    holds(cells, base, n) && at as *mut T == place(base, i)
}

/// `n` elements for which `end` does not hold, and then one for which it does.
#[inline(always)]
pub open spec fn ends<T: End>(cells: Cells<T>, n: int) -> bool {
    &&& 0 <= n
    &&& forall|i: int| #![trigger cells.map[i]] 0 <= i <= n ==>
        cells.map[i].is_init() && (cells.map[i].value().end() <==> i == n)
}

/// The first `n` elements.
#[inline(always)]
pub open spec fn content<T>(cells: Cells<T>, n: int) -> Seq<T> {
    Seq::new(n as nat, |i: int| cells.map[i].value())
}

impl<'a> Text<'a, u8> {
    /// # Safety
    /// As for `string`.
    #[inline(always)]
    pub unsafe fn bytes(at: *const u8) -> (r: Self)
        requires pointing(at as *mut u8),
        ensures r.rest().len() < usize::MAX,
    {
        unsafe { Self::new(at) }
    }
}
impl<'a> Text<'a, u8> {
    /// Measure through the terminating byte without constructing a Rust slice.
    #[inline(always)]
    pub fn byte_len(&self) -> (n: usize)
        ensures n == self.rest().len(),
    {
        let mut i = 0usize;
        while self.char_at(i) != 0
            invariant i <= self.rest().len(),
            decreases self.rest().len() - i,
        {
            proof {
                broadcast use vstd::layout::layout_of_primitives;
                use_type_invariant(self);
                assert(width::<u8>() == 1);
                assert(self.rest().len() < usize::MAX);
            }
            i += 1;
        }
        i
    }

    /// The characters that are left, measured.
    #[verifier::external_body]
    #[inline(always)]
    pub fn slice(&self) -> (r: &'a [u8])
        ensures r@ == self.rest(), r.len() < isize::MAX,
    {
        // SAFETY: the string ends, and nobody changes it during `'a`.
        unsafe { CStr::from_ptr(self.at.cast()).to_bytes() }
    }

    /// The string from the address `to` on, which a function of C found in it.
    #[inline(always)]
    pub fn beyond(&self, to: usize) -> (r: Self)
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
    #[inline(always)]
    pub open spec fn whole(self) -> Seq<u8> {
        self.rest().push(0u8)
    }

    /// The character `i` places on, or the zero.
    #[inline(always)]
    pub fn look(&self, i: usize) -> (r: u8)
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
    pub fn pass(&mut self, k: usize)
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
    pub fn first(&self, k: usize) -> (r: &'a [u8])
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
    pub unsafe fn wide(at: *const i32) -> (r: Self)
        requires pointing(at as *mut i32),
        ensures r.rest().len() < usize::MAX,
    {
        unsafe { Self::new(at) }
    }
}
impl<'a> Text<'a, i32> {
    /// The characters and the end are in memory, so four times as many still are a number.
    #[inline(always)]
    pub proof fn limits(tracked &self)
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
    pub unsafe fn pointers(at: *const *mut u8) -> (r: Self)
        requires pointing(at as *mut *mut u8),
        ensures r.rest().len() < usize::MAX,
    {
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
    #[inline(always)]
    pub closed spec fn rest(self) -> Seq<T> {
        Seq::new((self.n@ - self.from@) as nat, |i: int| self.cells@.map[self.from@ + i].value())
    }

    /// The address of the next character.
    #[inline(always)]
    pub closed spec fn start(self) -> int {
        self.at@.addr as int
    }

    /// # Safety
    /// As for `string`.
    #[inline(always)]
    unsafe fn new(at: *const T) -> (r: Self)
        requires pointing(at as *mut T),
        ensures r.rest().len() < usize::MAX,
    {
        let (n, cells) = unsafe { string(at) };
        let ghost base = at as *mut T;
        assert(place(base, 0) == base);
        Self { at, n, cells, from: Ghost(0), base: Ghost(base) }
    }

    /// The string of `n` characters at `at`, whose permission the caller has.
    #[inline(always)]
    pub fn known(at: *const T, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&'a Cells<T>>) -> (r: Self)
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
    pub fn span(&self) -> (r: Span<'a, T>)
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
    pub fn again(&self) -> (r: Self)
        ensures r.rest() == self.rest(),
    {
        proof { use_type_invariant(self); }
        Self { at: self.at, n: self.n, cells: self.cells, from: self.from, base: self.base }
    }

    /// The next character, or the one at the end.
    #[inline(always)]
    pub fn peek(&self) -> (r: &'a T)
        ensures (*r).end() <==> self.rest().len() == 0, !(*r).end() ==> *r == self.rest()[0],
    {
        proof { use_type_invariant(self); }
        let Tracked(cells) = self.cells;
        ptr_ref(self.at, Tracked(cells.map.tracked_borrow(self.from@)))
    }

    /// The character `i` places on, or the one at the end.
    #[inline(always)]
    pub fn char_at(&self, i: usize) -> (r: T)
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
    pub fn place(&self) -> *const T {
        self.at
    }

    /// `place`, for a function of C whose result `beyond` gets.
    #[inline(always)]
    pub fn pointer(&self) -> (r: *const T)
        ensures r@.addr == self.start(),
    {
        self.at
    }

    /// Goes past the next character.
    #[inline(always)]
    pub fn skip(&mut self)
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

/// How many of the first `most` elements a string of `n` uses, with the one that ends it.
#[inline(always)]
pub open spec fn seen(most: int, n: int) -> int {
    if n < most { n + 1 } else { n }
}

/// `n` elements that do not end a string, and then one that does, unless `n` is `most`:
/// then nothing is known about what follows.
#[inline(always)]
pub open spec fn bounded<T: End>(cells: Cells<T>, at: *const T, most: int, n: int) -> bool {
    &&& 0 <= n <= most
    &&& holds(cells, at as *mut T, seen(most, n))
    &&& forall|i: int| #![trigger cells.map[i]] 0 <= i <= n && i < most ==>
        cells.map[i].is_init() && (cells.map[i].value().end() <==> i == n)
}

/// The string of a C caller, or only the `most` elements in front of its end.
///
/// # Safety
/// The elements from `at` up to the first that ends the string, but at most `most`, have
/// a value and do not change during `'a`. If `most` is zero, `at` is not used.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn prefix<'a, T: End>(at: *const T, most: usize) -> (r: (Ghost<int>, Tracked<&'a Cells<T>>))
    requires most == 0 || pointing(at as *mut T),
    ensures bounded(*r.1@, at, most as int, r.0@), seen(most as int, r.0@) <= isize::MAX, in_allocation(at as *mut T, seen(most as int, r.0@) * width::<T>()),
{
    let _ = (at, most);
    (Ghost::assume_new(), Tracked::assume_new())
}

/// How many elements there are, without a look at one behind them.
#[inline(always)]
pub fn length(at: *const u8, most: usize, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&Cells<u8>>)
    -> (r: usize)
    requires bounded(*cells, at, most as int, n),
    ensures r == n,
{
    let mut i = 0;
    while i < most && *look(at, i, Ghost(seen(most as int, n)), Tracked(cells)) != 0
        invariant bounded(*cells, at, most as int, n), i <= n,
        decreases most - i,
    {
        i += 1;
    }
    i
}

/// An array that may end early, like the bytes that `mbrtowc` gets.
pub struct Span<'a, T: End> {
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
        &&& bounded(*self.cells@, self.base@ as *const T, self.most@, self.n@)
        &&& 0 <= self.from@ <= self.n@
        &&& self.at as *mut T == place(self.base@, self.from@)
    }

    /// The elements that are left, without the one that ends them.
    #[inline(always)]
    pub closed spec fn rest(self) -> Seq<T> {
        Seq::new((self.n@ - self.from@) as nat, |i: int| self.cells@.map[self.from@ + i].value())
    }

    /// How many elements are left of those that the caller allowed.
    #[inline(always)]
    pub closed spec fn left(self) -> int {
        self.most@ - self.from@
    }

    /// The address of the next element.
    #[inline(always)]
    pub closed spec fn start(self) -> int {
        self.at@.addr as int
    }

    /// # Safety
    /// As for `prefix`.
    #[inline(always)]
    pub unsafe fn new(at: *const T, most: usize) -> (r: Self)
        requires most == 0 || pointing(at as *mut T),
        ensures r.left() == most, r.rest().len() <= most, r.start() == at@.addr,
    {
        let (n, cells) = unsafe { prefix(at, most) };
        let ghost base = at as *mut T;
        assert(0 * width::<T>() == 0);
        assert(place(base, 0)@ == base@);
        assert(place(base, 0) == base);
        Self { at, most: Ghost(most as int), n, cells, from: Ghost(0), base: Ghost(base) }
    }

    /// Never more elements than were allowed, and one behind them if there are fewer.
    #[inline(always)]
    pub proof fn limits(tracked &self)
        ensures 0 <= self.rest().len() <= self.left(),
    {
        use_type_invariant(self);
    }

    /// None of the elements that are left ends them.
    #[inline(always)]
    pub proof fn apart(tracked &self)
        ensures forall|i: int| 0 <= i < self.rest().len() ==> !(#[trigger] self.rest()[i]).end(),
    {
        use_type_invariant(self);
    }

    /// The element `i` places on, or the one that ends them.
    #[inline(always)]
    pub fn item(&self, i: usize) -> (r: T)
        where T: Copy
        requires i <= self.rest().len(), i < self.left(),
        ensures r.end() <==> i == self.rest().len(), i < self.rest().len() ==> r == self.rest()[i as int],
    {
        proof {
            use_type_invariant(self);
            let base = self.base@;
            let there = seen(self.most@, self.n@);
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
    pub fn address(&self, i: usize) -> (r: *const T)
        requires i <= self.rest().len(),
        ensures r@.addr == self.start() + i * width::<T>(),
    {
        proof {
            use_type_invariant(self);
            let base = self.base@;
            let there = seen(self.most@, self.n@);
            inside::<T>(base@.addr as int, self.from@ + i, there);
            inside::<T>(base@.addr as int, self.from@, there);
            assert((self.from@ + i) * width::<T>() == self.from@ * width::<T>() + i * width::<T>()) by (nonlinear_arith);
        }
        self.at.with_addr(self.at.addr() + i * size_of::<T>())
    }

    /// Goes past `k` elements.
    #[inline(always)]
    pub fn advance(&mut self, k: usize)
        requires k <= old(self).rest().len(),
        ensures
            final(self).rest() == old(self).rest().skip(k as int), final(self).left() == old(self).left() - k,
            final(self).start() == old(self).start() + k * width::<T>(),
    {
        proof {
            use_type_invariant(&*self);
            let base = self.base@;
            let there = seen(self.most@, self.n@);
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
    #[inline(always)]
    pub proof fn room(tracked &self)
        ensures 4 * self.rest().len() <= usize::MAX,
    {
        broadcast use vstd::layout::layout_of_primitives;
        use_type_invariant(self);
        assert(width::<i32>() == 4);
        inside::<i32>(self.base@@.addr as int, self.n@, seen(self.most@, self.n@));
    }
}

/// The string of a C caller that this call may write.
///
/// # Safety
/// The characters from `at` up to the first that ends the string have a value and may be
/// written, and nobody else uses them during the call.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn own_string<T: End>(at: *mut T) -> (r: (Ghost<int>, Tracked<Cells<T>>))
    requires pointing(at),
    ensures 0 <= r.0@ < isize::MAX, holds(r.1@, at, r.0@ + 1), ends(r.1@, r.0@), in_allocation(at, (r.0@ + 1) * width::<T>()),
{
    let _ = at;
    (Ghost::assume_new(), Tracked::assume_new())
}

/// The first element from `k` on that ends the string.
proof fn first_end<T: End>(cells: Cells<T>, k: int, n: int) -> (r: int)
    requires
        0 <= k < n, valued(cells, n), cells.map[n - 1].value().end(),
        forall|i: int| 0 <= i < k ==> !(#[trigger] cells.map[i]).value().end(),
    ensures k <= r < n, ends(cells, r),
    decreases n - k,
{
    if cells.map[k].value().end() { k } else { first_end(cells, k + 1, n) }
}

/// The string of a C caller.
///
/// # Safety
/// The characters from `at` up to the first that ends the string have a value and do not
/// change during `'a`.
#[inline(always)]
pub unsafe fn string<'a, T: End>(at: *const T) -> (r: (Ghost<int>, Tracked<&'a Cells<T>>))
    requires pointing(at as *mut T),
    ensures holds(*r.1@, at as *mut T, r.0@ + 1), ends(*r.1@, r.0@), r.0@ < isize::MAX, in_allocation(at as *mut T, (r.0@ + 1) * width::<T>()),
{
    // SAFETY: the contract.
    unsafe { prefix(at, usize::MAX) }
}

/// The bytes of a slice.
#[verifier::external_body]
#[inline(always)]
pub fn cells_of(s: &[u8]) -> (r: (*const u8, Tracked<&Cells<u8>>))
    ensures
        aligned(r.0 as *mut u8), holds(*r.1@, r.0 as *mut u8, s.len() as int), valued(*r.1@, s.len() as int),
        forall|i: int| 0 <= i < s.len() ==> (#[trigger] r.1@.map[i]).value() == s@[i],
    opens_invariants none
    no_unwind
{
    (s.as_ptr(), Tracked::assume_new())
}

/// The slice of these bytes. The pinned vstd has no such step.
#[verifier::external_body]
#[inline(always)]
fn slice_of(at: *const u8, n: usize, Tracked(cells): Tracked<&Cells<u8>>) -> (r: &[u8])
    requires n <= isize::MAX, aligned(at as *mut u8), holds(*cells, at as *mut u8, n as int), valued(*cells, n as int),
    ensures r.len() == n, forall|i: int| 0 <= i < n ==> #[trigger] r@[i] == cells.map[i].value(),
{
    // SAFETY: the precondition.
    unsafe { slice::from_raw_parts(at, n) }
}

/// The string at the start of a slice.
#[inline(always)]
pub fn ended<'a>(s: &'a [u8], Ghost(n): Ghost<int>) -> (r: Text<'a, u8>)
    requires 0 <= n < s.len(), s@[n] == 0,
    ensures r.rest().len() <= n,
{
    let (at, Tracked(cells)) = cells_of(s);
    let ghost base = at as *mut u8;
    let ghost end = first_end(*cells, 0, n + 1);
    assert(place(base, 0) == base);
    Text { at, n: Ghost(end), cells: Tracked(cells), from: Ghost(0), base: Ghost(base) }
}

/// The string of a C caller, measured.
///
/// # Safety
/// As for `string`.
#[inline(always)]
pub unsafe fn measured<'a>(at: *const u8) -> (r: &'a [u8])
    requires pointing(at as *mut u8),
    ensures forall|i: int| 0 <= i < r.len() ==> #[trigger] r@[i] != 0,
{
    // SAFETY: the contract.
    let text = unsafe { Text::bytes(at) };
    proof { use_type_invariant(&text); }
    text.slice()
}

/// The same, but no byte from `most` on is read.
///
/// # Safety
/// As for `prefix`.
#[inline(always)]
pub unsafe fn limited<'a>(at: *const u8, most: usize) -> (r: &'a [u8])
    requires aligned(at as *mut u8), most == 0 || pointing(at as *mut u8),
    ensures r.len() <= most, forall|i: int| 0 <= i < r.len() ==> #[trigger] r@[i] != 0,
{
    // SAFETY: the contract.
    let (n, cells) = unsafe { prefix(at, most) };
    let r = length(at, most, n, cells);
    proof { inside::<u8>(at@.addr as int, n@, seen(most as int, n@)); }
    slice_of(at, r, cells)
}

/// Bytes of a C caller that this call reads.
///
/// # Safety
/// As for `show`.
#[inline(always)]
pub unsafe fn bytes<'a>(data: *const u8, n: usize) -> (r: &'a [u8])
    requires n <= isize::MAX, lendable(data as *mut u8, n as int),
    ensures r.len() == n,
{
    if n == 0 { return &[]; }
    // SAFETY: the contract.
    let cells = unsafe { show(data, n) };
    slice_of(data, n, cells)
}

/// The array of a C caller as a slice. A slice asks for bytes with a value, and
/// a C caller need not have given them one, so they are unknown from here on.
///
/// # Safety
/// `data` has `n` bytes, which may be written, and nobody else uses them during `'a`.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn filled<'a>(data: *mut u8, n: usize) -> (r: &'a mut [u8])
    requires 0 < n <= isize::MAX, lendable(data, n as int),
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
pub fn at<T>(s: &[T], i: usize) -> (r: &T)
    requires i < s.len(),
    ensures *r == s@[i as int],
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked(i) }
}

/// The same for writing.
#[inline(always)]
pub fn at_mut<T>(s: &mut [T], i: usize) -> (r: &mut T)
    requires i < old(s).len(),
    ensures *r == old(s)@[i as int], final(s)@ == old(s)@.update(i as int, *final(r)),
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked_mut(i) }
}

/// The first `k` elements, also without a check that a proof makes needless.
#[inline(always)]
pub fn head<T>(s: &[T], k: usize) -> (r: &[T])
    requires k <= s.len(),
    ensures r@ == s@.subrange(0, k as int),
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked(..k) }
}

/// The elements from `k` on.
#[inline(always)]
pub fn tail<T>(s: &[T], k: usize) -> (r: &[T])
    requires k <= s.len(),
    ensures r@ == s@.subrange(k as int, s.len() as int),
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked(k..) }
}

/// The same for writing.
#[inline(always)]
pub fn tail_mut<T>(s: &mut [T], k: usize) -> (r: &mut [T])
    requires k <= old(s).len(),
    ensures r@ == old(s)@.subrange(k as int, old(s).len() as int), final(s).len() == old(s).len(),
{
    // SAFETY: the precondition.
    unsafe { s.get_unchecked_mut(k..) }
}

/// Bounds of the live allocation named by a borrowed pointer's provenance.
#[cfg(verus_keep_ghost)]
#[inline(always)]
pub uninterp spec fn allocation_bounds(provenance: Provenance) -> (int, int);

/// A nonzero range lies in one live allocation; its end may be one past.
#[inline(always)]
pub open spec fn in_allocation<T>(p: *mut T, bytes: int) -> bool {
    let (lo, hi) = allocation_bounds(p@.provenance);
    bytes == 0 || (0 <= lo <= p@.addr && 0 < bytes
        && p@.addr + bytes <= hi <= usize::MAX && hi - lo <= isize::MAX)
}

/// Rust's in-bounds pointer addition, without reading or writing the allocation.
///
/// # Safety
/// A nonzero offset must stay within the live allocation of `p`.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn ptr_add<T>(p: *mut T, i: usize) -> (r: *mut T)
    requires in_allocation(p, i * width::<T>()),
    ensures r == place(p, i as int),
    opens_invariants none
    no_unwind
{
    // SAFETY: the offset is either zero or fits in one allocation.
    unsafe { p.add(i) }
}

/// # Safety
/// `p` points to the initialized byte lent by `cell` and remains readable for this call.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn read_volatile_byte(p: *const u8, Tracked(cell): Tracked<&PointsTo<u8>>) -> (r: u8)
    requires cell.ptr() == p as *mut u8, cell.is_init(),
    ensures r == cell.value(),
    opens_invariants none
    no_unwind
{
    // SAFETY: the initialized byte is borrowed for the read.
    unsafe { p.read_volatile() }
}

}
