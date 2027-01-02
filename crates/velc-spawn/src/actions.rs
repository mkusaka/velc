//! The list behind a `posix_spawn_file_actions_t`, as blocks of the allocator. The
//! ghost state has the right to each block.
#[cfg(verus_keep_ghost)]
use super::{CHDIR, CLOSE, DUP, FCHDIR, OPEN, caller::Cells};
use super::{
    allocation,
    caller::{self, Text},
    heap,
};
use core::{
    mem::{MaybeUninit, offset_of},
    ptr::null_mut,
};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::PointsTo;
use vstd::{
    prelude::*,
    raw_ptr::{Dealloc, PointsToRaw, ptr_mut_ref, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Held;
#[cfg(not(verus_keep_ghost))]
pub struct List;

// Its own memory, as in musl: a malloc of the program may call this unit.
use velc_alloc::private::{free, malloc};

#[cfg(kani)]
#[path = "../../../verification/bounded/spawn_actions.rs"]
mod bounded;

const _: () = assert!(
    size_of::<Actions>() == 80 && align_of::<Actions>() == 8 && offset_of!(Actions, head) == 8
);

verus! {

/// posix_spawn_file_actions_t.
#[verifier::external_body]
#[repr(C)]
pub struct Actions {
    opaque0: [MaybeUninit<i32>; 2],
    head: *mut Action,
    opaque: [MaybeUninit<i32>; 16],
}

/// One action. Its path and a zero are behind it.
#[repr(C)]
pub struct Action {
    /// The action that was added before this one, and the one after it.
    next: *mut Action,
    prev: *mut Action,
    kind: u32,
    fd: i32,
    source: i32,
    flags: i32,
    mode: u32,
}
global layout Action is size == 40, align == 8;
const HEADER: usize = 40;

/// What an action does.
#[derive(Clone, Copy)]
pub struct Order {
    pub kind: u32,
    pub fd: i32,
    pub source: i32,
    pub flags: i32,
    pub mode: u32,
}

/// The memory of an action and the right to free it. `n` is the length of the path,
/// or less than zero if there is none.
#[cfg(verus_keep_ghost)]
pub tracked struct Held {
    tracked cell: PointsTo<Action>,
    tracked path: Cells<u8>,
    ghost n: int,
    tracked right: Dealloc,
}

spec fn path_of(p: *mut Action) -> *mut u8 {
    p.with_addr((p@.addr + HEADER) as usize) as *mut u8
}

pub(crate) open spec fn has_path(kind: u32) -> bool {
    kind == OPEN || kind == CHDIR
}

pub(crate) open spec fn known(kind: u32) -> bool {
    kind == CLOSE || kind == DUP || kind == FCHDIR || has_path(kind)
}

#[cfg(verus_keep_ghost)]
impl Held {
    spec fn at(self) -> *mut Action {
        self.cell.ptr()
    }

    spec fn wf(self) -> bool {
        &&& self.cell.is_init() && self.at()@.addr != 0 && -1 <= self.n
        &&& self.at()@.addr + HEADER + self.n + 1 <= usize::MAX
        &&& caller::holds(self.path, path_of(self.at()), self.n + 1)
        &&& self.n >= 0 ==> caller::ends(self.path, self.n)
        &&& known(self.cell.value().kind) && (has_path(self.cell.value().kind) ==> self.n >= 0)
        &&& heap::frees(self.right, self.at(), HEADER + self.n + 1)
    }

    /// All bytes of the block.
    proof fn whole(tracked self) -> (tracked r: (PointsToRaw, Dealloc))
        requires self.wf(),
        ensures
            r.0.is_range(self.at()@.addr as int, HEADER + self.n + 1),
            r.0.provenance() == self.at()@.provenance, r.1 == self.right,
    {
        broadcast use {vstd::raw_ptr::group_raw_ptr_axioms, vstd::set_lib::range_set_properties};
        let ghost p = self.at();
        let ghost size = self.n + 1;
        let tracked Held { mut cell, path, right, .. } = self;
        cell.leak_contents();
        let tracked rest = plain(path, path_of(p), size);
        let tracked all = cell.into_raw().join(rest);
        assert(all.dom() =~= Set::<int>::range(p@.addr as int, p@.addr + HEADER + size));
        (all, right)
    }
}

/// Bytes whose values are lost.
#[cfg(verus_keep_ghost)]
proof fn plain(tracked cells: Cells<u8>, data: *mut u8, n: int) -> (tracked r: PointsToRaw)
    requires caller::holds(cells, data, n), 0 <= n,
    ensures r.is_range(data@.addr as int, n), r.provenance() == data@.provenance,
{
    broadcast use vstd::layout::layout_of_primitives;
    let tracked mut map = cells.map;
    let ghost keys = Set::<int>::range(0, n);
    assert forall|i: int| 0 <= i < n implies map.dom().contains(i) by {
        assert(cells.map[i].ptr() == caller::place(data, i));
    }
    assert(keys.subset_of(map.dom())) by { broadcast use vstd::set_lib::range_set_properties; }
    let tracked part = map.tracked_remove_keys(keys);
    assert(part.dom() =~= keys);
    assert forall|i: int| 0 <= i < n implies (#[trigger] part[i]).ptr() == heap::place(data, i) by {
        broadcast use vstd::set_lib::range_set_properties;
        assert(keys.contains(i));
        assert(cells.map[i].ptr() == caller::place(data, i));
    }
    assert(heap::width::<u8>() == 1);
    assert(n * heap::width::<u8>() == n) by (nonlinear_arith)
        requires heap::width::<u8>() == 1;
    heap::bytes::<u8>(part, data, n)
}

/// All actions of an object. The first one was added first; `head` names the last.
#[cfg(verus_keep_ghost)]
pub tracked struct List {
    tracked head: PointsTo<*mut Action>,
    tracked held: Map<int, Held>,
    ghost count: int,
}

#[cfg(verus_keep_ghost)]
impl List {
    spec fn node(self, i: int) -> *mut Action {
        if 0 <= i < self.count { self.held[i].at() } else { null_mut() }
    }

    spec fn linked(self, i: int) -> bool {
        &&& self.held.dom().contains(i) && self.held[i].wf()
        &&& self.held[i].cell.value().next == self.node(i - 1)
        &&& self.held[i].cell.value().prev == self.node(i + 1)
    }

    /// This is the list of the object with this field.
    pub closed spec fn whole(self, head: *mut *mut Action) -> bool {
        &&& self.head.ptr() == head && self.head.is_init()
        &&& 0 <= self.count && self.head.value() == self.node(self.count - 1)
        &&& forall|i: int| 0 <= i < self.count ==> #[trigger] self.linked(i)
    }

    pub closed spec fn len(self) -> int {
        self.count
    }
}

/// `malloc` of this library. The result is null, or the address of a new block without
/// a value, which is aligned for every type.
#[verifier::external_body]
#[inline(always)]
fn obtain(size: usize) -> (r: (*mut Action, Tracked<heap::Fresh<PointsToRaw>>))
    requires 0 < size,
    ensures r.0@.addr != 0 ==> {
        &&& r.0@.addr % heap::ALIGNMENT == 0
        &&& r.1@ is Some && heap::frees((r.1@->0).1, r.0, size as int)
        &&& (r.1@->0).0.is_range(r.0@.addr as int, size as int)
        &&& (r.1@->0).0.provenance() == r.0@.provenance
    },
{
    // SAFETY: `malloc` accepts every size.
    (unsafe { malloc(size) }.cast(), Tracked::assume_new())
}

/// `free` of this library. It takes all bytes of the block.
#[verifier::external_body]
#[inline(always)]
fn release(p: *mut Action, Ghost(size): Ghost<int>, Tracked(bytes): Tracked<PointsToRaw>, Tracked(right): Tracked<Dealloc>)
    requires
        heap::frees(right, p, size), bytes.is_range(p@.addr as int, size), bytes.provenance() == p@.provenance,
{
    // SAFETY: the precondition is the right to free this live block.
    unsafe { free(p.cast()) }
}

/// An object of the C type can be here.
pub open spec fn seated(a: *mut Actions) -> bool {
    a@.addr != 0 && a@.addr % 8 == 0 && a@.addr + 80 <= usize::MAX
}

/// The place of its list.
pub open spec fn head_of(a: *mut Actions) -> *mut *mut Action {
    a.with_addr((a@.addr + 8) as usize) as *mut *mut Action
}

/// Offset checked against the native layout above.
#[inline(always)]
fn field(a: *mut Actions) -> (r: *mut *mut Action)
    requires seated(a),
    ensures r == head_of(a),
{
    a.with_addr(a.addr() + 8) as *mut *mut Action
}

/// What the last call left in the object.
///
/// # Safety
/// `init` was called with `a`, and only the functions of this file changed it since,
/// but not `destroy`. Nobody else uses it, and no copy of it is used again.
#[verifier::external_body]
#[inline(always)]
unsafe fn kept(a: *mut Actions) -> (r: (*mut *mut Action, Tracked<List>))
    requires seated(a),
    ensures r.0 == head_of(a), r.1@.whole(r.0),
{
    // SAFETY: only the address of a field of a live object is made.
    (unsafe { &raw mut (*a).head }, Tracked::assume_new())
}

/// The same, to read. Several threads may do so.
///
/// # Safety
/// As for `kept`, but others may read it too, and nothing changes it during `'a`.
#[verifier::external_body]
#[inline(always)]
unsafe fn lent<'a>(a: *const Actions) -> (r: (*const *mut Action, Tracked<&'a List>))
    requires seated(a as *mut Actions),
    ensures r.0 as *mut *mut Action == head_of(a as *mut Actions), r.1@.whole(r.0 as *mut *mut Action),
{
    // SAFETY: only the address of a field of a live object is made.
    (unsafe { &raw const (*a).head }, Tracked::assume_new())
}

/// Makes an empty list and returns the initialized head permission.
#[inline(always)]
pub fn init(a: *mut Actions, Tracked(slot): Tracked<&mut caller::Cells<*mut Action>>)
    requires seated(a), old(slot).map.dom() == set![0int], old(slot).map[0].ptr() == head_of(a),
    ensures final(slot).map.dom() == set![0int], final(slot).map[0].ptr() == head_of(a),
        final(slot).map[0].is_init(), final(slot).map[0].value() == null_mut::<Action>(),
{
    let head = field(a);
    let tracked mut cell = slot.map.tracked_remove(0);
    ptr_mut_write(head, Tracked(&mut cell), null_mut());
    proof {
        let tracked list = List { head: cell, held: Map::tracked_empty(), count: 0 };
        assert(list.whole(head));
        slot.map.tracked_insert(0, list.head);
        assert(slot.map.dom() =~= set![0int]);
    }
}

/// Frees all actions.
///
/// # Safety
/// As for `kept`. The object has no list afterwards.
pub unsafe fn destroy(a: *mut Actions)
    requires seated(a),
{
    let (head, Tracked(list)) = unsafe { kept(a) };
    let ghost all = list;
    let mut p = *ptr_ref(head, Tracked(&list.head));
    let ghost mut i = all.count;
    let tracked List { mut held, .. } = list;
    assert forall|j: int| 0 <= j < all.count implies held.dom().contains(j) by {
        assert(all.linked(j));
    }
    while p.addr() != 0
        invariant
            0 <= i <= all.count, p == all.node(i - 1), all.whole(head),
            forall|j: int| #![trigger held.dom().contains(j)] #![trigger held[j]] 0 <= j < i ==>
                held.dom().contains(j) && held[j] == all.held[j],
        decreases i,
    {
        proof { i = i - 1; }
        assert(all.linked(i));
        assert(held.dom().contains(i));
        let tracked one = held.tracked_remove(i);
        let next = ptr_ref(p, Tracked(&one.cell)).next;
        let ghost size = HEADER + one.n + 1;
        let tracked (bytes, right) = one.whole();
        release(p, Ghost(size), Tracked(bytes), Tracked(right));
        p = next;
    }
}

/// A block with this action. The path has no zero in it.
fn block(order: Order, path: Option<&[u8]>, next: *mut Action) -> (r: Option<(*mut Action, Tracked<Held>)>)
    requires
        known(order.kind), has_path(order.kind) ==> path is Some,
        path matches Some(s) ==> forall|i: int| 0 <= i < s.len() ==> #[trigger] s@[i] != 0,
    ensures r matches Some((p, one)) ==> one@.wf() && one@.at() == p && one@.cell.value().next == next
        && one@.cell.value().prev == null_mut::<Action>(),
{
    broadcast use {vstd::raw_ptr::group_raw_ptr_axioms, vstd::set_lib::range_set_properties};
    let extra = match path {
        Some(s) => if s.len() < usize::MAX { s.len() + 1 } else { return None; },
        None => 0,
    };
    let size = allocation(HEADER, extra)?;
    let (p, Tracked(memory)) = obtain(size);
    let from = p.addr();
    // No block ends at the last address.
    if from == 0 || from > usize::MAX - size {
        return None;
    }
    heap::byte();
    proof { heap::aligned(from as int, 8); }
    let tracked (memory, right) = memory.tracked_unwrap();
    let tracked (left, rest) = memory.split(Set::<int>::range(from as int, from + HEADER));
    assert(rest.dom() =~= Set::<int>::range(from + HEADER, from + size));
    let tracked mut cell = left.into_typed::<Action>(from);
    let to = p.with_addr(from + HEADER) as *mut u8;
    let tracked bytes = heap::elements::<u8>(rest, to, 0, extra as int);
    let tracked mut cells = Cells { map: bytes };
    assert(caller::holds(cells, to, extra as int));
    if let Some(s) = path {
        caller::copy(s, to, 0, Ghost(extra as int), Tracked(&mut cells));
        caller::put(to, s.len(), 0, Ghost(extra as int), Tracked(&mut cells));
    }
    ptr_mut_write(p, Tracked(&mut cell), Action {
        next, prev: null_mut(), kind: order.kind, fd: order.fd, source: order.source, flags: order.flags,
        mode: order.mode,
    });
    Some((p, Tracked(Held { cell, path: cells, n: extra - 1, right })))
}

/// Puts an action behind the others, or returns the error.
///
/// # Safety
/// As for `kept`.
pub(crate) unsafe fn add(a: *mut Actions, order: Order, path: Option<&[u8]>) -> (r: i32)
    requires
        seated(a),
        known(order.kind), has_path(order.kind) ==> path is Some,
        path matches Some(s) ==> forall|i: int| 0 <= i < s.len() ==> #[trigger] s@[i] != 0,
    ensures r == 0 || r == 12,
{
    let (head, Tracked(list)) = unsafe { kept(a) };
    let ghost before = list;
    let last = *ptr_ref(head, Tracked(&list.head));
    let Some((p, Tracked(one))) = block(order, path, last) else {
        return 12;
    };
    let tracked mut list = list;
    let ghost k = before.count;
    if last.addr() != 0 {
        assert(before.linked(k - 1));
        let tracked mut old = list.held.tracked_remove(k - 1);
        ptr_mut_ref(last, Tracked(&mut old.cell)).prev = p;
        proof { list.held.tracked_insert(k - 1, old); }
    }
    ptr_mut_write(head, Tracked(&mut list.head), p);
    proof {
        if k > 0 { assert(before.linked(k - 1)); }
        list.held.tracked_insert(k, one);
        list.count = k + 1;
        assert forall|i: int| 0 <= i < list.count implies #[trigger] list.linked(i) by {
            if i < k { assert(before.linked(i)); }
            if 0 < i { assert(before.linked(i - 1)); }
            if i + 1 < k { assert(before.linked(i + 1)); }
        }
        // What the next call takes for granted.
        assert(list.whole(head));
    }
    0
}

