//! realloc. A failure leaves the block and its bytes as they are, and a block
//! that moves has its bytes before the old one goes.
#[cfg(verus_keep_ghost)]
use super::allocator::allocated;
use super::allocator::{BASE_ALIGN, ENOMEM, allocate, retire};
use super::block::{Block, describe, header_of, owner, remap};
#[cfg(verus_keep_ghost)]
use super::block::{Origin, carve};
use super::errno::set_errno;
#[cfg(verus_keep_ghost)]
use super::memory::Mapping;
use super::memory::{Header, copy};
use core::ptr;
use vstd::prelude::*;
use vstd::raw_ptr::{ptr_mut_ref, ptr_mut_write};

verus! {

broadcast use vstd::raw_ptr::group_raw_ptr_axioms;

pub(super) const MUSL_SIZE_LIMIT: usize = usize::MAX / 2 - 4096;

/// How much of a block there is for the program.
#[inline]
fn capacity(p: *mut u8, h: Header, Tracked(block): Tracked<&Block>) -> (r: usize)
    requires block.valid(), block.at(p), h == block.header(),
    ensures r == block.capacity(), h.mapped_len == 0 <==> block.origin is Slot,
{
    if h.mapped_len == 0 {
        owner(h, Tracked(block)).room()
    } else {
        super::pool_logic::remaining(h.base.addr(), p.addr(), h.mapped_len)
    }
}

/// Change the length that the program asked for.
#[inline]
fn keep_in_place(p: *mut u8, size: usize, Tracked(block): Tracked<&mut Block>)
    requires old(block).valid(), old(block).at(p), size <= old(block).capacity(),
    ensures
        final(block).valid(), final(block).at(p), final(block).size() == size,
        forall|i: int| #[trigger] final(block).byte(i) == old(block).byte(i),
{
    let h = header_of(p, Tracked(&*block));
    ptr_mut_ref(h, Tracked(&mut block.head)).requested = size;
}

// Grow only direct, page-aligned mappings with the ordinary fixed payload
// offset. A moved page therefore preserves both the 16-byte base alignment
// and any 32-byte alignment implied by this offset. Other alignments use
// the existing allocate-copy-retire transaction.
#[inline(always)]
#[allow(clippy::manual_is_multiple_of)]
fn grown_extent(old:usize,off:usize,size:usize)->(r:Option<usize>)
 ensures r.is_some() <==> old>=65536 && old%4096==0 && off==32 && size as int+32>old && size as int+32+4095<=usize::MAX,
         r.is_some() ==> r.unwrap()%4096==0 && r.unwrap()>old &&
               size as int+32<=r.unwrap()<=size as int+32+4095
{
 if old<65536||old%4096!=0||off!=32||size>usize::MAX-4127||size<=old-32{return None;}
 let sum=size+4127;let n=(sum/4096)*4096;assert(n as int==sum as int-(sum as int%4096));Some(n)
}

/// What a new length keeps of a block.
pub(super) open spec fn kept(old: Block, new: Block, size: usize) -> bool {
    forall|i: int| 0 <= i < size && i < old.size() ==> #[trigger] new.byte(i) == old.byte(i)
}

/// Let the kernel grow the mapping of a block.
#[inline]
fn grow(h: Header, len: usize, size: usize, Tracked(block): Tracked<Block>) -> (r: Result<(*mut u8, Tracked<Block>), Tracked<Block>>)
    requires
        block.valid(), h == block.header(), h.mapped_len != 0, block.start() == h.base@.addr + 32,
        len > h.mapped_len, len % 4096 == 0, size + 32 <= len,
    ensures
        r matches Err(b) ==> b@ == block,
        r matches Ok(new) ==> new.1@.valid() && new.1@.at(new.0) && new.1@.size() == size && kept(block, new.1@, size),
{
    match remap(h.base, h.mapped_len, len, Tracked(block)) {
        Err(block) => Err(block),
        Ok((base, mapping)) => {
            let Tracked(mapping) = mapping;
            let tracked Mapping { bytes, extent } = mapping;
            let tracked (mut head, front, room) = carve(bytes, base@.addr as int, base@.addr + 32, base@.addr + len);
            ptr_mut_write(base.with_addr(base.addr() + 8) as *mut Header, Tracked(&mut head),
                Header { base, mapped_len: len, requested: size });
            let tracked new = Block { head, front, room, origin: Origin::Own { extent } };
            Ok((base.with_addr(base.addr() + 32), Tracked(new)))
        },
    }
}

/// `retire`, but not in the middle of realloc, whose registers it would take.
#[inline(never)]
fn retire_moved(p: *mut u8, Tracked(block): Tracked<Block>)
    requires block.valid(), block.at(p),
{
    retire(p, Tracked(block));
}

/// Another length for a block, at the same or another place.
fn execute(p: *mut u8, size: usize, Tracked(block): Tracked<Block>) -> (r: (*mut u8, Tracked<Block>))
    requires block.valid(), block.at(p),
    ensures
        // Any failure leaves the block with its header and bytes.
        r.0@.addr == 0 ==> r.1@ == block,
        r.0@.addr != 0 ==> r.1@.valid() && r.1@.at(r.0) && r.1@.size() == size && kept(block, r.1@, size),
{
    let h = *describe(p, Tracked(&block));
    let room = capacity(p, h, Tracked(&block));
    if size >= MUSL_SIZE_LIMIT {
        set_errno(ENOMEM);
        return (ptr::null_mut(), Tracked(block));
    }
    let needed = if size == 0 { 1 } else { size };
    let tracked mut block = block;
    if needed <= room {
        keep_in_place(p, size, Tracked(&mut block));
        return (p, Tracked(block));
    }
    let extent = if cfg!(velc_mmap_only) { None } else { grown_extent(h.mapped_len, p.addr().wrapping_sub(h.base.addr()), size) };
    if let Some(len) = extent {
        match grow(h, len, size, Tracked(block)) {
            Ok(new) => return new,
            Err(_rest) => { proof { block = _rest.get(); } },
        }
    }
    let (next, Tracked(new)) = allocate(size, BASE_ALIGN, true);
    if next.addr() == 0 { return (next, Tracked(block)); }
    let tracked mut new = new.tracked_unwrap();
    let n = super::pool_logic::resize_size(h.requested, size);
    copy(p, next, n, Tracked(&block.room), Tracked(&mut new.room));
    retire_moved(p, Tracked(block));
    (next, Tracked(new))
}

/// realloc of a block. If the result is null the caller keeps the block.
pub(super) fn reallocate_live(p: *mut u8, size: usize, Tracked(block): Tracked<&mut Option<Block>>) -> (r: *mut u8)
    requires *old(block) is Some, old(block)->0.valid(), old(block)->0.at(p),
    ensures
        r@.addr == 0 ==> *final(block) == *old(block),
        r@.addr != 0 ==> *final(block) is Some && final(block)->0.valid()
            && final(block)->0.at(r) && final(block)->0.size() == size && kept(old(block)->0, final(block)->0, size),
{
    let (next, Tracked(new)) = execute(p, size, Tracked(block.tracked_take()));
    proof { *block = Some(new); }
    next
}

}
