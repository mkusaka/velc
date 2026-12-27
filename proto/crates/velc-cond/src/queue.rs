//! The list of the threads that wait on a condition, first come first served.
//!
//! The ghost `Queue` owns every link and both ends, and `order` has the nodes
//! from the first to the last. So the proof holds for any number of waiters;
//! it needs the gate of the condition only for the promise of the caller that
//! nobody else uses the list during a call.
use core::cell::UnsafeCell;
use core::sync::atomic::AtomicU32;
use vstd::prelude::*;
use vstd::raw_ptr::{PointsTo, ptr_mut_write, ptr_ref};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Queue;

verus! {

pub struct Links {
    pub prev: *mut Links,
    pub next: *mut Links,
    /// Where a thread that gave up has to count itself out, if a signal took its
    /// node out of the list, or null.
    pub left: *mut AtomicU32,
}

pub type Edge = *mut *mut Links;

/// One end of the list, in the memory of a condition. Only who has the right to its
/// content (`Queue`) uses it.
#[verifier::external_body]
#[repr(transparent)]
pub struct Root(UnsafeCell<*mut Links>);

impl Root {
    #[inline(always)]
    pub uninterp spec fn place(self) -> Edge;
}

#[cfg(verus_keep_ghost)]
pub tracked struct Queue {
    pub ghost order: Seq<*mut Links>,
    pub tracked nodes: Map<*mut Links, PointsTo<Links>>,
    pub tracked head: PointsTo<*mut Links>,
    pub tracked tail: PointsTo<*mut Links>,
}

/// The node at a place, or null outside of the list.
#[inline(always)]
pub open spec fn at(order: Seq<*mut Links>, i: int) -> *mut Links {
    if 0 <= i < order.len() { order[i] } else { core::ptr::null_mut() }
}

/// `p` owns the node at place `i`, whose links go to its neighbours.
#[inline(always)]
pub open spec fn linked(p: PointsTo<Links>, order: Seq<*mut Links>, i: int) -> bool {
    &&& p.ptr() == order[i] && order[i]@.addr != 0 && p.is_init()
    &&& p.value().prev == at(order, i - 1) && p.value().next == at(order, i + 1)
    &&& p.value().left == core::ptr::null_mut::<AtomicU32>()
}

#[inline(always)]
pub open spec fn chain(nodes: Map<*mut Links, PointsTo<Links>>, order: Seq<*mut Links>) -> bool {
    &&& order.no_duplicates()
    &&& forall|i: int| 0 <= i < order.len() ==>
        #[trigger] nodes.dom().contains(order[i]) && linked(nodes[order[i]], order, i)
}

#[cfg(verus_keep_ghost)]
impl Queue {
    #[inline(always)]
    pub open spec fn wf(self, head: Edge, tail: Edge) -> bool {
        &&& self.head.ptr() == head && self.head.is_init()
        &&& self.tail.ptr() == tail && self.tail.is_init()
        &&& self.head.value() == at(self.order, 0)
        &&& self.tail.value() == at(self.order, self.order.len() - 1)
        &&& chain(self.nodes, self.order)
    }

    /// A node that somebody else owns is not in the list.
    #[inline(always)]
    pub proof fn fresh(tracked &self, tracked own: &mut PointsTo<Links>)
        requires chain(self.nodes, self.order),
        ensures !self.order.contains(old(own).ptr()), *final(own) == *old(own),
    {
        if self.order.contains(own.ptr()) {
            let i = choose|i: int| 0 <= i < self.order.len() && self.order[i] == own.ptr();
            assert(self.nodes.dom().contains(self.order[i]));
            own.is_disjoint(self.nodes.tracked_borrow(self.order[i]));
            assert(size_of::<Links>() == 24);
        }
    }
}

global layout Links is size == 24, align == 8;

/// Two rights are never for the same node.
#[inline(always)]
pub proof fn apart(tracked a: &mut PointsTo<Links>, tracked b: &PointsTo<Links>)
    ensures old(a).ptr() != b.ptr(), *final(a) == *old(a),
{
    assert(size_of::<Links>() == 24);
    a.is_disjoint(b);
}

/// Changes one link of a node that the list owns.
#[inline(always)]
unsafe fn set_next(node: *mut Links, next: *mut Links, Tracked(p): Tracked<&mut PointsTo<Links>>)
    requires old(p).ptr() == node, old(p).is_init(),
    ensures final(p).ptr() == node, final(p).is_init(), final(p).value() == (Links { next, ..old(p).value() }),
{
    let old = ptr_ref(node, Tracked(&*p));
    let (prev, left) = (old.prev, old.left);
    ptr_mut_write(node, Tracked(p), Links { prev, next, left });
}

#[inline(always)]
unsafe fn set_prev(node: *mut Links, prev: *mut Links, Tracked(p): Tracked<&mut PointsTo<Links>>)
    requires old(p).ptr() == node, old(p).is_init(),
    ensures final(p).ptr() == node, final(p).is_init(), final(p).value() == (Links { prev, ..old(p).value() }),
{
    let old = ptr_ref(node, Tracked(&*p));
    let (next, left) = (old.next, old.left);
    ptr_mut_write(node, Tracked(p), Links { prev, next, left });
}

/// Puts a node behind the last one.
pub unsafe fn enqueue(head: Edge, tail: Edge, node: *mut Links,
    Tracked(q): Tracked<&mut Queue>, Tracked(own): Tracked<PointsTo<Links>>)
    requires old(q).wf(head, tail), own.ptr() == node,
    ensures final(q).wf(head, tail), final(q).order == old(q).order.push(node),
{
    broadcast use vstd::raw_ptr::axiom_ptr_mut_from_data;
    let tracked mut own = own;
    let ghost old_order = q.order;
    let ghost n = old_order.len() as int;
    proof { q.fresh(&mut own); own.is_nonnull(); }
    let last = *ptr_ref(tail, Tracked(&q.tail));
    ptr_mut_write(node, Tracked(&mut own), Links { prev: last, next: core::ptr::null_mut(), left: core::ptr::null_mut() });
    if last as usize == 0 {
        proof { if n > 0 { assert(q.nodes.dom().contains(old_order[n - 1])); } }
        ptr_mut_write(head, Tracked(&mut q.head), node);
    } else {
        proof { assert(q.nodes.dom().contains(old_order[n - 1])); }
        let tracked mut p = q.nodes.tracked_remove(last);
        unsafe { set_next(last, node, Tracked(&mut p)) };
        proof { q.nodes.tracked_insert(last, p); }
    }
    ptr_mut_write(tail, Tracked(&mut q.tail), node);
    proof {
        q.nodes.tracked_insert(node, own);
        q.order = old_order.push(node);
        assert forall|i: int| 0 <= i < q.order.len() implies
            #[trigger] q.nodes.dom().contains(q.order[i]) && linked(q.nodes[q.order[i]], q.order, i) by {
            if i < n {
                assert(old_order.contains(old_order[i]));
                assert(old(q).nodes.dom().contains(old_order[i]));
            }
        }
    }
}

