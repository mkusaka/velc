//! Bounded, lazily mapped pools for the most common small allocations.
//!
//! A class owns its slab, except the slots that the program has. `State::valid`
//! says so, and holds whenever the lock is free. That one thread at a time has
//! the state, and that a published class is written before it is seen, is trusted
//! (`Guarded`, `Berth`): the proofs of the lock and of the atomics do not give a
//! right to other memory.
#![allow(clippy::collapsible_if)] // Verus has no `let` in a condition.
#![allow(clippy::question_mark)] // The branches stay in sight.
use core::cell::UnsafeCell;
use core::ptr;
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};
use vstd::prelude::*;
use vstd::raw_ptr::{PointsTo, ptr_mut_write, ptr_ref};
use vstd::resource::Loc;
use vstd::resource::map::GhostMapAuth;
#[cfg(verus_keep_ghost)]
use vstd::resource::map::GhostPointsTo;

use super::block::Block;
#[cfg(verus_keep_ghost)]
use super::block::{Origin, carve};
#[cfg(verus_keep_ghost)]
use super::memory::Bytes;
use super::memory::{Header, Mapping, map, unmap};
use super::pool_logic::{self, SlotStack};
#[cfg(verus_keep_ghost)]
use super::pool_logic::{capacity_for, slot_holds, slot_place};

static PUBLISH: Lock = Lock::new();

#[cold]
#[inline(never)]
fn contended(lock: &Lock, spread: Option<&AtomicUsize>) {
    if let Some(s) = spread
        && s.load(Ordering::Relaxed) < BANKS
    {
        s.fetch_or(BANKS, Ordering::Relaxed);
    }
    lock.acquire();
}
#[cfg(velc_allocator_fork_probe)]
unsafe extern "C" {
    fn __test_alloc_class_acquired();
    fn __test_fork_class_blocked();
}

verus! {

broadcast use vstd::raw_ptr::group_raw_ptr_axioms;

/// Room for the header. A slot starts at a multiple of 16.
const SLOT_OFFSET: usize = 32;
const SMALL_SLAB: usize = 128 * 1024;
const BURST_SLAB: usize = 512 * 1024;

/// What never changes about a class, for its invariant.
#[allow(dead_code)]
pub(super) ghost struct Shape {
    pub(super) capacity: int,
    pub(super) slots: int,
    pub(super) slab: int,
    /// The name of its deeds.
    pub(super) id: Loc,
}

impl Shape {
    pub(super) open spec fn stride(self) -> int { self.capacity + 32 }

    pub(super) open spec fn sound(self) -> bool {
        &&& 16 <= self.capacity && self.capacity % 16 == 0
        &&& 0 < self.slots <= 2730 && self.slots * self.stride() <= self.slab <= usize::MAX
        &&& self.stride() <= self.slab
    }
}

/// The right to a slab without the slots that the program has, and the list of
/// the deeds of these.
#[allow(dead_code)]
pub(super) tracked struct Right {
    deeds: GhostMapAuth<usize, *mut u8>,
    slab: Option<Mapping>,
}

pub(super) struct State {
    base: *mut u8,
    ids: SlotStack,
    #[allow(dead_code)]
    right: Tracked<Right>,
}

/// These bytes are the slab at `base` without the slots of the program.
spec fn keeps(bytes: Bytes, base: *mut u8, ids: SlotStack, shape: Shape) -> bool {
    &&& bytes.provenance() == base@.provenance
    &&& forall|a: int| #[trigger] bytes.has(a) <==> {
        &&& base@.addr <= a < base@.addr + shape.slab
        &&& !ids.live(slot_place(a - base@.addr, shape.stride()))
    }
}

impl Right {
    spec fn valid(self, base: *mut u8, ids: SlotStack, shape: Shape) -> bool {
        &&& ids.valid(shape.slots as usize) && self.deeds.id() == shape.id
        &&& forall|i: usize| #[trigger] self.deeds@.contains_key(i) <==> ids.live(i)
        &&& forall|i: usize| #[trigger] ids.live(i) ==> self.deeds@[i] == base && base@.addr != 0
        &&& base@.addr != 0 ==> {
            &&& self.slab is Some && self.slab->0.extent.sound()
            &&& self.slab->0.extent.base() == base && self.slab->0.extent.len() == shape.slab
            &&& keeps(self.slab->0.bytes, base, ids, shape)
        }
    }

