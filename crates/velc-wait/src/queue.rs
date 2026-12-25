//! The list of the threads that wait on a condition, first come first served.
//!
//! The ghost `Queue` owns every link and both ends, and `order` has the nodes
//! from the first to the last. So the proof holds for any number of waiters;
//! it needs the gate of the condition only for the promise of the caller that
//! nobody else uses the list during a call.
use vstd::prelude::*;
use vstd::raw_ptr::{PointsTo, ptr_mut_write, ptr_ref};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Queue;

verus! {

pub struct Links {
    pub prev: *mut Links,
    pub next: *mut Links,
}

pub type End = *mut *mut Links;

#[cfg(verus_keep_ghost)]
pub tracked struct Queue {
    pub ghost order: Seq<*mut Links>,
    pub tracked nodes: Map<*mut Links, PointsTo<Links>>,
    pub tracked head: PointsTo<*mut Links>,
    pub tracked tail: PointsTo<*mut Links>,
}

/// The node at a place, or null outside of the list.
pub open spec fn at(order: Seq<*mut Links>, i: int) -> *mut Links {
    if 0 <= i < order.len() { order[i] } else { core::ptr::null_mut() }
}

/// `p` owns the node at place `i`, whose links go to its neighbours.
pub open spec fn linked(p: PointsTo<Links>, order: Seq<*mut Links>, i: int) -> bool {
    &&& p.ptr() == order[i] && order[i]@.addr != 0 && p.is_init()
    &&& p.value().prev == at(order, i - 1) && p.value().next == at(order, i + 1)
}

pub open spec fn chain(nodes: Map<*mut Links, PointsTo<Links>>, order: Seq<*mut Links>) -> bool {
    &&& order.no_duplicates()
    &&& forall|i: int| 0 <= i < order.len() ==>
        #[trigger] nodes.dom().contains(order[i]) && linked(nodes[order[i]], order, i)
}

#[cfg(verus_keep_ghost)]
impl Queue {
    pub open spec fn wf(self, head: End, tail: End) -> bool {
        &&& self.head.ptr() == head && self.head.is_init()
        &&& self.tail.ptr() == tail && self.tail.is_init()
        &&& self.head.value() == at(self.order, 0)
        &&& self.tail.value() == at(self.order, self.order.len() - 1)
        &&& chain(self.nodes, self.order)
    }

    /// A node that somebody else owns is not in the list.
    proof fn fresh(tracked &self, tracked own: &mut PointsTo<Links>)
        requires chain(self.nodes, self.order),
        ensures !self.order.contains(old(own).ptr()), *final(own) == *old(own),
    {
        if self.order.contains(own.ptr()) {
            let i = choose|i: int| 0 <= i < self.order.len() && self.order[i] == own.ptr();
            assert(self.nodes.dom().contains(self.order[i]));
            own.is_disjoint(self.nodes.tracked_borrow(self.order[i]));
            assert(size_of::<Links>() == 16);
        }
    }
}

global layout Links is size == 16, align == 8;

/// Changes one link of a node that the list owns.
#[inline(always)]
unsafe fn set_next(node: *mut Links, next: *mut Links, Tracked(p): Tracked<&mut PointsTo<Links>>)
    requires old(p).ptr() == node, old(p).is_init(),
    ensures final(p).ptr() == node, final(p).is_init(), final(p).value() == (Links { next, ..old(p).value() }),
{
    let prev = ptr_ref(node, Tracked(&*p)).prev;
    ptr_mut_write(node, Tracked(p), Links { prev, next });
}

#[inline(always)]
unsafe fn set_prev(node: *mut Links, prev: *mut Links, Tracked(p): Tracked<&mut PointsTo<Links>>)
    requires old(p).ptr() == node, old(p).is_init(),
    ensures final(p).ptr() == node, final(p).is_init(), final(p).value() == (Links { prev, ..old(p).value() }),
{
    let next = ptr_ref(node, Tracked(&*p)).next;
    ptr_mut_write(node, Tracked(p), Links { prev, next });
}

/// Puts a node behind the last one.
pub unsafe fn enqueue(head: End, tail: End, node: *mut Links,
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
    ptr_mut_write(node, Tracked(&mut own), Links { prev: last, next: core::ptr::null_mut() });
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
pub unsafe fn unlink(head: End, tail: End, node: *mut Links, Tracked(q): Tracked<&mut Queue>, Ghost(k): Ghost<int>)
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

/// Takes the first node, and ends its links, or returns null.
pub unsafe fn take_first(head: End, tail: End, Tracked(q): Tracked<&mut Queue>) -> (node: *mut Links)
    requires old(q).wf(head, tail),
    ensures final(q).wf(head, tail), node == at(old(q).order, 0),
        final(q).order == if old(q).order.len() == 0 { old(q).order } else { old(q).order.remove(0) },
{
    broadcast use vstd::raw_ptr::axiom_ptr_mut_from_data;
    let node = *ptr_ref(head, Tracked(&q.head));
    proof { if q.order.len() > 0 { assert(q.nodes.dom().contains(q.order[0])); } }
    if node as usize != 0 {
        let Tracked(own) = unsafe { unlink(head, tail, node, Tracked(q), Ghost(0)) };
        let tracked mut own = own;
        unsafe { set_next(node, core::ptr::null_mut(), Tracked(&mut own)) };
    }
    node
}

/// Takes the whole list, whose links stay, and returns its first node or null.
/// The right to them goes to `taken`.
pub unsafe fn take_all(head: End, tail: End, Tracked(q): Tracked<&mut Queue>,
    Tracked(taken): Tracked<&mut Map<*mut Links, PointsTo<Links>>>) -> (node: *mut Links)
    requires old(q).wf(head, tail), old(taken).dom() == Set::<*mut Links>::empty(),
    ensures final(q).wf(head, tail), final(q).order.len() == 0,
        node == at(old(q).order, 0), chain(*final(taken), old(q).order),
{
    broadcast use vstd::raw_ptr::axiom_ptr_mut_from_data;
    let node = *ptr_ref(head, Tracked(&q.head));
    ptr_mut_write(head, Tracked(&mut q.head), core::ptr::null_mut());
    ptr_mut_write(tail, Tracked(&mut q.tail), core::ptr::null_mut());
    proof {
        vstd::modes::tracked_swap(taken, &mut q.nodes);
        q.order = Seq::empty();
    }
    node
}

}
