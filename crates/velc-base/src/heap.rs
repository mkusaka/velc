//! Blocks of the C allocator and the ghost right to use and free them.
//!
//! `obtain`, `resize` and `release` are `malloc`, `realloc` and `free` with the
//! promises of the C allocator, and the only trusted functions here.
mod entry;
use core::{ffi::c_void, ptr::NonNull};
pub use entry::request;
// The buffer harness stubs the same imported free that release calls.
#[cfg(kani)]
pub(crate) use entry::{Own, free};
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::{mul::*, power2::is_pow2};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{DeallocData, MemContents, PtrData, ptr_mut_from_data};
use vstd::{
    prelude::*,
    raw_ptr::{Dealloc, PointsTo, PointsToRaw, ptr_mut_write, ptr_ref},
};

unsafe extern "C" {
    pub fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
}

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Block<T>(core::marker::PhantomData<T>);

verus! {

/// What `malloc` aligns every block to.
pub const ALIGNMENT: usize = 16;

/// The memory of every element of a block, and the right to free the block.
#[cfg(verus_keep_ghost)]
pub tracked struct Block<T> {
    pub tracked items: Map<int, PointsTo<T>>,
    pub tracked right: Option<Dealloc>,
}

#[inline(always)]
pub open spec fn width<T>() -> int {
    vstd::layout::size_of::<T>() as int
}

#[inline(always)]
pub open spec fn grain<T>() -> int {
    vstd::layout::align_of::<T>() as int
}

/// The address of element `i`.
#[inline(always)]
pub open spec fn place<T>(data: *mut T, i: int) -> *mut T {
    ptr_mut_from_data(PtrData { addr: (data@.addr + i * width::<T>()) as usize, ..data@ })
}

/// The right to free the `size` bytes at `data`.
#[inline(always)]
pub open spec fn frees<T>(right: Dealloc, data: *mut T, size: int) -> bool {
    right@ == (DeallocData {
        addr: data@.addr, size: size as nat, align: ALIGNMENT as nat, provenance: data@.provenance })
}

#[cfg(verus_keep_ghost)]
impl<T> Block<T> {
    /// This is the whole block at `data`, with `cap` elements, or nothing if
    /// `cap` is zero.
    #[inline(always)]
    pub open spec fn owns(self, data: *mut T, cap: int) -> bool {
        &&& 0 <= cap && cap * width::<T>() <= isize::MAX
        &&& data@.addr as int % grain::<T>() == 0
        &&& data@.addr + cap * width::<T>() <= usize::MAX + 1
        &&& self.items.dom() == Set::<int>::range(0, cap)
        &&& forall|i: int| 0 <= i < cap ==> (#[trigger] self.items[i]).ptr() == place(data, i)
        &&& match self.right {
            None => cap == 0,
            Some(right) => cap != 0 && width::<T>() != 0 && frees(right, data, cap * width::<T>()),
        }
    }

    /// The first `len` elements have a value.
    #[inline(always)]
    pub open spec fn filled(self, len: int) -> bool {
        forall|i: int| 0 <= i < len ==> (#[trigger] self.items[i]).is_init()
    }

    #[inline(always)]
    pub proof fn nothing() -> (tracked block: Self)
        ensures block.items == Map::<int, PointsTo<T>>::empty(), block.right is None,
    {
        Block { items: Map::tracked_empty(), right: None }
    }
}

/// C `realloc`, or `malloc` if there is no block yet. A failure gives null and
/// keeps the old block. Otherwise the old block is gone, the new one has its
/// contents and the alignment of `malloc`, and the rest of it has no value.
///
/// # Safety
/// What `requires` says; the permissions show it.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn resize<T>(from: *mut T, size: usize, Ghost(cap): Ghost<int>, Tracked(block): Tracked<&mut Block<T>>)
    -> (r: (*mut T, Tracked<PointsToRaw>))
    requires
        old(block).owns(from, cap),
        cap == 0 ==> from@.addr == 0,
        0 < width::<T>() && grain::<T>() <= ALIGNMENT,
        0 < size && cap * width::<T>() <= size,
    ensures
        r.0@.addr == 0 ==> *final(block) == *old(block),
        r.0@.addr != 0 ==> {
            &&& r.0@.addr % ALIGNMENT == 0 && r.0@.addr + size <= usize::MAX + 1
            &&& final(block).items.dom() == Set::<int>::range(0, cap)
            &&& forall|i: int| 0 <= i < cap ==> (#[trigger] final(block).items[i]).ptr() == place(r.0, i)
                && final(block).items[i].opt_value() == old(block).items[i].opt_value()
            &&& final(block).right is Some && frees(final(block).right->0, r.0, size as int)
            &&& r.1@.is_range(r.0@.addr + cap * width::<T>(), size - cap * width::<T>())
            &&& r.1@.provenance() == r.0@.provenance
        },
    opens_invariants none
    no_unwind
{
    // SAFETY: `from` is null or, by the precondition, a live block of the
    // allocator that nobody else can use.
    (unsafe { realloc(from.cast(), size) }.cast(), Tracked::assume_new())
}

/// The memory of a new block, if there is one, and the right to free it.
pub type Fresh<M> = Option<(M, Dealloc)>;

/// This is all of the `size` bytes at `data`, and the right to free them.
#[inline(always)]
pub open spec fn owned(own: Fresh<PointsToRaw>, data: *mut u8, size: int) -> bool {
    &&& own is Some && frees((own->0).1, data, size)
    &&& (own->0).0.is_range(data@.addr as int, size)
    &&& (own->0).0.provenance() == data@.provenance
}

/// Frees a block of bytes.
///
/// # Safety
/// What `requires` says; the permissions show it.
#[inline(always)]
pub unsafe fn discard(data: *mut u8, Ghost(size): Ghost<int>, Tracked(own): Tracked<Fresh<PointsToRaw>>)
    requires owned(own, data, size),
    opens_invariants none
    no_unwind
{
    let tracked (bytes, right) = own.tracked_unwrap();
    // SAFETY: the precondition is the right to the whole block.
    unsafe { release(data, Ghost(size), Tracked(bytes), Tracked(right)) }
}

/// C `malloc` for one value. The result is null, or the address of a new block
/// with the alignment of `malloc`, which has no value yet.
#[verifier::external_body]
#[inline(always)]
pub fn obtain<T>(size: usize) -> (r: (*mut T, Tracked<Fresh<PointsToRaw>>))
    requires 0 < size,
    ensures
        r.0@.addr != 0 ==> {
            &&& r.0@.addr % ALIGNMENT == 0 && r.0@.addr + size <= usize::MAX
            &&& r.1@ is Some && frees((r.1@->0).1, r.0, size as int)
            &&& (r.1@->0).0.is_range(r.0@.addr as int, size as int)
            &&& (r.1@->0).0.provenance() == r.0@.provenance
        },
    opens_invariants none
    no_unwind
{
    request::<T>(size)
}

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct One<T>(core::marker::PhantomData<T>);

/// A value in a block of its own.
#[cfg(verus_keep_ghost)]
pub tracked struct One<T> {
    pub tracked value: PointsTo<T>,
    pub tracked right: Dealloc,
}

#[cfg(verus_keep_ghost)]
impl<T> One<T> {
    #[inline(always)]
    pub open spec fn at(self, p: *mut T) -> bool {
        &&& self.value.ptr() == p && self.value.is_init()
        &&& p@.addr + width::<T>() <= usize::MAX
        &&& frees(self.right, p, width::<T>())
    }
}

/// A value in a new block, or null.
#[inline(always)]
pub fn boxed<T>(value: T) -> (r: (*mut T, Tracked<Option<One<T>>>))
    requires grain::<T>() <= ALIGNMENT,
    ensures r.0@.addr != 0 ==> r.1@ is Some && r.1@->0.at(r.0) && r.1@->0.value.value() == value,
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    vstd::layout::layout_for_type_is_valid::<T>();
    let (block, Tracked(memory)) = request::<T>(size_of::<T>());
    if block.addr() == 0 {
        return (core::ptr::null_mut(), Tracked(None));
    }
    proof { aligned(block@.addr as int, grain::<T>()); }
    let tracked (bytes, right) = memory.tracked_unwrap();
    let tracked mut cell = bytes.into_typed::<T>(block.addr());
    ptr_mut_write(block, Tracked(&mut cell), value);
    (block, Tracked(Some(One { value: cell, right })))
}

/// Take the bytes and the right to release a boxed value.
#[inline(always)]
pub proof fn unboxed<T>(at: *mut T, tracked one: One<T>) -> (tracked pair: (PointsToRaw, Dealloc))
    requires one.at(at), at@.addr != 0,
    ensures pair.0.is_range(at@.addr as int, width::<T>()), pair.0.provenance() == at@.provenance,
        frees(pair.1, at, width::<T>()),
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let tracked One { value, right } = one;
    let tracked mut value = value;
    value.leak_contents();
    (value.into_raw(), right)
}

/// Return a block from `request` to the shared `free` entry. Unlike `resize`,
/// `request` bounds the address just past the block.
///
/// # Safety
/// What `requires` says; the permissions show it.
#[inline(always)]
pub unsafe fn checked_release<T>(data: *mut T, Ghost(size): Ghost<int>, Tracked(bytes): Tracked<PointsToRaw>,
    Tracked(right): Tracked<Dealloc>)
    requires
        0 <= size, data@.addr + size <= usize::MAX,
        frees(right, data, size),
        bytes.is_range(data@.addr as int, size),
        bytes.provenance() == data@.provenance,
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    // SAFETY: the precondition is the right to free this live block.
    unsafe { entry::free(data as *mut u8, Tracked(Some(entry::Own { bytes, right }))) }
}

/// A new block for one value, or null.
#[inline(always)]
pub fn fresh<T>() -> (r: (*mut T, Tracked<Fresh<PointsTo<T>>>))
    requires 0 < width::<T>(), grain::<T>() <= ALIGNMENT,
    ensures
        r.0@.addr != 0 ==> r.1@ is Some && (r.1@->0).0.ptr() == r.0 && frees((r.1@->0).1, r.0, width::<T>()),
    opens_invariants none
    no_unwind
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    vstd::layout::layout_for_type_is_valid::<T>();
    let (at, Tracked(memory)) = obtain::<T>(size_of::<T>());
    if at.addr() == 0 { return (at, Tracked(None)); }
    proof { aligned(at@.addr as int, grain::<T>()); }
    let tracked (bytes, right) = memory.tracked_unwrap();
    let tracked cell = bytes.into_typed::<T>(at.addr());
    (at, Tracked(Some((cell, right))))
}