    /// Slot `i` leaves the class.
    proof fn lend(tracked &mut self, base: *mut u8, old_ids: SlotStack, ids: SlotStack, i: usize, shape: Shape)
        -> (tracked r: (PointsTo<Header>, Bytes, Bytes, GhostPointsTo<usize, *mut u8>))
        requires
            old(self).valid(base, old_ids, shape), base@.addr != 0, shape.sound(), i < shape.slots,
            ids.valid(shape.slots as usize), !old_ids.live(i), ids.live(i),
            forall|j: usize| j != i ==> #[trigger] ids.live(j) == old_ids.live(j),
        ensures
            final(self).valid(base, ids, shape),
            r.3@ == (i, base), r.3.id() == shape.id,
            ({
                let start = base@.addr + i * shape.stride();
                &&& start % 16 == 0 && start + shape.stride() <= base@.addr + shape.slab <= usize::MAX
                &&& r.0.is_uninit() && r.0.ptr()@.addr == start + 8 && r.0.ptr()@.provenance == base@.provenance
                &&& r.1.is(start, 8, base@.provenance)
                &&& r.2.is(start + 32, shape.capacity, base@.provenance)
            }),
    {
        let stride = shape.stride();
        let start = base@.addr + i * stride;
        slot_fits(i as int, shape);
        let tracked Mapping { bytes, extent } = self.slab.tracked_take();
        assert forall|a: int| start <= a < start + stride implies #[trigger] bytes.has(a) by {
            slot_holds(a - base@.addr, stride, i as int);
        }
        let tracked (part, rest) = bytes.split(start, stride);
        assert forall|a: int| #[trigger] rest.has(a) <==> {
            &&& base@.addr <= a < base@.addr + shape.slab
            &&& !ids.live(slot_place(a - base@.addr, stride))
        } by {
            if base@.addr <= a < base@.addr + shape.slab {
                slot_holds(a - base@.addr, stride, i as int);
                assert(bytes.has(a) <==> !old_ids.live(slot_place(a - base@.addr, stride)));
            }
        }
        self.slab = Some(Mapping { bytes: rest, extent });
        assert(!self.deeds@.contains_key(i));
        let tracked deed = self.deeds.insert(i, base);
        let tracked (head, front, room) = carve(part, start, start + 32, start + stride);
        (head, front, room, deed)
    }

    /// A block names the slab of its class, and a slot that is not free.
    proof fn knows(tracked &self, tracked block: &Block, base: *mut u8, ids: SlotStack, shape: Shape)
        requires self.valid(base, ids, shape), block.valid(), block.origin matches Origin::Slot { class, .. } && class.value().id() == shape.id,
        ensures ids.live(block.origin->deed.key()), block.origin->deed.value() == base, base@.addr != 0,
    {
        match &block.origin {
            Origin::Slot { deed, .. } => { deed.agree(&self.deeds); },
            Origin::Own { .. } => {},
        }
    }

    /// The slot of a block comes back.
    proof fn accept(tracked &mut self, tracked block: Block, base: *mut u8, old_ids: SlotStack, ids: SlotStack, shape: Shape)
        requires
            old(self).valid(base, old_ids, shape), base@.addr != 0, shape.sound(), block.valid(),
            block.origin matches Origin::Slot { class, deed } && class.value().shape() == shape && deed.value() == base
                && old_ids.live(deed.key()) && !ids.live(deed.key())
                && forall|j: usize| j != deed.key() ==> #[trigger] ids.live(j) == old_ids.live(j),
            ids.valid(shape.slots as usize),
        ensures final(self).valid(base, ids, shape),
    {
        let i = block.origin->deed.key();
        let stride = shape.stride();
        slot_fits(i as int, shape);
        let tracked Block { head, front, room, origin } = block;
        let tracked part = front.join(Bytes::of_header(head)).join(room);
        let tracked Mapping { bytes, extent } = self.slab.tracked_take();
        let tracked all = bytes.join(part);
        assert forall|a: int| #[trigger] all.has(a) <==> {
            &&& base@.addr <= a < base@.addr + shape.slab
            &&& !ids.live(slot_place(a - base@.addr, stride))
        } by {
            assert(bytes.has(a) <==> base@.addr <= a < base@.addr + shape.slab
                && !old_ids.live(slot_place(a - base@.addr, stride)));
            if base@.addr <= a < base@.addr + shape.slab { slot_holds(a - base@.addr, stride, i as int); }
        }
        self.slab = Some(Mapping { bytes: all, extent });
        match origin {
            Origin::Slot { deed, .. } => { self.deeds.delete_points_to(deed); },
            Origin::Own { .. } => {},
        }
    }
}

