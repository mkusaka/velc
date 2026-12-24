//! Transactional proof of the executable realloc control path.
//! The validity/provenance of raw C views and the reviewed
//! runtime adapters are the trusted boundary. No Rust references to the
//! original header survive calls into the allocator.
use super::allocator::{self, ENOMEM};
use core::ptr;
use vstd::prelude::*;

verus! {
pub(super) const MUSL_SIZE_LIMIT: usize = usize::MAX / 2 - 4096;

pub(super) open spec fn is_null(p: *mut u8) -> bool { p@.addr == 0 }

#[inline(always)]
fn test_null(p: *mut u8) -> (r: bool)
    ensures r == is_null(p)
{ p as usize == 0 }

#[inline(always)]
fn null() -> (r: *mut u8)
    ensures is_null(r)
{ ptr::null_mut() }

#[derive(Clone,Copy)]
struct Existing {
    base:*mut u8, mapped:usize, offset:usize,
    meta: *mut usize,
    requested: usize,
    capacity: usize,
}

#[allow(dead_code)] // Runtime-erased permission schema.
tracked struct Block {
    ptr: *mut u8,
    size: usize,
    live: bool,
    // None denotes an uninitialized byte; realloc's raw copy preserves it.
    bytes: Seq<Option<u8>>,
}

// Two ranges may be adjacent, but cannot overlap in virtual address space.
spec fn disjoint(a: Block, b: Block) -> bool {
    a.ptr@.addr as int + a.size as int <= b.ptr@.addr as int
    || b.ptr@.addr as int + b.size as int <= a.ptr@.addr as int
}

#[verifier::external_body]
#[inline]
unsafe fn open(p: *mut u8) -> (r: (Existing, Tracked<Block>))
    requires !is_null(p)
    ensures r.1@.ptr == p, r.1@.live,
        r.1@.size == r.0.requested, r.1@.bytes.len() == r.0.requested,
        r.0.requested <= r.0.capacity,
{
    let meta = unsafe { allocator::header(p.cast()) };
    let h = unsafe { &*meta };
    let capacity = if h.mapped_len == 0 {
        unsafe { (*h.base.cast::<super::pool::Class>()).capacity }
    } else {
        super::pool_logic::remaining(h.base.addr(), p.addr(), h.mapped_len)
    };
    (Existing {base:h.base, mapped:h.mapped_len, offset:p.addr().wrapping_sub(h.base.addr()), meta: unsafe { core::ptr::addr_of_mut!((*meta).requested) }, requested:h.requested, capacity}, Tracked::assume_new())
}

#[verifier::external_body]
#[inline]
fn reject_with_enomem() {
    allocator::set_errno(ENOMEM)
}

#[verifier::external_body]
#[inline]
unsafe fn keep_in_place(
    existing: Existing, size: usize, Tracked(original): Tracked<&mut Block>
)
    requires old(original).live, old(original).size == existing.requested,
        old(original).bytes.len() == existing.requested,
        size <= existing.capacity
    ensures final(original).live, final(original).ptr == old(original).ptr,
        final(original).size == size, final(original).bytes.len() == size,
        forall |i: int| 0 <= i < size && i < existing.requested ==>
            #[trigger] final(original).bytes[i] == old(original).bytes[i],
{
    unsafe { existing.meta.write(size) };
}

#[verifier::external_body]
#[inline]
unsafe fn reserve(
    size: usize, Tracked(original): Tracked<&Block>
) -> (r: (*mut u8, Tracked<Block>))
    requires original.live
    ensures r.1@.ptr == r.0, r.1@.live == !is_null(r.0),
        r.1@.size == size, r.1@.bytes.len() == size,
        !is_null(r.0) ==> r.1@.ptr != original.ptr && disjoint(*original, r.1@),
{
    (unsafe { allocator::malloc(size).cast() }, Tracked::assume_new())
}

#[verifier::external_body]
#[inline]
unsafe fn copy_prefix(
    p: *mut u8, next: *mut u8, n: usize,
    Tracked(original): Tracked<&Block>, Tracked(new): Tracked<&mut Block>,
)
    requires original.live, old(new).live, original.ptr == p, old(new).ptr == next,
        p != next, disjoint(*original, *old(new)), n <= original.size, n <= old(new).size,
        original.bytes.len() == original.size, old(new).bytes.len() == old(new).size
    ensures final(new).ptr == next, final(new).live,
        final(new).size == old(new).size, final(new).bytes.len() == old(new).size,
        forall |i: int| 0 <= i < n ==> #[trigger] final(new).bytes[i] == original.bytes[i],
{
    unsafe { ptr::copy_nonoverlapping(p, next, n) };
}

#[verifier::external_body]
#[inline]
unsafe fn retire(p: *mut u8, Tracked(original): Tracked<&mut Block>)
    requires old(original).live, old(original).ptr == p
    ensures !final(original).live, final(original).ptr == p,
        final(original).size == old(original).size, final(original).bytes == old(original).bytes
{
    unsafe { allocator::free(p.cast()) };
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

// Physical boundary: Linux mremap(MAYMOVE) either leaves the existing VMA
// alone on error, or retains the old bytes at the new/same base. Repair the
// internal base and extent, but do NOT publish the new user size here.
#[verifier::external_body]
#[inline]
unsafe fn expand_mapping(p:*mut u8,e:Existing,len:usize,Tracked(orig):Tracked<&mut Block>)
 ->(r:(*mut u8,Existing,Tracked<Option<Block>>))
 requires old(orig).live,old(orig).ptr==p,!is_null(p),old(orig).size==e.requested,
          old(orig).bytes.len()==e.requested,e.offset==32,e.mapped>=65536,e.mapped%4096==0,len%4096==0,len>e.mapped
 ensures r.0@.addr==p@.addr ==> r.0==p,
         is_null(r.0) ==> *final(orig)==*old(orig) && r.2@.is_none(),
         r.0==p ==> *final(orig)==*old(orig) && r.2@.is_none(),
         !is_null(r.0) ==> r.1.requested==e.requested && r.1.capacity as int+32==len,
         !is_null(r.0) && r.0!=p ==> !final(orig).live && r.2@.is_some() &&
             r.2@.unwrap().live && r.2@.unwrap().ptr==r.0 &&
             r.2@.unwrap().size==old(orig).size && r.2@.unwrap().bytes==old(orig).bytes
{
 let ret:usize;
 unsafe{#[cfg(target_arch = "x86_64")] core::arch::asm!("syscall",inlateout("rax")25usize=>ret,in("rdi")e.base,in("rsi")e.mapped,
    in("rdx")len,in("r10")1usize,in("r8")0usize,lateout("rcx")_,lateout("r11")_,options(nostack)); #[cfg(target_arch = "aarch64")] { ret = crate::arch::syscall(crate::arch::Word::word(25usize), crate::arch::Word::word(e.base), crate::arch::Word::word(e.mapped), crate::arch::Word::word(len), crate::arch::Word::word(1usize), crate::arch::Word::word(0usize), 0) as _; }}
 if ret>=usize::MAX-4094{return (ptr::null_mut(),e,Tracked::assume_new());}
 let base=ptr::with_exposed_provenance_mut::<u8>(ret);
 let next=if base.addr()==e.base.addr(){p}else{unsafe{base.add(32)}};let h=unsafe{allocator::header(next.cast())};
 unsafe{core::ptr::addr_of_mut!((*h).base).write(base);core::ptr::addr_of_mut!((*h).mapped_len).write(len);}
 (next,Existing{base,mapped:len,offset:32,meta:unsafe{core::ptr::addr_of_mut!((*h).requested)},requested:e.requested,capacity:len-32},Tracked::assume_new())
}

#[allow(clippy::ptr_eq)] // Compare addresses first; pointer/provenance equality follows from the mapping contract.
unsafe fn execute(
    p: *mut u8, existing: Existing, size: usize,
    Tracked(original): Tracked<&mut Block>,
) -> (r: (*mut u8, Tracked<Option<Block>>))
    requires old(original).live, old(original).ptr == p, !is_null(p),
        old(original).size == existing.requested, old(original).bytes.len() == existing.requested
    ensures
        // Any failure leaves the original allocation live with metadata and bytes unchanged.
        is_null(r.0) ==> *final(original) == *old(original) && r.1@.is_none(),
        // Same-pointer result retains ownership and updates nominal size.
        r.0 == p ==> final(original).live && final(original).ptr == p
            && final(original).size == size && final(original).bytes.len() == size
            && r.1@.is_none()
            && (forall |i: int| 0 <= i < size && i < existing.requested ==>
                #[trigger] final(original).bytes[i] == old(original).bytes[i]),
        // The retired original's prefix is in the distinct live replacement.
        !is_null(r.0) && r.0 != p ==> !final(original).live && r.1@.is_some()
            && r.1@.unwrap().ptr == r.0 && r.1@.unwrap().live
            && r.1@.unwrap().size == size && r.1@.unwrap().bytes.len() == size
            && (forall |i: int| 0 <= i < size && i < existing.requested ==>
                #[trigger] r.1@.unwrap().bytes[i] == old(original).bytes[i]),
{
    if size >= MUSL_SIZE_LIMIT {
        reject_with_enomem();
        return (null(), Tracked(None));
    }
    let needed = if size == 0 { 1 } else { size };
    if needed <= existing.capacity {
        unsafe { keep_in_place(existing, size, Tracked(original)) };
        return (p, Tracked(None));
    }
    let extent=if cfg!(velc_mmap_only){None}else{grown_extent(existing.mapped,existing.offset,size)};
    if let Some(len)=extent{
        let (next,loc,Tracked(replacement))=unsafe{expand_mapping(p,existing,len,Tracked(original))};
        if !test_null(next){
            if next as usize==p as usize{
                unsafe{keep_in_place(loc,size,Tracked(original))};
                return (p,Tracked(None));
            }
            let tracked mut new=replacement.tracked_unwrap();
            unsafe{keep_in_place(loc,size,Tracked(&mut new))};
            return (next,Tracked(Some(new)));
        }
    }
    let (next, Tracked(mut replacement)) = unsafe { reserve(size, Tracked(&*original)) };
    if test_null(next) {
        return (next, Tracked(None));
    }
    let n = super::pool_logic::resize_size(existing.requested, size);
    unsafe { copy_prefix(p, next, n, Tracked(&*original), Tracked(&mut replacement)) };
    unsafe { retire(p, Tracked(original)) };
    (next, Tracked(Some(replacement)))
}

// The C ABI wrapper checks null before invoking this valid-live boundary.
pub(super) unsafe fn reallocate_live(p: *mut u8, size: usize) -> *mut u8
    requires !is_null(p)
{
    let (existing, Tracked(mut permission)) = unsafe { open(p) };
    let (next, _) = unsafe { execute(p, existing, size, Tracked(&mut permission)) };
    next
}

}