/// The elements of a block.
pub type Items<T> = Map<int, PointsTo<T>>;

/// A new block for `n` values, if there is one. It has no value yet. The right to
/// free it ends here.
#[inline(always)]
pub fn array<T>(n: usize) -> (r: Option<(*mut T, Tracked<Items<T>>)>)
    requires 0 < width::<T>(), grain::<T>() <= ALIGNMENT, 0 < n, n * width::<T>() <= isize::MAX,
    ensures r matches Some(r) ==> {
        &&& r.0@.addr != 0 && r.0@.addr % ALIGNMENT == 0 && r.0@.addr + n * width::<T>() <= usize::MAX
        &&& forall|i: int| 0 <= i < n ==> r.1@.dom().contains(i) && (#[trigger] r.1@[i]).ptr() == place(r.0, i)
    },
{
    vstd::layout::layout_for_type_is_valid::<T>();
    let size = n * size_of::<T>();
    assert(size > 0) by (nonlinear_arith) requires size == n * width::<T>(), 0 < n, 0 < width::<T>();
    let (at, Tracked(memory)) = obtain::<T>(size);
    // No block ends at the last address.
    if at.addr() == 0 || at.addr() > usize::MAX - size { return None; }
    proof { aligned(at@.addr as int, grain::<T>()); }
    let tracked (bytes, _right) = memory.tracked_unwrap();
    let tracked items = elements(bytes, at, 0, n as int);
    Some((at, Tracked(items)))
}

/// C `free`. It takes all bytes of the block, so none can be used afterwards.
///
/// # Safety
/// What `requires` says; the permissions show it.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn release<T>(data: *mut T, Ghost(size): Ghost<int>, Tracked(bytes): Tracked<PointsToRaw>,
    Tracked(right): Tracked<Dealloc>)
    requires
        frees(right, data, size),
        bytes.is_range(data@.addr as int, size),
        bytes.provenance() == data@.provenance,
    opens_invariants none
    no_unwind
{
    // SAFETY: the precondition is the right to free this live block.
    unsafe { entry::free(data.cast(), Tracked(Some(entry::Own { bytes, right }))) }
}