/// The actions that a child still has to do, in the order in which they were added.
#[allow(dead_code)] // The ghost fields.
pub struct Walk<'a> {
    at: *mut Action,
    list: Tracked<&'a List>,
    head: Ghost<*mut *mut Action>,
    i: Ghost<int>,
}

impl<'a> Walk<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.list@.whole(self.head@)
        &&& 0 <= self.i@ <= self.list@.count
        &&& self.at == self.list@.node(self.i@)
    }

    pub closed spec fn left(self) -> int {
        self.list@.count - self.i@
    }

    /// # Safety
    /// As for `lent`.
    pub unsafe fn new(a: *const Actions) -> Self
        requires seated(a as *mut Actions),
    {
        let (head, Tracked(list)) = unsafe { lent(a) };
        let ghost field = head as *mut *mut Action;
        let mut at = *ptr_ref(head, Tracked(&list.head));
        let ghost mut i = list.count - 1;
        if at.addr() != 0 {
            loop
                invariant 0 <= i < list.count, at == list.node(i), list.whole(field),
                ensures i == 0,
                decreases i,
            {
                assert(list.linked(i));
                let next = ptr_ref(at, Tracked(&list.held.tracked_borrow(i).cell)).next;
                assert(i > 0 ==> list.linked(i - 1));
                if next.addr() == 0 {
                    break;
                }
                at = next;
                proof { i = i - 1; }
            }
        } else {
            assert(list.count > 0 ==> list.linked(list.count - 1));
        }
        Self { at, list: Tracked(list), head: Ghost(field), i: Ghost(0) }
    }

    /// The next action.
    #[inline(always)]
    pub fn next(&mut self) -> (r: Option<Step<'a>>)
        ensures
            final(self).left() >= 0, r is Some ==> final(self).left() == old(self).left() - 1,
            r is None ==> final(self).left() == old(self).left(),
    {
        proof { use_type_invariant(&*self); }
        let Tracked(list) = self.list;
        let ghost i = self.i@;
        assert(i < list.count ==> list.linked(i));
        assert(i + 1 < list.count ==> list.linked(i + 1));
        let at = self.at;
        if at.addr() == 0 {
            return None;
        }
        let tracked held = list.held.tracked_borrow(i);
        let after = ptr_ref(at, Tracked(&held.cell)).prev;
        *self = Self { at: after, list: Tracked(list), head: self.head, i: Ghost(i + 1) };
        Some(Step { at, held: Tracked(held) })
    }
}

/// One action of a list.
#[allow(dead_code)] // The ghost field.
pub struct Step<'a> {
    at: *mut Action,
    held: Tracked<&'a Held>,
}

impl<'a> Step<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.held@.wf() && self.held@.at() == self.at
    }

    pub closed spec fn kind(self) -> u32 {
        self.held@.cell.value().kind
    }

    #[inline(always)]
    pub(crate) fn order(&self) -> (r: Order)
        ensures r.kind == self.kind(), known(r.kind),
    {
        proof { use_type_invariant(self); }
        let Tracked(held) = self.held;
        let a = ptr_ref(self.at, Tracked(&held.cell));
        Order { kind: a.kind, fd: a.fd, source: a.source, flags: a.flags, mode: a.mode }
    }

    #[inline(always)]
    pub(crate) fn path(&self) -> Text<'a, u8>
        requires has_path(self.kind()),
    {
        proof { use_type_invariant(self); }
        let Tracked(held) = self.held;
        let at = self.at.with_addr(self.at.addr() + HEADER) as *const u8;
        assert(at as *mut u8 == path_of(self.at));
        Text::known(at, Ghost(held.n), Tracked(&held.path))
    }
}

}
