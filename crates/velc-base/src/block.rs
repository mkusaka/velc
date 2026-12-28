//! The growth of a block of a buffer.
pub use crate::heap::*;
use core::ptr::NonNull;
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::mul::*;
use vstd::prelude::*;

verus! {

/// What a buffer answers if there is no room: ENOMEM, which is also REG_ESPACE.
pub const SPACE: i32 = 12;

/// The new capacity of a buffer that must hold `need` elements.
#[inline]
pub fn grown(cap: usize, need: usize, limit: usize) -> (r: Option<usize>)
    ensures
        r.is_some() == (need <= limit),
        r.is_some() ==> need <= r.unwrap() <= limit,
        r.is_some() && cap <= limit / 2 ==> r.unwrap() >= 2 * cap,
    opens_invariants none
    no_unwind
{
    if need > limit {
        return None;
    }
    let mut new = if cap > limit / 2 { limit } else { cap * 2 };
    if new < 8 {
        new = if limit < 8 { limit } else { 8 };
    }
    Some(if new < need { need } else { new })
}

/// Makes room for `need` elements, or changes nothing.
///
/// # Safety
/// What `requires` says; the permissions show it.
#[inline(always)]
pub unsafe fn grow<T>(data: &mut NonNull<T>, cap: &mut usize, need: usize, Tracked(block): Tracked<&mut Block<T>>)
    -> (r: Result<(), i32>)
    requires old(block).owns(old(data).as_ptr(), *old(cap) as int), need > *old(cap),
    ensures
        final(block).owns(final(data).as_ptr(), *final(cap) as int),
        r is Ok ==> need <= *final(cap),
        r is Ok ==> forall|i: int| 0 <= i < *old(cap) ==>
            (#[trigger] final(block).items[i]).opt_value() == old(block).items[i].opt_value(),
        r is Err ==> r == Err::<(), i32>(SPACE) && *final(data) == *old(data) && *final(cap) == *old(cap)
            && *final(block) == *old(block),
    opens_invariants none
    no_unwind
{
    broadcast use {vstd::set_lib::range_set_properties, vstd::raw_ptr::group_raw_ptr_axioms};
    // The allocator cannot serve such types. Known at compile time.
    if size_of::<T>() == 0 || align_of::<T>() > ALIGNMENT {
        return Err(SPACE);
    }
    vstd::layout::layout_for_type_is_valid::<T>();
    let limit = isize::MAX as usize / size_of::<T>();
    let Some(new) = grown(*cap, need, limit) else { return Err(SPACE); };
    let ghost count = *cap as int;
    let ghost size = width::<T>();
    proof {
        lemma_mul_inequality(new as int, limit as int, size);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(isize::MAX as int, size);
        lemma_mul_is_commutative(limit as int, size);
        lemma_mul_inequality(count, new as int, size);
        lemma_mul_strictly_positive(new as int, size);
    }
    let old = if *cap == 0 { core::ptr::null_mut() } else { data.as_ptr() };
    // SAFETY: `block` owns `old`, or `old` is null and there is no block. The
    // size did not wrap, and the elements fit the alignment.
    let (moved, Tracked(rest)) = unsafe { resize(old, new * size_of::<T>(), Ghost(count), Tracked(block)) };
    let Some(moved) = NonNull::new(moved) else { return Err(SPACE); };
    *data = moved;
    *cap = new;
    proof {
        let at = moved.as_ptr();
        aligned(at@.addr as int, grain::<T>());
        lemma_mul_is_distributive_sub_other_way(size, new as int, count);
        let tracked rest = elements(rest, at, count, new as int);
        block.items.tracked_union_prefer_right(rest);
        assert(block.items.dom() =~= Set::<int>::range(0, new as int));
    }
    Ok(())
}

}
