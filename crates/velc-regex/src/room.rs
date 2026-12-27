//! Arrays of the C caller that a call fills.
#[cfg(verus_keep_ghost)]
use crate::block::{place, width};
use crate::{block::at, bounds::take_result_len};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{MemContents, PointsTo};
use vstd::{prelude::*, raw_ptr::ptr_mut_write};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Cells<T>(core::marker::PhantomData<T>);

verus! {

/// The right to write some elements of an array.
#[cfg(verus_keep_ghost)]
pub tracked struct Cells<T> {
    pub tracked map: Map<int, PointsTo<T>>,
}

#[cfg(verus_keep_ghost)]
impl<T> Cells<T> {
    /// These are the first `n` elements at `data`.
    pub open spec fn holds(self, data: *mut T, n: int) -> bool {
        &&& data@.addr + n * width::<T>() <= usize::MAX
        &&& forall|i: int| #![trigger self.map.dom().contains(i)] #![trigger self.map[i]] 0 <= i < n ==>
            self.map.dom().contains(i) && self.map[i].ptr() == place(data, i)
    }
}

/// So many elements can be here.
pub open spec fn lendable<T>(data: *mut T, n: int) -> bool {
    &&& data@.addr + n * width::<T>() <= usize::MAX
    &&& n == 0 || data@.addr != 0 && data@.addr as int % vstd::layout::align_of::<T>() as int == 0
}

/// An array with `n` elements, which may have no value.
#[allow(dead_code)] // The ghost field.
pub struct Room<T> {
    data: *mut T,
    n: usize,
    cells: Tracked<Cells<T>>,
}

impl<T> Room<T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.cells@.holds(self.data, self.n as int)
    }

    /// What is in the array.
    pub closed spec fn all(self) -> Seq<MemContents<T>> {
        Seq::new(self.n as nat, |i: int| self.cells@.map[i].opt_value())
    }

    /// # Safety
    /// As for `lend`.
    #[inline(always)]
    pub unsafe fn new(data: *mut T, n: usize) -> (r: Self)
        requires lendable(data, n as int),
        ensures r.all().len() == n,
    {
        let cells = unsafe { lend(data, n) };
        Self { data, n, cells }
    }

    /// Stores into element `i`. False if there is none.
    #[inline(always)]
    pub fn set(&mut self, i: usize, v: T) -> (r: bool)
        ensures
            r == (i < old(self).all().len()),
            r ==> final(self).all() == old(self).all().update(i as int, MemContents::Init(v)),
            !r ==> final(self).all() == old(self).all(),
    {
        proof { use_type_invariant(&*self); }
        if i >= self.n { return false; }
        put(self.data, i, v, Ghost(self.n as int), Tracked(self.cells.borrow_mut()));
        proof { assert(self.all() =~= old(self).all().update(i as int, MemContents::Init(v))); }
        true
    }
}

/// Stores into element `i`.
#[inline(always)]
fn put<T>(data: *mut T, i: usize, v: T, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&mut Cells<T>>)
    requires old(cells).holds(data, n), i < n,
    ensures
        final(cells).holds(data, n), final(cells).map[i as int].opt_value() == MemContents::Init(v),
        forall|j: int| 0 <= j < n && j != i ==> #[trigger] final(cells).map[j] == old(cells).map[j],
    opens_invariants none
    no_unwind
{
    proof { inside::<T>(data@.addr as int, i as int, n); }
    assert(cells.map.dom().contains(i as int));
    let tracked mut one = cells.map.tracked_remove(i as int);
    ptr_mut_write(at(data, i), Tracked(&mut one), v);
    proof { cells.map.tracked_insert(i as int, one); }
}

/// The address of an element does not wrap.
proof fn inside<T>(start: int, i: int, n: int)
    requires 0 <= i < n, 0 <= start, start + n * width::<T>() <= usize::MAX,
    ensures 0 <= i * width::<T>(), start + i * width::<T>() <= usize::MAX,
{
    vstd::arithmetic::mul::lemma_mul_inequality(i, n, width::<T>());
    vstd::arithmetic::mul::lemma_mul_nonnegative(i, width::<T>());
}

/// What `regerror` leaves in `out`: as much of the text as fits, and a zero.
pub open spec fn terminated(out: Seq<MemContents<u8>>, text: Seq<u8>) -> bool {
    let len = if text.len() < out.len() { text.len() as int } else { out.len() - 1 };
    &&& forall|i: int| 0 <= i < len ==> #[trigger] out[i] == MemContents::Init(text[i])
    &&& out[len] == MemContents::Init(0u8)
}

/// Stores as much of a text as fits with a zero after it.
///
/// # Safety
/// If `n` is not zero, `data` has `n` bytes that nobody else uses meanwhile.
#[inline(always)]
pub unsafe fn cut(text: &[u8], data: *mut u8, n: usize) -> (r: Option<Room<u8>>)
    requires lendable(data, n as int),
    ensures match r {
        Some(out) => out.all().len() == n && n > 0 && terminated(out.all(), text@),
        None => n == 0,
    },
{
    if n == 0 { return None; }
    let len = take_result_len(text.len(), n);
    let Tracked(mut cells) = unsafe { lend(data, n) };
    copy(text, data, len, Ghost(n as int), Tracked(&mut cells));
    put(data, len, 0, Ghost(n as int), Tracked(&mut cells));
    Some(Room { data, n, cells: Tracked(cells) })
}

/// The array of a C caller.
///
/// # Safety
/// `data` has `n` elements, which may be written, and nobody else uses them
/// meanwhile.
#[verifier::external_body]
#[inline(always)]
unsafe fn lend<T>(data: *mut T, n: usize) -> (r: Tracked<Cells<T>>)
    requires lendable(data, n as int),
    ensures r@.holds(data, n as int),
{
    let _ = (data, n);
    Tracked::assume_new()
}

/// Stores the first `len` bytes of a text at the start of an array.
#[inline(always)]
fn copy(from: &[u8], to: *mut u8, len: usize, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&mut Cells<u8>>)
    requires len <= from@.len(), len <= n, old(cells).holds(to, n),
    ensures
        final(cells).holds(to, n),
        forall|i: int| 0 <= i < len ==> (#[trigger] final(cells).map[i]).opt_value() == MemContents::Init(from@[i]),
        forall|i: int| len <= i < n ==> #[trigger] final(cells).map[i] == old(cells).map[i],
{
    let text = match from.get(..len) { Some(s) => s, None => &[] };
    let mut i = 0;
    while i < text.len()
        invariant
            i <= len <= n, text@ == from@.take(len as int), len <= from@.len(), cells.holds(to, n),
            forall|j: int| 0 <= j < i ==> (#[trigger] cells.map[j]).opt_value() == MemContents::Init(from@[j]),
            forall|j: int| i <= j < n ==> #[trigger] cells.map[j] == old(cells).map[j],
        decreases len - i,
    {
        put(to, i, text[i], Ghost(n), Tracked(cells));
        i += 1;
    }
}

}
