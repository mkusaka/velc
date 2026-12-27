//! The directories from the root of the walk to the file that it is at, as a list of
//! blocks of the C allocator. The ghost state has the right to each block.
use super::{heap, system::Dir};
use core::ptr::null_mut;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{Dealloc, PointsTo};
use vstd::{
    prelude::*,
    raw_ptr::{ptr_mut_read, ptr_mut_ref, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Held;

verus! {

#[cfg(target_arch = "x86_64")]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Stat {
    pub dev: u64,
    pub ino: u64,
    pub nlink: u64,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub pad: u32,
    pub remain: [u64; 13],
}

#[cfg(target_arch = "aarch64")]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Stat {
    pub dev: u64,
    pub ino: u64,
    pub mode: u32,
    pub nlink: u32,
    pub uid: u32,
    pub gid: u32,
    pub pad: u64,
    pub remain: [u64; 11],
}

impl Stat {
    #[inline(always)]
    pub fn new() -> Self {
        Stat {
            dev: 0,
            ino: 0,
            nlink: 0,
            mode: 0,
            uid: 0,
            gid: 0,
            pad: 0,
            #[cfg(target_arch = "x86_64")]
            remain: [0; 13],
            #[cfg(target_arch = "aarch64")]
            remain: [0; 11],
        }
    }
}

/// Where a file is. This does not change.
#[derive(Clone, Copy)]
pub struct Place {
    /// The length of its path, and where its name begins.
    pub len: usize,
    pub base: usize,
    pub level: i32,
    /// How many descriptors are left.
    pub budget: i32,
}

/// What the walk finds out about it.
pub struct State {
    pub metadata: Stat,
    pub typ: i32,
    pub entered: bool,
    pub cookie: Option<i64>,
    pub stream: Option<Dir>,
    pub pending: i32,
}

pub struct Frame {
    up: *mut Frame,
    place: Place,
    state: State,
}

#[cfg(target_arch = "aarch64")]
global layout Frame is size == 200, align == 8;
#[cfg(target_arch = "x86_64")]
global layout Frame is size == 216, align == 8;

/// The memory of a frame and the right to free it.
#[cfg(verus_keep_ghost)]
pub tracked struct Held {
    tracked cell: PointsTo<Frame>,
    tracked right: Dealloc,
}

#[cfg(verus_keep_ghost)]
impl Held {
    spec fn at(self) -> *mut Frame {
        self.cell.ptr()
    }

    spec fn wf(self) -> bool {
        &&& self.cell.is_init() && self.at()@.addr != 0
        &&& heap::frees(self.right, self.at(), heap::width::<Frame>())
        &&& self.cell.value().place.fits()
    }
}

impl Place {
    /// The path has room for it.
    pub open spec fn fits(self) -> bool {
        self.base <= self.len <= super::path::MAX
    }
}

pub struct Chain {
    top: *mut Frame,
    #[allow(dead_code)]
    held: Tracked<Map<int, Held>>,
    #[allow(dead_code)]
    depth: Ghost<int>,
}

impl Chain {
    spec fn frame(self, i: int) -> *mut Frame {
        if 0 < i { self.held@[i - 1].at() } else { null_mut() }
    }

    /// Frame `i` is one of the list, and names the one before it.
    spec fn linked(self, i: int) -> bool {
        &&& self.held@.dom().contains(i) && self.held@[i].wf()
        &&& self.held@[i].cell.value().up == self.frame(i)
    }

    pub closed spec fn wf(self) -> bool {
        &&& 0 <= self.depth@
        &&& forall|i: int| 0 <= i < self.depth@ ==> #[trigger] self.linked(i)
        &&& self.top == self.frame(self.depth@)
    }

    pub closed spec fn depth(self) -> int {
        self.depth@
    }

    /// The place of the innermost one.
    pub closed spec fn last(self) -> Place {
        self.held@[self.depth@ - 1].cell.value().place
    }

    #[inline(always)]
    pub fn new() -> (r: Self)
        ensures r.wf(), r.depth() == 0,
    {
        Self { top: null_mut(), held: Tracked(Map::tracked_empty()), depth: Ghost(0) }
    }

    #[inline(always)]
    pub fn empty(&self) -> (r: bool)
        requires self.wf(),
        ensures r == (self.depth() == 0), self.depth() >= 0,
    {
        assert(self.depth@ > 0 ==> self.linked(self.depth@ - 1));
        self.top.addr() == 0
    }

    /// One more file. False if there is no memory.
    pub fn push(&mut self, place: Place) -> (r: bool)
        requires old(self).wf(), place.fits(),
        ensures
            final(self).wf(), r ==> final(self).depth() == old(self).depth() + 1 && final(self).last() == place,
            !r ==> *final(self) == *old(self),
    {
        let (p, Tracked(memory)) = heap::fresh::<Frame>();
        if p.addr() == 0 {
            return false;
        }
        let tracked (mut cell, right) = memory.tracked_unwrap();
        ptr_mut_write(p, Tracked(&mut cell), Frame {
            up: self.top,
            place,
            state: State {
                metadata: Stat::new(), typ: 0, entered: false, cookie: None, stream: None, pending: 0,
            },
        });
        let ghost before = *self;
        self.top = p;
        proof {
            self.held.borrow_mut().tracked_insert(before.depth@, Held { cell, right });
            self.depth@ = before.depth@ + 1;
            assert forall|i: int| 0 <= i < self.depth@ implies #[trigger] self.linked(i) by {
                if i < before.depth@ { assert(before.linked(i)); }
                if 0 < i { assert(before.linked(i - 1)); }
            }
        }
        true
    }

    #[inline(always)]
    pub fn place(&self) -> (r: Place)
        requires self.wf(), self.depth() > 0,
        ensures r == self.last(), r.fits(),
    {
        assert(self.linked(self.depth@ - 1));
        ptr_ref(self.top, Tracked(&self.held.borrow().tracked_borrow(self.depth@ - 1).cell)).place
    }

    /// Whether nothing is above the innermost one.
    #[inline(always)]
    pub fn single(&self) -> (r: bool)
        requires self.wf(), self.depth() > 0,
        ensures r == (self.depth() == 1),
    {
        assert(self.linked(self.depth@ - 1));
        assert(self.depth@ > 1 ==> self.linked(self.depth@ - 2));
        ptr_ref(self.top, Tracked(&self.held.borrow().tracked_borrow(self.depth@ - 1).cell)).up.addr() == 0
    }

    #[inline(always)]
    pub fn state(&mut self) -> (r: &mut State)
        requires old(self).wf(), old(self).depth() > 0,
        ensures final(self).wf(), final(self).depth() == old(self).depth(), final(self).last() == old(self).last(),
    {
        let ghost k = self.depth@ - 1;
        assert(self.linked(k));
        // What holds for the others is needed for the chain that the borrow leaves.
        assert forall|i: int| #![trigger self.held@.dom().contains(i)] #![trigger self.held@[i]]
            0 <= i < self.depth@ implies self.linked(i) by {}
        let f = ptr_mut_ref(self.top, Tracked(&mut self.held.borrow_mut().tracked_borrow_mut(k).cell));
        &mut f.state
    }

    /// Whether a directory above the innermost file is this one.
    pub fn seen(&self, dev: u64, ino: u64) -> bool
        requires self.wf(), self.depth() > 0,
    {
        let ghost mut i = self.depth@ - 1;
        assert(self.linked(i));
        let mut p = ptr_ref(self.top, Tracked(&self.held.borrow().tracked_borrow(i).cell)).up;
        while p.addr() != 0
            invariant 0 <= i < self.depth@, self.wf(), p == self.frame(i),
            decreases i,
        {
            assert(0 < i);
            proof { i = i - 1; }
            assert(self.linked(i));
            let f = ptr_ref(p, Tracked(&self.held.borrow().tracked_borrow(i).cell));
            if super::identity(dev, ino, f.state.metadata.dev, f.state.metadata.ino) {
                return true;
            }
            p = f.up;
        }
        false
    }

    /// Closes and frees the innermost one. Returns the length of the path above it.
    pub fn pop(&mut self) -> (r: Option<usize>)
        requires old(self).wf(), old(self).depth() > 0,
        ensures
            final(self).wf(), final(self).depth() == old(self).depth() - 1,
            r is Some <==> final(self).depth() > 0,
            r matches Some(n) ==> n == final(self).last().len && final(self).last().fits(),
    {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        let ghost before = *self;
        assert(self.linked(self.depth@ - 1));
        let p = self.top;
        let tracked mut one = self.held.borrow_mut().tracked_remove(self.depth@ - 1);
        let frame = ptr_mut_read(p, Tracked(&mut one.cell));
        if let Some(d) = frame.state.stream {
            d.close();
        }
        let tracked Held { cell, right } = one;
        // SAFETY: this is the whole block with its right, and it has no value any more.
        unsafe { heap::release(p, Ghost(heap::width::<Frame>()), Tracked(cell.into_raw()), Tracked(right)) };
        self.top = frame.up;
        proof {
            self.depth@ = before.depth@ - 1;
            assert forall|i: int| 0 <= i < self.depth@ implies #[trigger] self.linked(i) by {
                assert(before.linked(i));
                if 0 < i { assert(before.linked(i - 1)); }
            }
            assert(before.depth@ > 1 ==> before.linked(before.depth@ - 2));
        }
        if self.empty() { None } else { Some(self.place().len) }
    }
}

}

#[cfg(target_arch = "aarch64")]
const _: () = assert!(
    size_of::<Stat>() == 128 && align_of::<Stat>() == 8 && core::mem::offset_of!(Stat, mode) == 16
);
#[cfg(target_arch = "x86_64")]
const _: () = assert!(
    size_of::<Stat>() == 144 && align_of::<Stat>() == 8 && core::mem::offset_of!(Stat, mode) == 24
);
