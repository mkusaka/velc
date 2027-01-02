//! Native Linux allocator with locked small pools and direct private mappings.
//! ABI functions accept only null and live owned allocation starts unless otherwise specified.
//!
//! The functions in `verus!` take and give the right to a block. The functions
//! with a C name behind them only turn the promise of the C caller into it.
#![allow(clippy::collapsible_if)] // Verus has no `let` in a condition.
use core::ffi::{c_int, c_void};
use core::ptr;
use core::sync::atomic::{AtomicPtr, Ordering};
use velc_base::auxv;
use velc_base::defined;
use vstd::prelude::*;
use vstd::raw_ptr::ptr_mut_write;

use super::block::{Block, describe, hand_out, owner};
#[cfg(verus_keep_ghost)]
use super::block::{Origin, carve};
#[cfg(verus_keep_ghost)]
use super::blocks::owns;
use super::blocks::{Own, Place};
use super::errno::{errno, set_errno};
use super::memory::{Header, Mapping, map, unmap, zero};
use super::pool_logic::DIRECT_PAGE;
#[cfg(verus_keep_ghost)]
use super::pool_logic::recycle_extent;
use super::resize_tx::MUSL_SIZE_LIMIT;

verus! {

broadcast use vstd::raw_ptr::group_raw_ptr_axioms;

pub(super) const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
pub(super) const BASE_ALIGN: usize = 16;

/// A place for one unused mapping of one length.
#[verifier::external_body]
struct Drawer(AtomicPtr<u8>);

impl Drawer {
    uninterp spec fn len(self) -> int;

    #[verifier::external_body]
    const fn empty(Ghost(_len): Ghost<int>) -> (r: Self)
        ensures r.len() == _len,
    {
        Self(AtomicPtr::new(ptr::null_mut()))
    }

    /// Take the mapping out. The exchange gives it to one thread only.
    #[verifier::external_body]
    #[inline(always)]
    fn take(&self) -> (r: (*mut u8, Tracked<Option<Mapping>>))
        ensures r.0@.addr != 0 ==> r.1@ is Some && r.1@->0.whole(r.0, self.len()),
    {
        (self.0.swap(ptr::null_mut(), Ordering::Acquire), Tracked::assume_new())
    }

    /// Put a mapping in, unless there is one. Then it stays with the caller.
    #[verifier::external_body]
    #[inline(always)]
    fn put(&self, base: *mut u8, Tracked(mapping): Tracked<Mapping>) -> (r: Result<(), Tracked<Mapping>>)
        requires mapping.whole(base, self.len()),
        ensures r matches Err(m) ==> m@ == mapping,
    {
        match self.0.compare_exchange(ptr::null_mut(), base, Ordering::Release, Ordering::Relaxed) {
            Ok(_) => Ok(()),
            Err(_) => Err(Tracked(mapping)),
        }
    }
}

// Construct distinct atomic words without assuming a contract for the array.
const fn eight(Ghost(n): Ghost<int>) -> (r: [Drawer; 8])
    ensures forall|j: int| 0 <= j < 8 ==> (#[trigger] r[j]).len() == n,
{
    [Drawer::empty(Ghost(n)), Drawer::empty(Ghost(n)), Drawer::empty(Ghost(n)), Drawer::empty(Ghost(n)),
     Drawer::empty(Ghost(n)), Drawer::empty(Ghost(n)), Drawer::empty(Ghost(n)), Drawer::empty(Ghost(n))]
}

const fn row(Ghost(n): Ghost<int>) -> (r: [[Drawer; 8]; 8])
    ensures forall|j: int, k: int| 0 <= j < 8 && 0 <= k < 8 ==> (#[trigger] r[j][k]).len() == n,
{
    [eight(Ghost(n)), eight(Ghost(n)), eight(Ghost(n)), eight(Ghost(n)),
     eight(Ghost(n)), eight(Ghost(n)), eight(Ghost(n)), eight(Ghost(n))]
}

// Transpose the prefix so the starting positions lie a cache line apart.
exec static RECYCLED: [[[Drawer; 8]; 8]; 5]
    ensures forall|i: int, j: int, k: int| 0 <= i < 5 && 0 <= j < 8 && 0 <= k < 8 ==>
        (#[trigger] RECYCLED[i][j][k]).len() == recycle_extent(i),
{
    [row(Ghost(recycle_extent(0))), row(Ghost(recycle_extent(1))), row(Ghost(recycle_extent(2))),
     row(Ghost(recycle_extent(3))), row(Ghost(recycle_extent(4)))]
}

// A one-page aligned request can reuse the whole extent regardless of where
// the previous user pointer was aligned. Keep at most one such idle mapping.
exec static DIRECT_PAGE_CACHE: [Drawer; 1]
    ensures DIRECT_PAGE_CACHE[0].len() == DIRECT_PAGE as int,
{
    let drawer = Drawer::empty(Ghost(DIRECT_PAGE as int));
    [drawer]
}

/// A mapping of `len` bytes, or errno. It is zero unless `reuse` allows one that
/// was used before.
#[inline(always)]
fn obtain(len: usize, reuse: bool) -> (r: Result<(*mut u8, Tracked<Mapping>), c_int>)
    requires len > 0,
    ensures r matches Ok(m) ==> m.1@.whole(m.0, len as int) && (!reuse ==> m.1@.zero()),
{
    if reuse && !cfg!(velc_mmap_only) {
        if len == DIRECT_PAGE {
            let (base, Tracked(mapping)) = DIRECT_PAGE_CACHE[0].take();
            if base.addr() > 0 { return Ok((base, Tracked(mapping.tracked_unwrap()))); }
        } else if let Some(i) = super::pool_logic::recycle_slot(len) {
            let lane = (super::pool::task() % 8) as usize;
            let depth = super::pool_logic::recycle_depth(i);
            let mut step = 0usize;
            while step < depth
                invariant reuse, i < 5, lane < 8, 4 <= depth <= 64, recycle_extent(i as int) == len,
                decreases depth - step,
            {
                let j = super::pool_logic::recycle_index(lane, depth, step);
                let (base, Tracked(mapping)) = RECYCLED[i][j % 8][j / 8].take();
                if base.addr() != 0 { return Ok((base, Tracked(mapping.tracked_unwrap()))); }
                step += 1;
            }
        }
    }
    map(len)
}

/// What every way to allocate promises. The right to the block is the only one,
/// so no other block that is alive overlaps it.
pub(super) open spec fn allocated(r: (*mut u8, Tracked<Option<Block>>), size: usize, align: usize) -> bool {
    r.0@.addr != 0 ==> {
        &&& r.1@ is Some && r.1@->0.valid() && r.1@->0.at(r.0) && r.1@->0.size() == size
        &&& r.0@.addr % align == 0
    }
}

/// A new block, or null and errno.
pub(super) fn allocate(size: usize, align: usize, reuse: bool) -> (r: (*mut u8, Tracked<Option<Block>>))
    requires align % 16 == 0,
    ensures
        allocated(r, size, align),
        r.0@.addr != 0 && !reuse && r.1@->0.origin is Own ==>
            forall|i: int| 0 <= i < size ==> #[trigger] r.1@->0.byte(i) == Some(0u8),
{
    // This is statically implied by every requesting route, including the
    // verified common aligned classifier. Keep the no-panic ABI defense in
    // ordinary code even when codegen cannot carry its range information.
    if align < BASE_ALIGN {
        set_errno(EINVAL);
        return (ptr::null_mut(), Tracked(None));
    }
    if size >= MUSL_SIZE_LIMIT {
        set_errno(ENOMEM);
        return (ptr::null_mut(), Tracked(None));
    }
    // Skip the nine pool comparisons on the way to a direct mapping.
    if align == BASE_ALIGN && !cfg!(velc_mmap_only) && size <= 4096 {
        if let Some((data, block)) = super::pool::acquire(size) {
            let Tracked(block) = block;
            return (data, Tracked(Some(block)));
        }
    }
    let Some(needed) = super::plan::mapping_len(size, align) else {
        set_errno(ENOMEM);
        return (ptr::null_mut(), Tracked(None));
    };
    // Fill the gap between the two smallest drawers. If address space is
    // tight, retry the original extent before setting errno.
    let len = if reuse && align == BASE_ALIGN && !cfg!(velc_mmap_only) && 8192 < needed && needed < 20480 {
        20480
    } else { needed };
    let (len, result) = match obtain(len, reuse && (align == BASE_ALIGN || len == DIRECT_PAGE)) {
        Err(_) if len != needed => (needed, map(needed)),
        result => (len, result),
    };
    let (base, Tracked(mapping)) = match result {
        Ok(m) => m,
        Err(error) => {
            set_errno(error);
            return (ptr::null_mut(), Tracked(None));
        },
    };
    let Some(place) = super::plan::place(base.addr(), len, size, align) else {
        // The kernel boundary guarantees this for any valid successful mapping.
        // Do not leak the mapping if defensive address arithmetic rejects it.
        unmap(base, len, Tracked(mapping));
        set_errno(ENOMEM);
        return (ptr::null_mut(), Tracked(None));
    };
    proof { super::plan::multiple(base@.addr + place.data, align as int); }
    let tracked Mapping { bytes, extent } = mapping;
    let tracked (mut head, front, room) = carve(bytes, base@.addr as int, base@.addr + place.data, base@.addr + len);
    ptr_mut_write(base.with_addr(base.addr() + place.head) as *mut Header, Tracked(&mut head),
        Header { base, mapped_len: len, requested: size });
    (base.with_addr(base.addr() + place.data), Tracked(Some(Block { head, front, room, origin: Origin::Own { extent } })))
}

/// A block of zeros.
#[inline(always)]
#[allow(clippy::manual_is_multiple_of)]
fn allocate_zeroed(size: usize) -> (r: (*mut u8, Tracked<Option<Block>>))
    ensures
        allocated(r, size, 16),
        r.0@.addr != 0 ==> forall|i: int| 0 <= i < size ==> #[trigger] r.1@->0.byte(i) == Some(0u8),
{
    let (p, Tracked(block)) = allocate(size, BASE_ALIGN, false);
    if p.addr() == 0 { return (p, Tracked(None)); }
    let tracked mut block = block.tracked_unwrap();
    // Raw anonymous mappings are already zeroed. Recycled slots are not.
    if size > 0 && describe(p, Tracked(&block)).mapped_len % 4096 != 0 {
        zero(p, size, Tracked(&mut block.room));
    }
    (p, Tracked(Some(block)))
}

/// Keep the row dispatch (including its jump table) out of the replaceable free entry.
#[inline(never)]
#[allow(clippy::manual_is_multiple_of)]
pub(super) fn retire(p: *mut u8, Tracked(block): Tracked<Block>)
    requires block.valid(), block.at(p),
{
    let h = *describe(p, Tracked(&block));
    if h.mapped_len % 4096 != 0 {
        owner(h, Tracked(&block)).release(p, Tracked(block));
        return;
    }
    let tracked mut mapping = block.whole();
    if !cfg!(velc_mmap_only) {
        if h.mapped_len == DIRECT_PAGE {
            match DIRECT_PAGE_CACHE[0].put(h.base, Tracked(mapping)) {
                Ok(()) => { return; },
                Err(_rest) => { proof { mapping = _rest.get(); } },
            }
        } else if let Some(i) = super::pool_logic::recycle_publish(p.addr(), h.base.addr(), h.mapped_len) {
            let lane = (super::pool::task() % 8) as usize;
            let depth = super::pool_logic::recycle_depth(i);
            let mut step = 0usize;
            while step < depth
                invariant
                    i < 5, lane < 8, 4 <= depth <= 64, depth == super::pool_logic::recycle_limit(i as int),
                    recycle_extent(i as int) == h.mapped_len,
                    mapping.whole(h.base, h.mapped_len as int),
                decreases depth - step,
            {
                let j = super::pool_logic::recycle_index(lane, depth, step);
                assert(j < super::pool_logic::recycle_limit(i as int));
                match RECYCLED[i][j % 8][j / 8].put(h.base, Tracked(mapping)) {
                    Ok(()) => return,
                    Err(_rest) => { proof { mapping = _rest.get(); } },
                }
                step += 1;
            }
        }
    }
    unmap(h.base, h.mapped_len, Tracked(mapping));
}

#[allow(improper_ctypes_definitions)] // The last argument has no size.
#[verifier::assume_unsupported_attributes]
#[unsafe(export_name = "__velc_malloc")]
pub extern "C" fn malloc(size: usize, Tracked(given): Tracked<&mut Place>) -> (at: *mut u8)
    ensures at@.addr != 0 ==> owns(final(given).own, at, size as int) && at@.addr % 16 == 0,
{
    let (p, Tracked(block)) = allocate(size, BASE_ALIGN, true);
    proof {
        if p@.addr != 0 {
            given.own = Some(block.tracked_unwrap().give(p));
        }
    }
    p
}

/// The caller's permission before and after realloc.
#[allow(dead_code)] // The field is read only in proofs.
pub(super) tracked struct Live {
    pub(super) tracked block: Option<Block>,
}

impl Live {
    pub(super) open spec fn holds_resized_block(self, p: *mut u8, size: usize) -> bool {
        self.block is Some && self.block->0.valid() && self.block->0.at(p) && self.block->0.size() == size
    }
}

/// malloc, for a caller in C.
#[inline(always)]
fn block_for(size: usize, Tracked(live): Tracked<&mut Live>) -> (p: *mut u8)
    ensures
        p@.addr == 0 ==> *final(live) == *old(live),
        p@.addr != 0 ==> final(live).holds_resized_block(p, size),
{
    let tracked mut place = Place { own: None };
    let p = malloc(size, Tracked(&mut place));
    proof {
        if p@.addr != 0 { live.block = Some(Block::back(place.own.tracked_unwrap(), p)); }
    }
    p
}

/// calloc, of the product.
#[inline(always)]
fn zeros(size: usize) -> *mut u8 {
    let (p, Tracked(block)) = allocate_zeroed(size);
    hand_out(p, Tracked(block))
}

/// aligned_alloc. If malloc is another one the caller would pass this memory to
/// its free, so there is none.
#[inline(always)]
fn aligned_block(align: usize, size: usize, foreign: bool) -> *mut u8 {
    // Match musl 1.2.6's lenient extension for align=0 and size not a multiple.
    match super::plan::requested_alignment(align, size, MUSL_SIZE_LIMIT) {
        Ok(_) if foreign => {
            set_errno(ENOMEM);
            ptr::null_mut()
        },
        Ok(request) => {
            proof { super::plan::power_of_two(align); }
            let (p, Tracked(block)) = allocate(size, request, true);
            hand_out(p, Tracked(block))
        },
        Err(error) => {
            set_errno(error);
            ptr::null_mut()
        },
    }
}

/// The precondition is the promise of a caller in C: null, or a block that this
/// allocator handed out and that is given back only once.
///
/// # Safety
/// The same.
#[allow(improper_ctypes_definitions)] // The last argument has no size.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__velc_free"))]
pub unsafe extern "C" fn free(at: *mut u8, Tracked(own): Tracked<Option<Own>>)
    requires at@.addr != 0 ==> own is Some && owns(own, at, own->0.size()),
{
    if at.addr() != 0 { retire(at, Tracked(Block::back(own.tracked_unwrap(), at))); }
}

}

// Every public name is an alias, and a member of its own in the archive. So a program may supply its own
// allocator, or a part of one, although only `malloc` is weak. As in musl the derived entries then go through the public names again.
#[cfg(not(test))]
mod public {
    use super::c_void;
    unsafe extern "C" {
        pub fn malloc(size: usize) -> *mut c_void;
        pub fn realloc(p: *mut c_void, size: usize) -> *mut c_void;
        pub fn aligned_alloc(align: usize, size: usize) -> *mut c_void;
        pub fn memalign(align: usize, size: usize) -> *mut c_void;
    }
}
// Tests omit the assembly aliases but still need the C ABI without ghost arguments.
#[cfg(test)]
mod public {
    pub(super) use super::{aligned_alloc, memalign};
    pub(super) use crate::private::{malloc, realloc};
}
/// Whether another definition of `malloc` won over the weak alias. It must stay weak: only then the archive
/// keeps both of its names on one function.
#[inline(always)]
fn replaced() -> bool {
    // The compiler may assume that two names never share one address.
    core::hint::black_box(public::malloc as *const () as usize) != malloc as *const () as usize
}

defined! { malloc }
defined! { free }

#[cfg_attr(not(test), unsafe(export_name = "__velc_calloc"))]
pub unsafe extern "C" fn calloc(count: usize, size: usize) -> *mut c_void {
    match super::pool_logic::product(count, size) {
        Some(n) if replaced() => {
            // SAFETY: the replacement returns n writable bytes or null.
            unsafe {
                // A visible malloc followed by zeroing would be rewritten into a
                // call of calloc, that is of this function.
                let replacement: unsafe extern "C" fn(usize) -> *mut c_void =
                    core::hint::black_box(public::malloc);
                let p = replacement(n);
                if !p.is_null() {
                    p.cast::<u8>().write_bytes(0, n);
                }
                p
            }
        }
        Some(n) => zeros(n).cast(),
        None => {
            set_errno(ENOMEM);
            ptr::null_mut()
        }
    }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/reallocarray.rs"]
mod bounded;

#[cfg_attr(not(test), unsafe(export_name = "__velc_reallocarray"))]
pub unsafe extern "C" fn reallocarray(p: *mut c_void, count: usize, size: usize) -> *mut c_void {
    match super::pool_logic::product(count, size) {
        Some(n) => unsafe { public::realloc(p, n) },
        None => {
            set_errno(ENOMEM);
            ptr::null_mut()
        }
    }
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_aligned_alloc"))]
pub unsafe extern "C" fn aligned_alloc(align: usize, size: usize) -> *mut c_void {
    aligned_block(align, size, replaced()).cast()
}

// musl exposes distinct C symbols but uses the same aligned-allocation
// semantics, including zero alignment and non-multiple byte lengths.
#[cfg_attr(not(test), unsafe(export_name = "__velc_memalign"))]
#[unsafe(link_section = ".text.velc.memalign")]
pub unsafe extern "C" fn memalign(align: usize, size: usize) -> *mut c_void {
    unsafe { public::aligned_alloc(align, size) }
}
#[cfg_attr(not(test), unsafe(export_name = "__velc_valloc"))]
pub unsafe extern "C" fn valloc(size: usize) -> *mut c_void {
    // The page of the kernel (AT_PAGESZ) can be larger than 4096 bytes. The
    // allocator itself takes and returns whole mappings only, so it need not
    // know.
    unsafe { public::memalign(auxv::value(6).max(4096), size) }
}

#[cfg_attr(not(test), unsafe(export_name = "__velc_posix_memalign"))]
pub unsafe extern "C" fn posix_memalign(out: *mut *mut c_void, align: usize, size: usize) -> c_int {
    if align < size_of::<*mut c_void>() {
        return EINVAL;
    }
    let p = unsafe { public::aligned_alloc(align, size) };
    if p.is_null() {
        return errno();
    }
    unsafe { out.write(p) };
    0
}

verus! {

/// On failure the caller still owns the original block, including its contents.
#[allow(improper_ctypes_definitions)] // The last argument has no size.
#[verifier::assume_unsupported_attributes]
#[unsafe(export_name = "__velc_realloc")]
pub(super) unsafe extern "C" fn realloc(p: *mut u8, size: usize, Tracked(live): Tracked<&mut Live>) -> (r: *mut u8)
    requires super::block::returned(p, old(live).block),
    ensures
        r@.addr == 0 ==> *final(live) == *old(live),
        r@.addr != 0 ==> final(live).holds_resized_block(r, size),
        r@.addr != 0 && p@.addr != 0 ==> super::resize_tx::kept(old(live).block->0, final(live).block->0, size),
{
    if p.addr() == 0 { return block_for(size, Tracked(live)); }
    super::resize_tx::reallocate_live(p, size, Tracked(live))
}

#[allow(improper_ctypes_definitions)] // The last argument has no size.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__velc_malloc_usable_size"))]
pub(super) unsafe extern "C" fn malloc_usable_size(p: *mut u8, Tracked(block): Tracked<Option<&Block>>) -> (r: usize)
    requires p@.addr != 0 ==> block is Some && block->0.valid() && block->0.at(p),
    ensures r == if p@.addr == 0 { 0 } else { block->0.header().requested },
{
    super::usable::lookup(p, Tracked(block))
}

}