/// Takes a node out of the list, wherever it is. Its owner gets it back.
pub unsafe fn unlink(head: Edge, tail: Edge, node: *mut Links, Tracked(q): Tracked<&mut Queue>, Ghost(k): Ghost<int>)
    -> (own: Tracked<PointsTo<Links>>)
    requires old(q).wf(head, tail), 0 <= k < old(q).order.len(), old(q).order[k] == node,
    ensures final(q).wf(head, tail), final(q).order == old(q).order.remove(k), own@.ptr() == node,
        own@.is_init(), own@.value().next == at(old(q).order, k + 1),
{
    broadcast use vstd::raw_ptr::axiom_ptr_mut_from_data;
    let ghost old_order = q.order;
    let ghost n = old_order.len() as int;
    proof {
        assert(q.nodes.dom().contains(old_order[k]));
        if k > 0 { assert(q.nodes.dom().contains(old_order[k - 1])); }
        if k + 1 < n { assert(q.nodes.dom().contains(old_order[k + 1])); }
    }
    let tracked own = q.nodes.tracked_remove(node);
    let prev = ptr_ref(node, Tracked(&own)).prev;
    let next = ptr_ref(node, Tracked(&own)).next;
    if prev as usize == 0 {
        ptr_mut_write(head, Tracked(&mut q.head), next);
    } else {
        let tracked mut p = q.nodes.tracked_remove(prev);
        unsafe { set_next(prev, next, Tracked(&mut p)) };
        proof { q.nodes.tracked_insert(prev, p); }
    }
    if next as usize == 0 {
        ptr_mut_write(tail, Tracked(&mut q.tail), prev);
    } else {
        let tracked mut p = q.nodes.tracked_remove(next);
        unsafe { set_prev(next, prev, Tracked(&mut p)) };
        proof { q.nodes.tracked_insert(next, p); }
    }
    proof {
        q.order = old_order.remove(k);
        assert forall|i: int| 0 <= i < q.order.len() implies
            #[trigger] q.nodes.dom().contains(q.order[i]) && linked(q.nodes[q.order[i]], q.order, i) by {
            let j = if i < k { i } else { i + 1 };
            assert(old(q).nodes.dom().contains(old_order[j]));
        }
    }
    Tracked(own)
}

/// The new owner of a node leaves the address of a count in it.
#[inline(always)]
pub fn set_left(node: *mut Links, left: *mut AtomicU32, Tracked(p): Tracked<&mut PointsTo<Links>>)
    requires old(p).ptr() == node, old(p).is_init(),
    ensures final(p).ptr() == node, final(p).is_init(), final(p).value() == (Links { left, ..old(p).value() }),
{
    let old = ptr_ref(node, Tracked(&*p));
    let (prev, next) = (old.prev, old.next);
    ptr_mut_write(node, Tracked(p), Links { prev, next, left });
}

/// Takes the first node, which belongs to the caller then, or returns null.
pub unsafe fn take_first(head: Edge, tail: Edge, Tracked(q): Tracked<&mut Queue>)
    -> (r: (*mut Links, Tracked<Option<PointsTo<Links>>>))
    requires old(q).wf(head, tail),
    ensures final(q).wf(head, tail), r.0 == at(old(q).order, 0),
        final(q).order == if old(q).order.len() == 0 { old(q).order } else { old(q).order.remove(0) },
        old(q).order.len() == 0 <==> r.0@.addr == 0,
        old(q).order.len() > 0 ==> r.1@ is Some && r.1@->0.ptr() == r.0 && r.1@->0.is_init(),
{
    broadcast use vstd::raw_ptr::axiom_ptr_mut_from_data;
    let node = *ptr_ref(head, Tracked(&q.head));
    let tracked mut first = None;
    proof { if q.order.len() > 0 { assert(q.nodes.dom().contains(q.order[0])); } }
    if node as usize != 0 {
        let Tracked(own) = unsafe { unlink(head, tail, node, Tracked(q), Ghost(0)) };
        proof { first = Some(own); }
    }
    (node, Tracked(first))
}

}

impl Root {
    /// The end of an empty list.
    pub(super) fn new() -> Self {
        Self(UnsafeCell::new(core::ptr::null_mut()))
    }
    pub(super) fn get(&self) -> Edge {
        self.0.get()
    }
}
