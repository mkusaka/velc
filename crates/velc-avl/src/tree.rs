//! The memory of a tree. Each node owns its two links, and the tree below each of
//! them, so nothing is in a tree twice and no other tree has it.
use super::{
    heap,
    order::{Heir, Key, Order},
};
use core::ptr::null_mut;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write, ptr_ref},
};
#[cfg(verus_keep_ghost)]
use vstd::{
    raw_ptr::{Dealloc, PointsToRaw},
    set_lib::*,
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Cell;
#[cfg(not(verus_keep_ghost))]
pub enum Tree {}

verus! {

/// What the C program sees of a node is its first word.
#[repr(C)]
pub struct Node {
    pub key: Key,
    pub child: [*mut Node; 2],
    pub height: i32,
}
pub type N = *mut Node;
pub type Slot = *mut N;

global layout Node is size == 32, align == 8;
global layout usize is size == 8, align == 8;
global layout i32 is size == 4, align == 4;
pub const NODE: usize = 32;

/// The words of a node and the right to free it.
#[cfg(verus_keep_ghost)]
pub tracked struct Cell {
    pub ghost at: N,
    pub tracked key: PointsTo<Key>,
    pub tracked links: Map<int, PointsTo<N>>,
    pub tracked height: PointsTo<i32>,
    pub tracked pad: PointsToRaw,
    pub tracked right: Dealloc,
}

/// A tree without a node, or a node and what is below it: 0 is left, 1 is right.
#[cfg(verus_keep_ghost)]
pub tracked enum Tree {
    Leaf,
    Fork { tracked cell: Cell, tracked below: Map<int, Tree> },
}

pub open spec fn key_of(x: N) -> *mut Key {
    x as *mut Key
}

pub open spec fn link_of(x: N, k: int) -> Slot {
    x.with_addr((x@.addr + 8 + 8 * k) as usize) as *mut N
}

pub open spec fn height_of(x: N) -> *mut i32 {
    x.with_addr((x@.addr + 24) as usize) as *mut i32
}

pub open spec fn higher(a: int, b: int) -> int {
    if a >= b { a } else { b }
}

pub open spec fn near(a: int, b: int) -> bool {
    a <= b + 1 && b <= a + 1
}

#[cfg(verus_keep_ghost)]
impl Cell {
    /// These are all words of the node at `x`, and each has a value.
    pub open spec fn valid(self, x: N) -> bool {
        self.whole(x) && self.key.is_init()
    }

    /// The same, but the key may be gone.
    pub open spec fn whole(self, x: N) -> bool {
        &&& self.at == x && x@.addr != 0 && x@.addr + NODE <= usize::MAX
        &&& self.key.ptr() == key_of(x)
        &&& self.height.ptr() == height_of(x) && self.height.is_init()
        &&& self.links.dom().contains(0) && self.links.dom().contains(1)
        &&& self.links[0].ptr() == link_of(x, 0) && self.links[0].is_init()
        &&& self.links[1].ptr() == link_of(x, 1) && self.links[1].is_init()
        &&& self.pad.is_range(x@.addr + 28, 4) && self.pad.provenance() == x@.provenance
        &&& heap::frees(self.right, x, NODE as int)
    }

    pub open spec fn link(self, k: int) -> N {
        self.links[k].value()
    }
}

#[cfg(verus_keep_ghost)]
impl Tree {
    pub open spec fn cell(self) -> Cell {
        self->Fork_cell
    }

    pub open spec fn below(self, k: int) -> Tree {
        self->Fork_below[k]
    }

    /// The levels of the tree.
    pub open spec fn height(self) -> int
        decreases self,
    {
        match self {
            Tree::Leaf => 0,
            Tree::Fork { cell, below } => if below.dom().contains(0) && below.dom().contains(1) {
                1 + higher(below[0].height(), below[1].height())
            } else {
                0
            },
        }
    }

    /// The nodes from the left to the right, with their keys.
    pub open spec fn items(self) -> Seq<(N, Key)>
        decreases self,
    {
        match self {
            Tree::Leaf => Seq::empty(),
            Tree::Fork { cell, below } => if below.dom().contains(0) && below.dom().contains(1) {
                below[0].items() + seq![(cell.at, cell.key.value())] + below[1].items()
            } else {
                Seq::empty()
            },
        }
    }

    /// `x` is the root of the tree. The heights of two neighbours differ by one at
    /// most, and each node knows its own.
    pub open spec fn wf(self, x: N) -> bool
        decreases self,
    {
        match self {
            Tree::Leaf => x@.addr == 0,
            Tree::Fork { cell, below } => {
                &&& cell.valid(x) && below.dom().contains(0) && below.dom().contains(1)
                &&& below[0].wf(cell.link(0)) && below[1].wf(cell.link(1))
                &&& near(below[0].height(), below[1].height())
                &&& cell.height.value() == self.height()
            },
        }
    }

    /// As `wf`, but the root may be out of balance by two, and its height is an old one.
    pub open spec fn loose(self, x: N) -> bool {
        &&& self is Fork && self.cell().valid(x)
        &&& self->Fork_below.dom().contains(0) && self->Fork_below.dom().contains(1)
        &&& self.below(0).wf(self.cell().link(0)) && self.below(1).wf(self.cell().link(1))
        &&& self.below(0).height() <= self.below(1).height() + 2
        &&& self.below(1).height() <= self.below(0).height() + 2
    }

    /// The addresses of the nodes.
    pub open spec fn spots(self) -> Set<int>
        decreases self,
    {
        match self {
            Tree::Leaf => Set::empty(),
            Tree::Fork { cell, below } => if below.dom().contains(0) && below.dom().contains(1) {
                (below[0].spots() + below[1].spots()).insert(cell.at@.addr as int)
            } else {
                Set::empty()
            },
        }
    }

    pub proof fn natural(self)
        ensures self.height() >= 0,
        decreases self,
    {
        if let Tree::Fork { cell, below } = self {
            if below.dom().contains(0) && below.dom().contains(1) {
                below[0].natural();
                below[1].natural();
            }
        }
    }

    /// What `wf` says of the trees below a node.
    pub proof fn parted(self, x: N)
        requires self.wf(x), self is Fork,
        ensures
            self.below(0).wf(self.cell().link(0)), self.below(1).wf(self.cell().link(1)),
            self.below(0) is Leaf <==> self.cell().link(0)@.addr == 0,
            self.below(1) is Leaf <==> self.cell().link(1)@.addr == 0,
            self.below(0) is Leaf ==> self.below(0).items().len() == 0 && self.below(0).height() == 0,
            self.below(1) is Leaf ==> self.below(1).items().len() == 0 && self.below(1).height() == 0,
    {
        let (l, r) = (self.below(0), self.below(1));
        assert(l.wf(self.cell().link(0)) && r.wf(self.cell().link(1)));
    }

    pub proof fn listed(self)
        requires self is Fork, self->Fork_below.dom().contains(0), self->Fork_below.dom().contains(1),
        ensures
            self.items() == self.below(0).items() + seq![(self.cell().at, self.cell().key.value())]
                + self.below(1).items(),
    {
    }

    /// Where the items of the parts are in the list.
    pub proof fn spread(self)
        requires self is Fork, self->Fork_below.dom().contains(0), self->Fork_below.dom().contains(1),
        ensures
            ({
                let (s, l, r) = (self.items(), self.below(0).items(), self.below(1).items());
                &&& s.len() == l.len() + 1 + r.len() && s[l.len() as int] == (self.cell().at, self.cell().key.value())
                &&& forall|i: int| 0 <= i < l.len() ==> #[trigger] l[i] == s[i]
                &&& forall|i: int| 0 <= i < r.len() ==> #[trigger] r[i] == s[l.len() + 1 + i]
            }),
    {
        self.listed();
    }

    /// The parts of a node.
    pub proof fn open(tracked self) -> (tracked r: (Cell, Map<int, Tree>))
        requires self is Fork,
        ensures self == (Tree::Fork { cell: r.0, below: r.1 }),
    {
        match self {
            Tree::Fork { cell, below } => (cell, below),
            Tree::Leaf => proof_from_false(),
        }
    }

    pub proof fn cell_ref(tracked &self) -> (tracked r: &Cell)
        requires self is Fork,
        ensures *r == self.cell(),
    {
        match self {
            Tree::Fork { cell, .. } => cell,
            Tree::Leaf => proof_from_false(),
        }
    }

    pub proof fn below_ref(tracked &self, k: int) -> (tracked r: &Tree)
        requires self is Fork, self->Fork_below.dom().contains(k),
        ensures *r == self.below(k),
    {
        match self {
            Tree::Fork { below, .. } => below.tracked_borrow(k),
            Tree::Leaf => proof_from_false(),
        }
    }

    /// Takes the tree out of a place.
    pub proof fn take(tracked t: &mut Tree) -> (tracked r: Tree)
        ensures r == *old(t),
    {
        let tracked mut r = Tree::Leaf;
        vstd::modes::tracked_swap(t, &mut r);
        r
    }
}

/// The smallest number of nodes of a tree with `h` levels, and of one with `h` + 1.
pub open spec fn fewest(h: nat) -> (nat, nat)
    decreases h,
{
    if h == 0 { (0, 1) } else {
        let (a, b) = fewest((h - 1) as nat);
        (b, 1 + a + b)
    }
}

proof fn more(h: nat, k: nat)
    requires h <= k,
    ensures fewest(h).0 <= fewest(k).0, fewest(h).0 <= fewest(h).1,
    decreases k,
{
    if h < k { more(h, (k - 1) as nat); }
    if h > 0 { more((h - 1) as nat, (h - 1) as nat); }
    if k > 0 { more((k - 1) as nat, (k - 1) as nat) }
}

/// No other tree has a node at this address.
proof fn lonely(tracked key: &mut PointsTo<Key>, tracked t: &Tree, x: N)
    requires t.wf(x),
    ensures *final(key) == *old(key), !t.spots().contains(old(key).ptr()@.addr as int),
    decreases *t,
{
    broadcast use vstd::layout::layout_of_references_and_pointers_for_sized_types;
    if *t is Fork {
        let tracked cell = t.cell_ref();
        key.is_disjoint(&cell.key);
        lonely(key, t.below_ref(0), cell.link(0));
        lonely(key, t.below_ref(1), cell.link(1));
    }
}

/// Two trees have no node in common.
proof fn apart(tracked a: &mut Tree, tracked b: &Tree, x: N, y: N)
    requires old(a).wf(x), b.wf(y),
    ensures *final(a) == *old(a), old(a).spots().disjoint(b.spots()),
    decreases *old(a),
{
    if *a is Fork {
        let ghost before = *a;
        let tracked (mut cell, mut below) = Tree::take(a).open();
        let tracked mut l = below.tracked_remove(0);
        let tracked mut r = below.tracked_remove(1);
        lonely(&mut cell.key, b, y);
        apart(&mut l, b, cell.link(0), y);
        apart(&mut r, b, cell.link(1), y);
        below.tracked_insert(0, l);
        below.tracked_insert(1, r);
        assert(below =~= before->Fork_below);
        *a = Tree::Fork { cell, below };
    }
}

/// How many nodes there are at least, and that each has an address of its own.
proof fn counted(tracked t: &mut Tree, x: N)
    requires old(t).wf(x),
    ensures
        *final(t) == *old(t), old(t).height() >= 0,
        old(t).spots().len() >= fewest(old(t).height() as nat).0,
        old(t).spots() <= Set::<int>::range(0, usize::MAX + 1),
    decreases *old(t),
{
    broadcast use {range_set_properties, vstd::set::group_set_lemmas};
    if *t is Fork {
        let ghost before = *t;
        let tracked (mut cell, mut below) = Tree::take(t).open();
        let tracked mut l = below.tracked_remove(0);
        let tracked mut r = below.tracked_remove(1);
        let ghost (p, q) = (cell.link(0), cell.link(1));
        lonely(&mut cell.key, &l, p);
        lonely(&mut cell.key, &r, q);
        apart(&mut l, &r, p, q);
        counted(&mut l, p);
        counted(&mut r, q);
        lemma_set_disjoint_lens(l.spots(), r.spots());
        let ghost (a, b) = (l.height() as nat, r.height() as nat);
        let ghost h = higher(a as int, b as int) as nat;
        more(a, h);
        more(b, h);
        if h > 0 {
            more((h - 1) as nat, a);
            more((h - 1) as nat, b);
        }
        below.tracked_insert(0, l);
        below.tracked_insert(1, r);
        assert(below =~= before->Fork_below);
        *t = Tree::Fork { cell, below };
    }
}

/// A tree has 91 levels at most, since it lies in memory.
pub proof fn shallow(tracked t: &mut Tree, x: N)
    requires old(t).wf(x),
    ensures *final(t) == *old(t), 0 <= old(t).height() <= 91,
{
    broadcast use range_set_properties;
    counted(t, x);
    lemma_len_subset(t.spots(), Set::<int>::range(0, usize::MAX + 1));
    assert(fewest(92).0 > 0x1_0000_0000_0000_0000) by (compute);
    if t.height() > 91 { more(92, t.height() as nat); }
}

/// The words of a node.
proof fn sizes()
    ensures
        heap::width::<Key>() == 8, heap::grain::<Key>() == 8, heap::width::<N>() == 8, heap::grain::<N>() == 8,
        heap::width::<i32>() == 4, heap::grain::<i32>() == 4,
{
    broadcast use {
        vstd::layout::layout_of_references_and_pointers_for_sized_types,
        vstd::layout::layout_of_references_and_pointers,
    };
    assert(vstd::layout::size_of::<*mut u8>() == 8 && vstd::layout::align_of::<*mut u8>() == 8);
}

/// The address of a link. It says nothing about the memory there.
#[inline(always)]
pub fn link(x: N, k: usize) -> (r: Slot)
    requires x@.addr + NODE <= usize::MAX, k <= 1,
    ensures r == link_of(x, k as int),
{
    x.with_addr(x.addr() + 8 + 8 * k) as *mut N
}

#[inline(always)]
pub fn child(x: N, k: usize, Tracked(cell): Tracked<&Cell>) -> (r: N)
    requires cell.valid(x), k <= 1,
    ensures r == cell.link(k as int),
{
    *ptr_ref(link(x, k), Tracked(cell.links.tracked_borrow(k as int)))
}

#[inline(always)]
pub fn set_child(x: N, k: usize, v: N, Tracked(cell): Tracked<&mut Cell>)
    requires old(cell).valid(x), k <= 1,
    ensures
        final(cell).valid(x), final(cell).link(k as int) == v, final(cell).link(1 - k) == old(cell).link(1 - k),
        final(cell).key == old(cell).key, final(cell).height == old(cell).height,
{
    let tracked mut one = cell.links.tracked_remove(k as int);
    ptr_mut_write(link(x, k), Tracked(&mut one), v);
    proof { cell.links.tracked_insert(k as int, one); }
}

#[inline(always)]
pub fn key(x: N, Tracked(cell): Tracked<&Cell>) -> (r: Key)
    requires cell.valid(x),
    ensures r == cell.key.value(),
{
    *ptr_ref(x as *mut Key as *const Key, Tracked(&cell.key))
}

#[inline(always)]
pub fn set_key(x: N, v: Key, Tracked(cell): Tracked<&mut Cell>)
    requires old(cell).valid(x),
    ensures
        final(cell).valid(x), final(cell).key.value() == v, final(cell).links == old(cell).links,
        final(cell).height == old(cell).height,
{
    ptr_mut_write(x as *mut Key, Tracked(&mut cell.key), v);
}

#[inline(always)]
pub fn stored(x: N, Tracked(cell): Tracked<&Cell>) -> (r: i32)
    requires cell.valid(x),
    ensures r == cell.height.value(),
{
    *ptr_ref(x.with_addr(x.addr() + 24) as *mut i32 as *const i32, Tracked(&cell.height))
}

#[inline(always)]
pub fn set_height(x: N, v: i32, Tracked(cell): Tracked<&mut Cell>)
    requires old(cell).valid(x),
    ensures
        final(cell).valid(x), final(cell).height.value() == v, final(cell).links == old(cell).links,
        final(cell).key == old(cell).key,
{
    ptr_mut_write(x.with_addr(x.addr() + 24) as *mut i32, Tracked(&mut cell.height), v);
}

/// The height of a tree, which may be empty.
#[inline(always)]
pub fn ht(x: N, Tracked(tree): Tracked<&Tree>) -> (r: i32)
    requires tree.wf(x),
    ensures r == tree.height(),
{
    if x.addr() == 0 { 0 } else { stored(x, Tracked(tree.cell_ref())) }
}

/// A node without anything below it, or null.
#[inline(always)]
pub fn new(key: Key) -> (r: (N, Tracked<Option<Cell>>))
    ensures r.0@.addr != 0 ==> r.1@ is Some && {
        let cell = r.1@->0;
        &&& cell.valid(r.0) && cell.key.value() == key && cell.height.value() == 1
        &&& cell.link(0)@.addr == 0 && cell.link(1)@.addr == 0
    },
{
    broadcast use {
        vstd::raw_ptr::group_raw_ptr_axioms, range_set_properties, vstd::layout::layout_of_primitives,
        vstd::layout::layout_of_references_and_pointers_for_sized_types,
    };
    proof { sizes(); }
    let (x, Tracked(memory)) = heap::obtain::<Node>(NODE);
    let a = x.addr();
    if a == 0 {
        return (x, Tracked(None));
    }
    // No block ends at the last address.
    if a > usize::MAX - NODE {
        return (null_mut(), Tracked(None));
    }
    let tracked (bytes, right) = memory.tracked_unwrap();
    let tracked (first, bytes) = bytes.split(Set::<int>::range(a as int, a + 8));
    let tracked (left, bytes) = bytes.split(Set::<int>::range(a + 8, a + 16));
    let tracked (second, bytes) = bytes.split(Set::<int>::range(a + 16, a + 24));
    let tracked (number, pad) = bytes.split(Set::<int>::range(a + 24, a + 28));
    assert(pad.dom() =~= Set::<int>::range(a + 28, a + 32));
    let tracked key_cell = first.into_typed::<Key>(a);
    let tracked mut links = Map::tracked_empty();
    proof {
        links.tracked_insert(0, left.into_typed::<N>((a + 8) as usize));
        links.tracked_insert(1, second.into_typed::<N>((a + 16) as usize));
    }
    let tracked height = number.into_typed::<i32>((a + 24) as usize);
    let tracked mut cell = Cell { at: x, key: key_cell, links, height, pad, right };
    ptr_mut_write(x as *mut Key, Tracked(&mut cell.key), key);
    let tracked mut left = cell.links.tracked_remove(0);
    let tracked mut second = cell.links.tracked_remove(1);
    ptr_mut_write(link(x, 0), Tracked(&mut left), null_mut());
    ptr_mut_write(link(x, 1), Tracked(&mut second), null_mut());
    ptr_mut_write(x.with_addr(a + 24) as *mut i32, Tracked(&mut cell.height), 1);
    proof {
        cell.links.tracked_insert(0, left);
        cell.links.tracked_insert(1, second);
    }
    (x, Tracked(Some(cell)))
}

/// Frees a node.
#[inline(always)]
pub fn discard(x: N, Tracked(cell): Tracked<Cell>)
    requires cell.whole(x),
{
    broadcast use {
        vstd::raw_ptr::group_raw_ptr_axioms, range_set_properties, vstd::layout::layout_of_primitives,
        vstd::layout::layout_of_references_and_pointers_for_sized_types,
    };
    proof { sizes(); }
    let tracked Cell { key: mut key_cell, mut links, mut height, pad, right, .. } = cell;
    let tracked mut left = links.tracked_remove(0);
    let tracked mut second = links.tracked_remove(1);
    let tracked all;
    proof {
        key_cell.leak_contents();
        height.leak_contents();
        left.leak_contents();
        second.leak_contents();
        all = key_cell.into_raw().join(left.into_raw()).join(second.into_raw()).join(height.into_raw()).join(pad);
        assert(all.dom() =~= Set::<int>::range(x@.addr as int, x@.addr + 32));
    }
    // SAFETY: these are all bytes of the block, and the right to free it.
    unsafe { heap::release(x, Ghost(NODE as int), Tracked(all), Tracked(right)) }
}

/// So many bytes of words can be here.
pub open spec fn seated<T>(p: *mut T, size: int) -> bool {
    p@.addr != 0 && p@.addr % 8 == 0 && p@.addr + size <= usize::MAX
}

/// The tree of a root, which the caller of a C entry lends to it.
///
/// # Safety
/// `slot` may be written. It has null, or what the last `tsearch` or `tdelete` for it
/// left there. No other thread uses the tree meanwhile, and the program neither uses a
/// copy of the root nor freed or changed a node. `by` takes each key of the tree.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn kept(slot: Slot, Ghost(by): Ghost<Order>) -> (r: (Tracked<PointsTo<N>>, Tracked<Tree>))
    requires seated(slot, 8),
    ensures r.0@.ptr() == slot, r.0@.is_init(), r.1@.wf(r.0@.value()), by.takes_all(r.1@.items()),
{
    let _ = slot;
    (Tracked::assume_new(), Tracked::assume_new())
}

/// The same, to read. Several threads may do so.
///
/// # Safety
/// As for `kept`, but the slot need not be writable, and others may read the tree.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn lent<'a>(slot: *const N, Ghost(by): Ghost<Order>) -> (r: (Tracked<&'a PointsTo<N>>, Tracked<&'a Tree>))
    requires seated(slot as *mut N, 8),
    ensures r.0@.ptr() == slot as *mut N, r.0@.is_init(), r.1@.wf(r.0@.value()), by.takes_all(r.1@.items()),
{
    let _ = slot;
    (Tracked::assume_new(), Tracked::assume_new())
}

/// The tree below a root that `tsearch` or `tdelete` left in a slot, to read.
///
/// # Safety
/// `root` is null or such a root, or a node below it, and nobody changes the tree
/// during `'a`.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn seen<'a>(root: N) -> (r: Tracked<&'a Tree>)
    requires root@.addr == 0 || seated(root, NODE as int),
    ensures r@.wf(root),
{
    let _ = root;
    Tracked::assume_new()
}

/// The same tree, for good.
///
/// # Safety
/// `root` is null or such a root, and nobody uses the tree any more. `heir` takes each key
/// of the tree.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn given(root: N, Ghost(heir): Ghost<Heir>) -> (r: Tracked<Tree>)
    requires root@.addr == 0 || seated(root, NODE as int),
    ensures r@.wf(root), heir.takes_all(r@.items()),
{
    let _ = root;
    Tracked::assume_new()
}

}
