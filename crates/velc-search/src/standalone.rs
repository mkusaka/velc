#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{arch::global_asm, ffi::c_void, mem::offset_of, ptr};
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_ref, ptr_mut_write, ptr_ref},
};
mod array;
use velc_base::errno;
use velc_base::heap;
mod table;
use array::{Cmp, Test};
use table::{Entry, Hdata};
verus! {
#[repr(C)]
pub struct Node {
    pub next: *mut Node,
    pub prev: *mut Node,
}
}
// A circular queue can have a single neighbour in both directions.
pub type Nodes = Map<*mut Node, PointsTo<Node>>;
const _: () = {
    assert!(size_of::<Tracked<&mut Nodes>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<Node>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<*mut Entry>>>() == 0);
    assert!(align_of::<Tracked<&mut PointsTo<*mut Entry>>>() == 1);
};
const _: () = assert!(
    size_of::<Entry>() == 16
        && align_of::<Entry>() == 8
        && size_of::<Hdata>() == 16
        && offset_of!(Hdata, tab) == 0
        && size_of::<Node>() == 16
);
global_asm!(
 ".weak hcreate_r",".set hcreate_r,{create}",
 ".weak hdestroy_r",".set hdestroy_r,{destroy}",
 ".weak hsearch_r",".set hsearch_r,{search}",
 create=sym create_r,destroy=sym destroy_r,search=sym search_r,
);
verus! {
fn index(h:usize,mask:usize)->(i:usize)
 ensures i==h&mask, i<=mask
{assert(h&mask<=mask) by(bit_vector);h&mask}
fn threshold(mask:usize)->(m:usize)
 ensures m as int==mask as int-(mask/4) as int,m<=mask
{mask-mask/4}
#[allow(clippy::manual_filter)]
fn checked_span(n:usize,width:usize)->(r:Option<usize>)
 ensures r.is_some()==(n as int * width as int<=isize::MAX as int),
 r.is_some() ==> r.unwrap() as int==n as int*width as int
{
 if let Some(bytes)=n.checked_mul(width) {
    if bytes<=isize::MAX as usize {Some(bytes)}else{None}
 }else{None}
}
fn slots(request:u64)->(n:u64)
 ensures 8<=n<=0x8000000000000000u64,
 n&(n-1) as u64==0,
 (request<=0x8000000000000000u64 ==> n>=request),
 (request>0x8000000000000000u64 ==> n==0x8000000000000000u64)
{
 let bound=if request>0x8000000000000000u64 {0x8000000000000000u64}else{request};
 let mut n=8u64;
 assert(8u64&7u64==0) by(bit_vector);
 while n<bound
 invariant 8<=n<=0x8000000000000000u64,
 n&(n-1) as u64==0, bound<=0x8000000000000000u64,
 decreases 0x8000000000000000u64-n
 {
   assert(n<=0x4000000000000000u64) by(bit_vector)
     requires n<0x8000000000000000u64, n>0, n&(n-1) as u64==0;
   let k=n*2;
   assert(k&(k-1) as u64==0) by(bit_vector)
     requires n>0, k as int==2*n as int, n&(n-1) as u64==0;
   n=k;
 }
 n
}
fn hash_step(h:usize,b:u8)->(n:usize)
 ensures n as int==(31*h as int+b as int)%(usize::MAX as int+1)
{
 let x=h as u128*31+b as u128;
 let modulus=usize::MAX as u128+1;
 let reduced=x%modulus;
 assert(reduced<modulus);
 reduced as usize
}
fn probe_step(h:usize,step:usize)->(n:usize)
 ensures n as int==if h as int+step as int<=usize::MAX as int {h as int+step as int}else{h as int+step as int-usize::MAX as int-1}
{
 if step<=usize::MAX-h {h+step}else{step-(usize::MAX-h)-1}
}
fn queue_plan(prev:bool,next:bool)->(r:(bool,bool))
 ensures r.0==prev,r.1==next
{(prev,next)}

/// # Safety
/// The object is aligned, not null, and may be written, and nobody else uses it meanwhile.
unsafe extern "C" fn create_r(request: usize, h: *mut Hdata) -> (r: i32)
    requires table::seated(h),
    ensures r == 0 || r == 1,
{
    // SAFETY: the contract.
    unsafe { table::make(request, h) }
}
/// # Safety
/// The object is from `create_r`, nobody else uses it, and nobody uses its entries again.
unsafe extern "C" fn destroy_r(h: *mut Hdata)
    requires table::seated(h),
{
    // SAFETY: the contract.
    unsafe { table::free(h) }
}
/// # Safety
/// The object is from `create_r`, and nobody else uses it meanwhile. The key is a string
/// that the program keeps as it is as long as the table has it. `out` may be written.
#[allow(improper_ctypes_definitions)] // The output permission is erased.
unsafe extern "C" fn search_r(
    item: Entry,
    action: i32,
    out: *mut *mut Entry,
    h: *mut Hdata,
    Tracked(cell): Tracked<&mut PointsTo<*mut Entry>>,
) -> (r: i32)
    requires table::seated(h), table::named(item), old(cell).ptr() == out,
    ensures final(cell).ptr() == out, final(cell).is_init(),
        r == if final(cell).value()@.addr == 0 { 0int } else { 1int },
{
    // SAFETY: the contract.
    let entry = unsafe { table::search(item, action != 0, h) };
    ptr_mut_write(out, Tracked(cell), entry);
    if entry.addr() == 0 { 0 } else { 1 }
}
}
static mut HTAB: Hdata = Hdata {
    tab: ptr::null_mut(),
    unused: [0; 2],
};
#[unsafe(no_mangle)]
/// # Safety
/// Caller serializes the non-reentrant global table family.
pub unsafe extern "C" fn hcreate(n: usize) -> i32 {
    unsafe { create_r(n, &raw mut HTAB) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller serializes the non-reentrant global table family.
pub unsafe extern "C" fn hdestroy() {
    unsafe { destroy_r(&raw mut HTAB) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller serializes the global table and keeps key alive while retained.
pub unsafe extern "C" fn hsearch(item: Entry, action: i32) -> *mut Entry {
    // SAFETY: the contract, and a static that only this family uses.
    unsafe { table::search(item, action != 0, &raw mut HTAB) }
}
#[unsafe(no_mangle)]
/// # Safety
/// The count is live, and `base` has so many elements, which are not at null unless they have
/// no bytes. `cmp` takes the key with each element and does not unwind.
pub unsafe extern "C" fn lfind(
    k: *const c_void,
    base: *const c_void,
    n: *mut usize,
    width: usize,
    cmp: Cmp,
) -> *mut c_void {
    // SAFETY: the contract.
    unsafe {
        array::find(
            base.cast_mut().cast(),
            n.read(),
            width,
            Test { key: k, cmp },
        )
        .cast()
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// As for `lfind`, there is room for one more element, which may be written, the key has
/// `width` bytes, and nobody else uses the array.
pub unsafe extern "C" fn lsearch(
    k: *const c_void,
    base: *mut c_void,
    n: *mut usize,
    width: usize,
    cmp: Cmp,
) -> *mut c_void {
    // SAFETY: the contract.
    unsafe {
        let count = n.read();
        let (at, more) = array::enter(base.cast(), count, width, Test { key: k, cmp });
        if more {
            n.write(count + 1);
        }
        at.cast()
    }
}
verus! {
#[inline(always)]
pub open spec fn live(nodes: Nodes, p: *mut Node) -> bool {
    nodes.dom().contains(p) && nodes[p].ptr() == p && nodes[p].is_init()
}

#[inline(always)]
pub open spec fn successor(nodes: Nodes, p: *mut Node) -> *mut Node {
    if p@.addr == 0 { ptr::null_mut() } else { nodes[p].value().next }
}

/// The only changes are prev.next and next.prev, even when prev == next.
#[inline(always)]
pub open spec fn splice(before: Nodes, after: Nodes, prev: *mut Node, next: *mut Node,
    forward: *mut Node, backward: *mut Node) -> bool {
    &&& after.dom() == before.dom()
    &&& prev@.addr != 0 ==> live(after, prev) && after[prev].value().next == forward
        && (prev != next ==> after[prev].value().prev == before[prev].value().prev)
    &&& next@.addr != 0 ==> live(after, next) && after[next].value().prev == backward
        && (next != prev ==> after[next].value().next == before[next].value().next)
    &&& forall|k: *mut Node| before.dom().contains(k) && (k != prev || prev@.addr == 0)
        && (k != next || next@.addr == 0) ==> #[trigger] after[k] == before[k]
}

/// A linear list has null endpoints; a circular list wraps at both ends.
#[inline(always)]
pub open spec fn neighbour(q: Seq<*mut Node>, i: int, ring: bool) -> *mut Node {
    if i < 0 { if ring { q[q.len()-1] } else { ptr::null_mut() } }
    else if i >= q.len() { if ring { q[0] } else { ptr::null_mut() } }
    else { q[i] }
}

#[inline(always)]
pub open spec fn in_order(nodes: Nodes, q: Seq<*mut Node>, ring: bool) -> bool {
    &&& q.no_duplicates()
    &&& forall|i: int| 0 <= i < q.len() ==> #[trigger] ordered_node(nodes, q, i, ring)
}

#[inline(always)]
pub open spec fn ordered_node(nodes: Nodes, q: Seq<*mut Node>, i: int, ring: bool) -> bool {
    &&& q[i]@.addr != 0 && live(nodes, q[i])
    &&& nodes[q[i]].value().prev == neighbour(q, i-1, ring)
    &&& nodes[q[i]].value().next == neighbour(q, i+1, ring)
}

#[inline(always)]
pub open spec fn insert_after(q: Seq<*mut Node>, k: int, item: *mut Node) -> Seq<*mut Node> {
    Seq::new(q.len()+1, |j: int| if j <= k { q[j] } else if j == k+1 { item } else { q[j-1] })
}

#[inline(always)]
pub open spec fn without(q: Seq<*mut Node>, k: int) -> Seq<*mut Node> {
    Seq::new((q.len()-1) as nat, |j: int| if j < k { q[j] } else { q[j+1] })
}

proof fn ordered_insertion(before: Nodes, after: Nodes, q: Seq<*mut Node>, k: int, ring: bool,
    item: *mut Node, cell: PointsTo<Node>)
    requires
        in_order(before, q, ring), 0 <= k < q.len(), !q.contains(item), item@.addr != 0,
        cell.ptr() == item, cell.is_init(), cell.value().prev == q[k],
        cell.value().next == neighbour(q, k+1, ring),
        splice(before, after, q[k], neighbour(q, k+1, ring), item, item),
    ensures in_order(after.insert(item, cell), insert_after(q, k, item), ring),
{
    let out = insert_after(q, k, item);
    let result = after.insert(item, cell);
    assert forall|a: int, b: int| 0 <= a < out.len() && 0 <= b < out.len() && a != b implies out[a] != out[b] by {
        if a == k+1 || b == k+1 {
            let j = if a == k+1 { b } else { a };
            assert(q.contains(out[j]));
        } else {
            let x = if a <= k { a } else { a-1 };
            let y = if b <= k { b } else { b-1 };
            assert(q[x] != q[y]);
        }
    }
    assert forall|j: int| 0 <= j < out.len() implies #[trigger] ordered_node(result, out, j, ring) by {
        if j != k+1 {
            let i = if j <= k { j } else { j-1 };
            let n = q.len() as int;
            let next = neighbour(q, k+1, ring);
            assert(ordered_node(before, q, i, ring));
            assert(out[j] == q[i] && q.contains(q[i]));
            assert(q[i] == q[k] <==> i == k);
            assert(q[i] == next <==> (i == k+1 || ring && k == n-1 && i == 0)) by {
                if k+1 < n { assert(q[i] == q[k+1] <==> i == k+1); }
                else if ring { assert(q[i] == q[0] <==> i == 0); }
            }
            if q[i] != q[k] && q[i] != next { assert(after[q[i]] == before[q[i]]); }
        }
    }
    assert(out.no_duplicates());
}

proof fn ordered_removal(before: Nodes, after: Nodes, q: Seq<*mut Node>, k: int, ring: bool)
    requires in_order(before, q, ring), 0 <= k < q.len(),
        splice(before, after, neighbour(q, k-1, ring), neighbour(q, k+1, ring),
            neighbour(q, k+1, ring), neighbour(q, k-1, ring)),
    ensures in_order(after, without(q, k), ring),
{
    let out = without(q, k);
    assert forall|a: int, b: int| 0 <= a < out.len() && 0 <= b < out.len() && a != b implies out[a] != out[b] by {
        assert(q[if a < k { a } else { a+1 }] != q[if b < k { b } else { b+1 }]);
    }
    assert forall|j: int| 0 <= j < out.len() implies #[trigger] ordered_node(after, out, j, ring) by {
        let i = if j < k { j } else { j+1 };
        let n = q.len() as int;
        let prev = neighbour(q, k-1, ring);
        let next = neighbour(q, k+1, ring);
        assert(ordered_node(before, q, i, ring));
        assert(q[i] == prev <==> (i == k-1 || ring && k == 0 && i == n-1)) by {
            if k > 0 { assert(q[i] == q[k-1] <==> i == k-1); }
            else if ring { assert(q[i] == q[n-1] <==> i == n-1); }
        }
        assert(q[i] == next <==> (i == k+1 || ring && k == n-1 && i == 0)) by {
            if k+1 < n { assert(q[i] == q[k+1] <==> i == k+1); }
            else if ring { assert(q[i] == q[0] <==> i == 0); }
        }
        if q[i] != prev && q[i] != next { assert(after[q[i]] == before[q[i]]); }
    }
    assert(out.no_duplicates());
}

/// # Safety
/// The caller lends a fresh writable item and the live neighbours, if present.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn insque(item: *mut Node, p: *mut Node,
    Tracked(slot): Tracked<&mut PointsTo<Node>>, Tracked(nodes): Tracked<&mut Nodes>,
)
    requires old(slot).ptr() == item, p@.addr != 0 ==> live(*old(nodes), p),
        successor(*old(nodes), p)@.addr != 0 ==> live(*old(nodes), successor(*old(nodes), p)),
    ensures final(slot).ptr() == item, final(slot).is_init(), final(slot).value().prev == p,
        final(slot).value().next == successor(*old(nodes), p),
        splice(*old(nodes), *final(nodes), p, successor(*old(nodes), p), item, item),
        forall|q: Seq<*mut Node>, k: int, ring: bool|
            in_order(*old(nodes), q, ring) && 0 <= k < q.len() && q[k] == p && !q.contains(item) ==>
            #[trigger] in_order(final(nodes).insert(item, *final(slot)), insert_after(q, k, item), ring),
{
    let next = if p.addr() == 0 {
        ptr::null_mut()
    } else {
        ptr_ref(p, Tracked(nodes.tracked_borrow(p))).next
    };
    let (prev_present, next_present) = queue_plan(p.addr() != 0, next.addr() != 0);
    ptr_mut_write(item, Tracked(slot), Node { next, prev: p });
    if prev_present {
        ptr_mut_ref(p, Tracked(nodes.tracked_borrow_mut(p))).next = item;
    }
    if next_present {
        ptr_mut_ref(next, Tracked(nodes.tracked_borrow_mut(next))).prev = item;
    }
    proof {
        assert(nodes.dom() =~= old(nodes).dom());
        slot.is_nonnull();
        assert forall|q: Seq<*mut Node>, k: int, ring: bool|
            in_order(*old(nodes), q, ring) && 0 <= k < q.len() && q[k] == p && !q.contains(item) implies
            #[trigger] in_order(nodes.insert(item, *slot), insert_after(q, k, item), ring) by {
            assert(ordered_node(*old(nodes), q, k, ring));
            ordered_insertion(*old(nodes), *nodes, q, k, ring, item, *slot);
        }
    }
}

/// # Safety
/// The caller lends the live item and each non-null neighbour for the splice.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn remque(item: *mut Node, Tracked(nodes): Tracked<&mut Nodes>)
    requires live(*old(nodes), item), {
        let n = old(nodes)[item].value();
        &&& n.prev@.addr != 0 ==> live(*old(nodes), n.prev)
        &&& n.next@.addr != 0 ==> live(*old(nodes), n.next)
    },
    ensures ({
        let n = old(nodes)[item].value();
        splice(*old(nodes), *final(nodes), n.prev, n.next, n.next, n.prev)
    }),
        forall|q: Seq<*mut Node>, k: int, ring: bool|
            in_order(*old(nodes), q, ring) && 0 <= k < q.len() && q[k] == item ==>
            #[trigger] in_order(*final(nodes), without(q, k), ring),
{
    let n = ptr_ref(item, Tracked(nodes.tracked_borrow(item)));
    let (prev, next) = (n.prev, n.next);
    let (prev_present, next_present) = queue_plan(prev.addr() != 0, next.addr() != 0);
    if next_present {
        ptr_mut_ref(next, Tracked(nodes.tracked_borrow_mut(next))).prev = prev;
    }
    if prev_present {
        ptr_mut_ref(prev, Tracked(nodes.tracked_borrow_mut(prev))).next = next;
    }
    proof {
        assert(nodes.dom() =~= old(nodes).dom());
        assert forall|q: Seq<*mut Node>, k: int, ring: bool|
            in_order(*old(nodes), q, ring) && 0 <= k < q.len() && q[k] == item implies
            #[trigger] in_order(*nodes, without(q, k), ring) by {
            assert(ordered_node(*old(nodes), q, k, ring));
            ordered_removal(*old(nodes), *nodes, q, k, ring);
        }
    }
}
}

#[cfg(kani)]
#[path = "../../../verification/bounded/search.rs"]
mod bounded;