/// A slot of the class lies in its slab.
proof fn slot_fits(i: int, shape: Shape)
    requires shape.sound(), 0 <= i < shape.slots,
    ensures 0 <= i * shape.stride(), (i + 1) * shape.stride() <= shape.slab, i * shape.stride() % 16 == 0,
        (i + 1) * shape.stride() == i * shape.stride() + shape.stride(),
{
    let stride = shape.stride();
    assert(0 <= i * stride && (i + 1) * stride <= shape.slots * stride && (i + 1) * stride == i * stride + stride) by (nonlinear_arith)
        requires 0 <= i < shape.slots, 0 < stride;
    assert(i * stride == (i * (stride / 16)) * 16) by (nonlinear_arith) requires stride == (stride / 16) * 16;
}

impl State {
    pub(super) closed spec fn valid(self, shape: Shape) -> bool {
        self.right@.valid(self.base, self.ids, shape)
    }

    const fn empty(Ghost(shape): Ghost<Shape>, Tracked(deeds): Tracked<GhostMapAuth<usize, *mut u8>>) -> (r: Self)
        requires deeds@ == Map::<usize, *mut u8>::empty(), deeds.id() == shape.id, shape.sound(),
        ensures r.valid(shape),
    {
        State { base: ptr::null_mut(), ids: SlotStack::empty(), right: Tracked(Right { deeds, slab: None }) }
    }

    /// A block of `class`. None if it has no slot or no memory.
    #[inline(always)]
    fn take(&mut self, class: &'static Class, size: usize) -> (r: Option<(*mut u8, Tracked<Block>)>)
        requires old(self).valid(class.shape()), size <= class.capacity(),
        ensures final(self).valid(class.shape()), r matches Some(b) ==> class.gives(b.0, b.1@, size),
    {
        proof { use_type_invariant(class); }
        if self.base.addr() == 0 {
            let Ok((base, Tracked(slab))) = map(class.slab) else { return None; };
            self.base = base;
            proof { self.right.borrow_mut().slab = Some(slab); }
        }
        let ghost before = *self;
        let ghost stride = class.shape().stride();
        assert(class.capacity + SLOT_OFFSET == stride);
        let Some(place) = self.ids.take_offset(class.slots, class.capacity + SLOT_OFFSET, class.slab) else {
            return None;
        };
        let ghost i = choose|i: usize| before.ids.gives(self.ids, i, class.slots) && place.data == i * stride + 32;
        let tracked (mut head, front, room, deed) =
            self.right.borrow_mut().lend(self.base, before.ids, self.ids, i, class.shape());
        let (here, Tracked(class_at)) = address(class);
        let base = self.base;
        let data = base.with_addr(base.addr() + place.data);
        ptr_mut_write(base.with_addr(base.addr() + place.head) as *mut Header, Tracked(&mut head),
            Header { base: here as *mut u8, mapped_len: 0, requested: size });
        let tracked block = Block { head, front, room, origin: Origin::Slot { class: class_at, deed } };
        Some((data, Tracked(block)))
    }

    /// A block comes back to its class.
    #[inline(always)]
    fn put(&mut self, class: &Class, data: *mut u8, Tracked(block): Tracked<Block>)
        requires old(self).valid(class.shape()), class.owns(block), block.valid(), block.at(data),
        ensures final(self).valid(class.shape()),
    {
        proof {
            use_type_invariant(class);
            self.right.borrow().knows(&block, self.base, self.ids, class.shape());
        }
        let ghost before = *self;
        let ghost stride = class.shape().stride();
        let ghost i = block.origin->deed.key();
        assert(before.ids.live(i));
        assert(class.capacity + SLOT_OFFSET == stride && i * stride == stride * i) by (nonlinear_arith)
            requires class.capacity + SLOT_OFFSET == stride;
        self.ids.put_address(self.base.addr(), data.addr(), class.capacity + SLOT_OFFSET, class.slots);
        proof {
            let other = choose|j: usize| before.ids.took(self.ids, j) && data@.addr == self.base@.addr + 32 + stride * j;
            assert(other == i) by (nonlinear_arith) requires stride * other == stride * i, stride > 0;
            self.right.borrow_mut().accept(block, self.base, before.ids, self.ids, class.shape());
        }
        if class.trim && self.ids.reset_idle(class.slots) {
            let tracked slab = self.right.borrow_mut().slab.tracked_take();
            unmap(self.base, class.slab, Tracked(slab));
            self.base = ptr::null_mut();
        }
    }
}

/// The state of a class and the lock in front of it.
#[verifier::external_body]
struct Guarded {
    locked: Lock,
    state: UnsafeCell<State>,
}

impl Guarded {
    uninterp spec fn shape(self) -> Shape;