/// Elements `from` to `to` of a block whose bytes have no value yet.
#[inline(always)]
pub proof fn elements<T>(tracked bytes: PointsToRaw, data: *mut T, from: int, to: int)
    -> (tracked items: Map<int, PointsTo<T>>)
    requires
        0 <= from <= to, width::<T>() != 0,
        width::<T>() % grain::<T>() == 0, grain::<T>() != 0,
        data@.addr as int % grain::<T>() == 0,
        data@.addr + to * width::<T>() <= usize::MAX + 1,
        bytes.is_range(data@.addr + from * width::<T>(), (to - from) * width::<T>()),
        bytes.provenance() == data@.provenance,
    ensures
        items.dom() == Set::<int>::range(from, to),
        forall|i: int| from <= i < to ==> (#[trigger] items[i]).ptr() == place(data, i) && items[i].is_uninit(),
    decreases to - from,
{
    broadcast use vstd::set_lib::range_set_properties;
    if from == to {
        let tracked items = Map::tracked_empty();
        assert(items.dom() =~= Set::<int>::range(from, to));
        items
    } else {
        let size = width::<T>();
        let start = data@.addr + from * size;
        lemma_mul_is_distributive_add_other_way(size, from, 1);
        lemma_mul_is_distributive_sub_other_way(size, to, from);
        lemma_mul_is_distributive_sub_other_way(size, to, from + 1);
        lemma_mul_inequality(from + 1, to, size);
        lemma_mul_nonnegative(from, size);
        placed::<T>(data@.addr as int, from);
        let tracked (first, rest) = bytes.split(Set::<int>::range(start, start + size));
        let tracked first = first.into_typed::<T>(start as usize);
        assert(rest.dom() =~= Set::<int>::range(start + size, start + (to - from) * size));
        let tracked mut items = elements(rest, data, from + 1, to);
        items.tracked_insert(from, first);
        assert(items.dom() =~= Set::<int>::range(from, to));
        items
    }
}

/// An element is aligned if the block is.
proof fn placed<T>(addr: int, i: int)
    requires
        grain::<T>() != 0, width::<T>() % grain::<T>() == 0,
        addr % grain::<T>() == 0,
    ensures (addr + i * width::<T>()) % grain::<T>() == 0,
{
    let (size, align) = (width::<T>(), grain::<T>());
    let (a, s) = (addr / align, size / align);
    assert(addr == align * a && size == align * s) by {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(addr, align);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(size, align);
    }
    assert(addr + i * size == align * (a + i * s)) by (nonlinear_arith)
        requires addr == align * a, size == align * s;
    vstd::arithmetic::div_mod::lemma_mod_multiples_basic(a + i * s, align);
    lemma_mul_is_commutative(align, a + i * s);
}

/// The alignment of `malloc` is enough for every type that needs no more.
#[inline(always)]
pub proof fn aligned(addr: int, align: int)
    requires addr % ALIGNMENT as int == 0, is_pow2(align), align <= ALIGNMENT,
    ensures addr % align == 0,
{
    reveal_with_fuel(is_pow2, 6);
    assert(align == 1 || align == 2 || align == 4 || align == 8 || align == 16);
    if align == 1 {} else if align == 2 {} else if align == 4 {} else if align == 8 {} else {}
}

/// A byte needs no alignment.
#[inline(always)]
pub fn byte()
    ensures width::<u8>() == 1, grain::<u8>() == 1,
{
    broadcast use vstd::layout::layout_of_primitives;
    vstd::layout::layout_for_type_is_valid::<u8>();
    proof {
        let align = grain::<u8>();
        if align > 1 { vstd::arithmetic::div_mod::lemma_small_mod(1, align as nat); }
    }
}

/// All bytes of the first `cap` elements. Their values are lost.
#[inline(always)]
pub proof fn bytes<T>(tracked items: Map<int, PointsTo<T>>, data: *mut T, cap: int) -> (tracked bytes: PointsToRaw)
    requires
        0 <= cap, data@.addr + cap * width::<T>() <= usize::MAX + 1,
        width::<T>() != 0,
        items.dom() == Set::<int>::range(0, cap),
        forall|i: int| 0 <= i < cap ==> (#[trigger] items[i]).ptr() == place(data, i),
    ensures
        bytes.is_range(data@.addr as int, cap * width::<T>()),
        bytes.provenance() == data@.provenance,
    decreases cap,
{
    broadcast use {vstd::set_lib::range_set_properties, vstd::raw_ptr::group_raw_ptr_axioms};
    let start = data@.addr as int;
    if cap == 0 {
        let tracked bytes = PointsToRaw::empty(data@.provenance);
        lemma_mul_basics(width::<T>());
        assert(Set::<int>::range(start, start) =~= bytes.dom());
        bytes
    } else {
        let size = width::<T>();
        let last = cap - 1;
        lemma_mul_is_distributive_add_other_way(size, last, 1);
        lemma_mul_nonnegative(last, size);
        let tracked mut items = items;
        let tracked mut one = items.tracked_remove(last);
        assert(items.dom() =~= Set::<int>::range(0, last));
        assert(one.ptr() == place(data, last));
        one.leak_contents();
        let tracked one = one.into_raw();
        let tracked bytes = bytes(items, data, last).join(one);
        assert(Set::<int>::range(start, start + cap * size) =~= bytes.dom());
        bytes
    }
}

/// The pointer to element `i`. A wrong `i` gives a wrong pointer and does no
/// harm by itself: only `read` and `write` use the memory.
#[inline(always)]
pub fn at<T>(data: *mut T, i: usize) -> (p: *mut T)
    requires data@.addr + i * width::<T>() <= usize::MAX,
    ensures p == place(data, i as int),
    opens_invariants none
    no_unwind
{
    data.with_addr(data.addr() + i * size_of::<T>())
}

/// Frees the block of a buffer that has one.
///
/// # Safety
/// What `requires` says; the permissions show it.
#[inline(always)]
pub unsafe fn give_back<T>(data: NonNull<T>, cap: &mut usize, Tracked(block): Tracked<&mut Block<T>>)
    requires old(block).owns(data.as_ptr(), *old(cap) as int), *old(cap) != 0,
    ensures *final(cap) == 0, final(block).owns(data.as_ptr(), 0),
    opens_invariants none
    no_unwind
{
    broadcast use vstd::set_lib::range_set_properties;
    let ghost count = *cap as int;
    let tracked mut all = Block::nothing();
    proof {
        vstd::modes::tracked_swap(block, &mut all);
        assert(block.items.dom() =~= Set::<int>::range(0, 0));
    }
    let tracked Block { items, right } = all;
    let tracked bytes = bytes(items, data.as_ptr(), count);
    *cap = 0;
    // SAFETY: the whole block was swapped out of the buffer.
    unsafe { release(data.as_ptr(), Ghost(count * width::<T>()), Tracked(bytes), Tracked(right.tracked_unwrap())) };
}

/// Stores a value in element `i`.
///
/// # Safety
/// What `requires` says; the permissions show it.
#[inline(always)]
pub unsafe fn write<T>(data: NonNull<T>, i: usize, value: T, Ghost(cap): Ghost<int>,
    Tracked(block): Tracked<&mut Block<T>>)
    requires old(block).owns(data.as_ptr(), cap), i < cap,
    ensures
        final(block).owns(data.as_ptr(), cap),
        final(block).items[i as int].opt_value() == MemContents::Init(value),
        forall|j: int| 0 <= j < cap && j != i ==> #[trigger] final(block).items[j] == old(block).items[j],
    opens_invariants none
    no_unwind
{
    broadcast use vstd::set_lib::range_set_properties;
    proof { inside(*block, data.as_ptr(), i as int, cap); }
    let ghost before = *block;
    let tracked one = block.items.tracked_borrow_mut(i as int);
    ptr_mut_write(at(data.as_ptr(), i), Tracked(one), value);
    proof { assert(block.items.dom() =~= before.items.dom()); }
}

/// The value of element `i`.
///
/// # Safety
/// What `requires` says; the permissions show it.
#[inline(always)]
pub unsafe fn read<T: Copy>(data: NonNull<T>, i: usize, Ghost(cap): Ghost<int>, Tracked(block): Tracked<&Block<T>>)
    -> (value: T)
    requires block.owns(data.as_ptr(), cap), i < cap, block.items[i as int].is_init(),
    ensures value == block.items[i as int].value(),
    opens_invariants none
    no_unwind
{
    broadcast use vstd::set_lib::range_set_properties;
    proof { inside(*block, data.as_ptr(), i as int, cap); }
    *ptr_ref(at(data.as_ptr(), i), Tracked(block.items.tracked_borrow(i as int)))
}

/// A block has fewer elements than bytes.
#[inline(always)]
pub proof fn few<T>(block: Block<T>, data: *mut T, cap: int)
    requires block.owns(data, cap),
    ensures cap <= isize::MAX,
{
    if cap != 0 { lemma_mul_ordering(cap, width::<T>()); }
}

/// The address of an element of a block does not wrap.
proof fn inside<T>(block: Block<T>, data: *mut T, i: int, cap: int)
    requires block.owns(data, cap), 0 <= i < cap,
    ensures data@.addr + i * width::<T>() <= usize::MAX, 0 <= i * width::<T>() <= usize::MAX,
{
    let size = width::<T>();
    lemma_mul_inequality(i + 1, cap, size);
    lemma_mul_is_distributive_add_other_way(size, i, 1);
    lemma_mul_nonnegative(i, size);
}

}