    #[verifier::external_body]
    const fn new(state: State, Ghost(shape): Ghost<Shape>) -> (r: Self)
        requires state.valid(shape),
        ensures r.shape() == shape,
    {
        Self { locked: Lock::new(), state: UnsafeCell::new(state) }
    }

    /// Get the lock, and with it the state as the last owner left it.
    #[verifier::external_body]
    #[inline(always)]
    #[allow(clippy::mut_from_ref)]
    fn enter(&self, spread: Option<&AtomicUsize>) -> (r: &mut State)
        ensures r.valid(self.shape()),
    {
        if !self.locked.try_acquire() {
            contended(&self.locked, spread);
        }
        // SAFETY: the owner of the lock is the only one with a reference, and
        // gives it to `leave`.
        unsafe {
            #[cfg(velc_allocator_fork_probe)]
            __test_alloc_class_acquired();
            &mut *self.state.get()
        }
    }

    /// Release the lock. The next owner relies on the state.
    #[verifier::external_body]
    #[inline(always)]
    fn leave(&self, _state: &mut State)
        requires old(_state).valid(self.shape()),
    {
        self.locked.release();
    }
}

pub(super) struct Class {
    guarded: Guarded,
    capacity: usize,
    slots: usize,
    slab: usize,
    trim: bool,
    #[allow(dead_code)]
    id: Ghost<Loc>,
}

impl Class {
    #[verifier::type_invariant]
    spec fn sound(self) -> bool {
        self.shape().sound() && self.guarded.shape() == self.shape()
    }

    pub(super) closed spec fn shape(self) -> Shape {
        Shape { capacity: self.capacity as int, slots: self.slots as int, slab: self.slab as int, id: self.id@ }
    }

    pub(super) open spec fn capacity(self) -> int { self.shape().capacity }

    pub(super) open spec fn id(self) -> Loc { self.shape().id }

    /// Whether the block is a slot of this class.
    pub(super) open spec fn owns(self, block: Block) -> bool {
        block.origin matches Origin::Slot { class, .. } && class.value() == self
    }

    /// A new block for `size` bytes.
    pub(super) open spec fn gives(self, p: *mut u8, block: Block, size: usize) -> bool {
        block.valid() && block.at(p) && self.owns(block) && block.size() == size
    }

    const fn new(capacity: usize, slab: usize) -> (r: Self)
        requires 16 <= capacity <= 4096, capacity % 16 == 0, capacity + 32 <= slab <= 2731 * (capacity + 32) - 1,
        ensures r.capacity() == capacity,
    {
        let slots = slab / (capacity + SLOT_OFFSET);
        proof {
            let s = capacity + 32;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(slab as int, s);
            assert(0 < slots <= 2730 && slots * s <= slab) by (nonlinear_arith)
                requires slab == s * slots + slab as int % s, 0 <= slab as int % s < s, s <= slab <= 2731 * s - 1;
        }
        Self::configured(capacity, slots, slab, false)
    }

    #[inline(always)]
    const fn configured(capacity: usize, slots: usize, slab: usize, trim: bool) -> (r: Self)
        requires
            16 <= capacity, capacity % 16 == 0, 0 < slots <= 2730, slots * (capacity + 32) <= slab,
        ensures r.capacity() == capacity,
    {
        assert(capacity + 32 <= slab) by (nonlinear_arith) requires 0 < slots, slots * (capacity + 32) <= slab;
        let tracked (deeds, _) = GhostMapAuth::new(Map::<usize, *mut u8>::empty());
        let ghost shape = Shape { capacity: capacity as int, slots: slots as int, slab: slab as int, id: deeds.id() };
        Self {
            guarded: Guarded::new(State::empty(Ghost(shape), Tracked(deeds)), Ghost(shape)),
            capacity,
            slots,
            slab,
            trim,
            id: Ghost(shape.id),
        }
    }

    #[inline(always)]
    pub(super) fn room(&self) -> (r: usize)
        ensures r == self.capacity(),
    {
        self.capacity
    }

    pub(super) fn acquire(&'static self, size: usize, spread: &AtomicUsize) -> (r: Option<(*mut u8, Tracked<Block>)>)
        requires size <= self.capacity(),
        ensures r matches Some(b) ==> self.gives(b.0, b.1@, size),
    {
        proof { use_type_invariant(self); }
        let state = self.guarded.enter(Some(spread));
        let r = state.take(self, size);
        self.guarded.leave(state);
        r
    }

    #[inline(always)]
    pub(super) fn release(&self, data: *mut u8, Tracked(block): Tracked<Block>)
        requires self.owns(block), block.valid(), block.at(data),
    {
        proof { use_type_invariant(self); }
        let state = self.guarded.enter(None);
        state.put(self, data, Tracked(block));
        self.guarded.leave(state);
    }
}

/// Where a class is, and the right to read it, which a reference is.
#[verifier::external_body]
#[inline(always)]
fn address(class: &'static Class) -> (r: (*const Class, Tracked<&'static PointsTo<Class>>))
    ensures r.1@.ptr() == r.0, r.1@.is_init(), r.1@.value() == *class,
{
    (ptr::from_ref(class), Tracked::assume_new())
}

exec static CLASSES: [Class; 9]
    ensures forall|i: int| 0 <= i < 9 ==> (#[trigger] CLASSES[i]).capacity() == capacity_for(i),
{
    [
        Class::new(16, SMALL_SLAB),
        Class::new(32, SMALL_SLAB),
        Class::new(64, SMALL_SLAB),
        Class::new(128, SMALL_SLAB),
        Class::new(256, SMALL_SLAB),
        Class::new(512, BURST_SLAB),
        Class::new(1024, SMALL_SLAB),
        Class::new(2048, SMALL_SLAB),
        Class::new(4096, SMALL_SLAB),
    ]
}

// The primary class remains the same fast path and unchanging owner address.
// Extra descriptors have process lifetime. A descriptor's anonymous payload can
// be released under the individual class lock once the proved slot set is empty.
const BANKS: usize = 128;

/// The place of a class that is made when it is needed, and then stays.
#[verifier::external_body]
struct Berth(AtomicPtr<Class>);

impl Berth {
    uninterp spec fn capacity(self) -> int;

    /// The class, if it was made.
    #[verifier::external_body]
    #[inline(always)]
    fn look(&self) -> (r: Option<&'static Class>)
        ensures r matches Some(c) ==> c.capacity() == self.capacity(),
    {
        let p = self.0.load(Ordering::Acquire);
        // SAFETY: only `fill` stores here, after the class was written.
        if p.is_null() { None } else { Some(unsafe { &*p }) }
    }

    #[verifier::external_body]
    #[inline(always)]
    fn fill(&self, class: &'static Class)
        requires class.capacity() == self.capacity(),
    {
        self.0.store(ptr::from_ref(class).cast_mut(), Ordering::Release);
    }
}

struct Tier {
    hot: [AtomicUsize; 4],
    extra: [Berth; BANKS - 1],
}

impl Tier {
    spec fn serves(self, capacity: int) -> bool {
        forall|i: int| 0 <= i < 127 ==> (#[trigger] self.extra[i]).capacity() == capacity
    }

    #[verifier::external_body]
    const fn new(Ghost(_capacity): Ghost<int>) -> (r: Self)
        ensures r.serves(_capacity),
    {
        Self {
            hot: [AtomicUsize::new(0), AtomicUsize::new(1), AtomicUsize::new(2), AtomicUsize::new(3)],
            extra: [const { Berth(AtomicPtr::new(ptr::null_mut())) }; BANKS - 1],
        }
    }
}

exec static TIERS: [Tier; 9]
    ensures forall|i: int| 0 <= i < 9 ==> (#[trigger] TIERS[i]).serves(capacity_for(i)),
{
    [
        Tier::new(Ghost(capacity_for(0))),
        Tier::new(Ghost(capacity_for(1))),
        Tier::new(Ghost(capacity_for(2))),
        Tier::new(Ghost(capacity_for(3))),
        Tier::new(Ghost(capacity_for(4))),
        Tier::new(Ghost(capacity_for(5))),
        Tier::new(Ghost(capacity_for(6))),
        Tier::new(Ghost(capacity_for(7))),
        Tier::new(Ghost(capacity_for(8))),
    ]
}

#[inline(never)]
fn fresh(t: &Tier, bank: usize, primary: &Class) -> (r: Option<&'static Class>)
    requires t.serves(primary.capacity()),
    ensures r matches Some(c) ==> c.capacity() == primary.capacity(),
{
    if bank == 0 || bank >= BANKS { return None; }
    let cell = &t.extra[bank - 1];
    if let Some(c) = cell.look() { return Some(c); }
    // Only publication of a previously absent descriptor uses this gate. A fork
    // cannot see an in-progress descriptor mapping or a newly published owner
    // omitted from its lock inventory. Existing allocation/free never takes it.
    gate().acquire();
    let result = publish(cell, primary, bank, t.hot[0].load(Ordering::Relaxed) >= BANKS);
    gate().release();
    result
}

global layout Class is size == 5528, align == 8;

fn publish(cell: &Berth, primary: &Class, bank: usize, spread: bool) -> (r: Option<&'static Class>)
    requires cell.capacity() == primary.capacity(),
    ensures r matches Some(c) ==> c.capacity() == primary.capacity(),
{
    if let Some(c) = cell.look() { return Some(c); }
    // The Linux allocator rounds arbitrary lengths to native pages. Metadata is
    // in a separate mapping from payloads, never indexed by a caller-provided ID.
    let Ok((base, Tracked(mapping))) = map(size_of::<Class>()) else { return None; };
    proof { use_type_invariant(primary); }
    let tracked mut right = mapping.bytes.into_value::<Class>(base@.addr);
    let class = base as *mut Class;
    ptr_mut_write(class, Tracked(&mut right),
        Class::configured(primary.capacity, primary.slots, primary.slab, pool_logic::stripe_trim(bank, spread)));
    let tracked right: &'static PointsTo<Class> = vstd::modes::tracked_static_ref(right);
    let class = ptr_ref(class, Tracked(right));
    cell.fill(class);
    Some(class)
}

#[inline(always)]
fn save_hint(cell: &AtomicUsize, lane: usize, tagged: usize, b: usize)
    requires b < 128,
{
    if lane == 0 {
        let _ = cell.compare_exchange(tagged, pool_logic::hint_word(tagged, b), Ordering::Relaxed, Ordering::Relaxed);
    } else {
        cell.store(b, Ordering::Relaxed);
    }
}

/// A slot for `size` bytes, if that is small and there is room.
pub(super) fn acquire(size: usize) -> (r: Option<(*mut u8, Tracked<Block>)>)
    ensures r matches Some(b) ==> b.1@.valid() && b.1@.at(b.0) && b.1@.size() == size && b.1@.origin is Slot,
{
    let Some(index) = pool_logic::route(size) else { return None; };
    let class = &CLASSES[index];
    let tier = &TIERS[index];
    let tagged = tier.hot[0].load(Ordering::Relaxed);
    if tagged == 0 {
        if let Some(p) = class.acquire(size, &tier.hot[0]) { return Some(p); }
    }
    search(size, class, tier, tagged)
}

#[inline(never)]
fn search(size: usize, class: &'static Class, tier: &Tier, tagged: usize) -> (r: Option<(*mut u8, Tracked<Block>)>)
    requires size <= class.capacity(), tier.serves(class.capacity()),
    ensures r matches Some(b) ==> b.1@.valid() && b.1@.at(b.0) && b.1@.size() == size && b.1@.origin is Slot,
{
    let lane = if tagged >= BANKS { pool_logic::stripe_lane(task()) } else { 0 };
    let hint = &tier.hot[lane];
    let hot = if lane == 0 { pool_logic::hint_bank(tagged) } else { hint.load(Ordering::Relaxed) };
    let count = pool_logic::bank_count(class.capacity);
    if hot >= count { return None; }
    let mut vacant = None;
    let mut step = if tagged == 0 { 1 } else { 0 };
    while step < count
        invariant
            size <= class.capacity(), tier.serves(class.capacity()), hot < count, count == 32 || count == 128, lane < 4,
            vacant matches Some(b) ==> 0 < b < count,
        decreases count - step,
    {
        let b = pool_logic::bank_index(hot, step, count);
        let first = step == 0;
        step += 1;
        // Never so, but the compiler does not know it.
        if b >= BANKS { return None; }
        let c = if b == 0 {
            class
        } else if let Some(c) = tier.extra[b - 1].look() {
            c
        } else {
            if b == lane && first {
                if let Some(c) = fresh(tier, b, class) {
                    if let Some(p) = c.acquire(size, &tier.hot[0]) { return Some(p); }
                }
            }
            if vacant.is_none() { vacant = Some(b); }
            continue;
        };
        if let Some(p) = c.acquire(size, &tier.hot[0]) {
            if b != hot { save_hint(hint, lane, tagged, b); }
            return Some(p);
        }
    }
    let Some(b) = vacant else { return None; };
    let Some(c) = fresh(tier, b, class) else { return None; };
    let Some(p) = c.acquire(size, &tier.hot[0]) else { return None; };
    save_hint(hint, lane, tagged, b);
    Some(p)
}

#[verifier::external_body]
#[inline(always)]
fn gate() -> &'static Lock {
    &PUBLISH
}

/// The id of this thread. Any number will do: different live tasks may
/// collide, and no caller-visible state or free route depends on this hint.
#[verifier::external_body]
#[inline(always)]
fn task() -> u32 {
    // FS:48 is the native TCB's kernel task id (refreshed by ordinary fork).
    let tid: u32;
    // SAFETY: the runtime sets the thread register before anything allocates.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("mov {0:e}, fs:[48]",out(reg)tid,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tid = crate::arch::thread_record().add(48).cast::<u32>().read_volatile() as _;
        }
    }
    tid
}

}

// SAFETY: the lock is the only way to the state.
unsafe impl Sync for Guarded {}

// No normal operation nests a Class lock inside another. Only fork holds the
// publication lock and arbitrarily many classes. The child inherits those
// locks owned by its sole surviving thread, with a complete stable inventory.
#[inline(never)]
fn visit(class: usize, bank: usize, acquire: bool) {
    let c = if bank == 0 {
        CLASSES.get(class)
    } else {
        TIERS
            .get(class)
            .and_then(|t| t.extra.get(bank - 1))
            .and_then(Berth::look)
    };
    if let Some(c) = c {
        if acquire {
            #[cfg(velc_allocator_fork_probe)]
            if c.guarded.locked.held() {
                unsafe {
                    __test_fork_class_blocked();
                }
            }
            c.guarded.locked.acquire();
        } else {
            c.guarded.locked.release();
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn __velc_alloc_fork_gate(acquire: bool) {
    if cfg!(velc_mmap_only) {
        return;
    }
    if acquire {
        PUBLISH.acquire();
    }
    let mut step = 0;
    while let Some((class, bank)) = pool_logic::fork_coordinate(step, acquire) {
        visit(class, bank, acquire);
        step += 1;
    }
    if !acquire {
        PUBLISH.release();
    }
}
core::arch::global_asm!(".hidden __velc_alloc_fork_gate");

#[path = "../../velc-lock/src/lib.rs"]
mod sleeping;
use sleeping::Lock;

#[cfg(kani)]
#[path = "../../../verification/bounded/alloc.rs"]
mod bounded;
