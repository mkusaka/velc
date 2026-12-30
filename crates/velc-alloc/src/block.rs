//! A block of the program, and the right to it.
//!
//! A non-null result of malloc carries the unique right to its block. The entry
//! preconditions require that right for a non-null pointer: free consumes it,
//! realloc updates it on success and preserves it on failure, and the size query
//! only borrows it. Verified callers must supply it; a C caller promises it.
#[cfg(verus_keep_ghost)]
use super::blocks::{Own, owns};
use super::memory::{Bytes, Extent, Header, Mapping};
use super::pool::Class;
use core::ptr;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::Provenance;
use vstd::raw_ptr::{PointsTo, ptr_ref};
use vstd::resource::map::GhostPointsTo;

verus! {

broadcast use vstd::raw_ptr::group_raw_ptr_axioms;

#[allow(dead_code)]
pub(super) tracked enum Origin {
    /// The class has a deed for each slot that is not free: number and slab.
    Slot { class: &'static PointsTo<Class>, deed: GhostPointsTo<usize, *mut u8> },
    Own { extent: Extent },
}

#[allow(dead_code)]
pub(super) tracked struct Block {
    pub(super) head: PointsTo<Header>,
    /// What lies in front of the header and is not used.
    pub(super) front: Bytes,
    pub(super) room: Bytes,
    pub(super) origin: Origin,
}

impl Block {
    pub(super) open spec fn header(self) -> Header { self.head.value() }

    pub(super) open spec fn from(self) -> Provenance { self.head.ptr()@.provenance }

    /// The address that the program knows.
    pub(super) open spec fn start(self) -> int { self.head.ptr()@.addr + 24 }

    pub(super) open spec fn at(self, p: *mut u8) -> bool {
        p@.addr == self.start() && p@.provenance == self.from()
    }

    /// The length that the program asked for.
    pub(super) open spec fn size(self) -> int { self.header().requested as int }

    /// The length that there is.
    pub(super) open spec fn capacity(self) -> int {
        match self.origin {
            Origin::Slot { class, .. } => class.value().capacity(),
            Origin::Own { extent } => extent.base()@.addr + extent.len() - self.start(),
        }
    }

    pub(super) open spec fn byte(self, i: int) -> Option<u8> { self.room.byte(self.start() + i) }

    pub(super) open spec fn valid(self) -> bool {
        &&& self.sound()
        &&& self.room.is(self.start(), self.capacity(), self.from())
    }

    /// All but the room itself.
    pub(super) open spec fn sound(self) -> bool {
        &&& self.head.is_init() && self.start() % 16 == 0 && self.start() + self.capacity() <= usize::MAX
        &&& self.size() <= self.capacity()
        &&& match self.origin {
            Origin::Slot { class, deed } => {
                &&& class.is_init() && self.header().base == class.ptr() as *mut u8 && self.header().mapped_len == class.value().capacity() + 32
                &&& self.header().mapped_len % 4096 != 0 && self.header().mapped_len <= 4128
                &&& deed.id() == class.value().id()
                &&& deed.value()@.provenance == self.from()
                &&& self.start() == deed.value()@.addr + deed.key() * (class.value().capacity() + 32) + 32
                &&& self.front.is(self.start() - 32, 8, self.from())
            },
            Origin::Own { extent } => {
                &&& self.header().base == extent.base() && self.header().mapped_len == extent.len()
                &&& self.header().mapped_len % 4096 == 0
                &&& extent.sound() && extent.base()@.provenance == self.from()
                &&& extent.base()@.addr + 32 <= self.start()
                &&& self.front.is(extent.base()@.addr as int, self.start() - 24 - extent.base()@.addr, self.from())
            },
        }
    }

    pub(super) proof fn class(tracked &self) -> (tracked r: &'static PointsTo<Class>)
        requires self.origin is Slot,
        ensures r == self.origin->class,
    {
        match &self.origin {
            Origin::Slot { class, .. } => *class,
            Origin::Own { .. } => proof_from_false(),
        }
    }

    /// Take a block with a mapping of its own apart again.
    pub(super) proof fn whole(tracked self) -> (tracked r: Mapping)
        requires self.valid(), self.origin is Own,
        ensures r.whole(self.header().base, self.header().mapped_len as int),
    {
        let ghost base = self.header().base;
        let tracked Block { head, front, room, origin } = self;
        let tracked extent = match origin {
            Origin::Own { extent } => extent,
            Origin::Slot { .. } => proof_from_false(),
        };
        let tracked bytes = front.join(Bytes::of_header(head)).join(room);
        Mapping { bytes, extent }
    }
}

/// What belongs to a block besides the bytes that the program asked for.
#[cfg(verus_keep_ghost)]
pub tracked struct Rest {
    head: PointsTo<Header>,
    front: Bytes,
    /// From the end of these bytes to the end of the room.
    slack: Bytes,
    origin: Origin,
}

#[cfg(verus_keep_ghost)]
impl Rest {
    pub closed spec fn size(self) -> int { self.head.value().requested as int }

    /// With its bytes this is the block at `at`.
    pub closed spec fn frees(self, at: *mut u8) -> bool {
        let block = Block { head: self.head, front: self.front, room: self.slack, origin: self.origin };
        &&& block.sound() && block.at(at)
        &&& self.slack.is(block.start() + block.size(), block.capacity() - block.size(), block.from())
    }
}

impl Block {
    /// The block as another unit, or the program, gets it.
    pub(super) proof fn give(tracked self, at: *mut u8) -> (tracked r: Own)
        requires self.valid(), self.at(at),
        ensures owns(Some(r), at, self.size()),
    {
        let ghost (start, size) = (self.start(), self.size());
        let tracked Block { head, front, room, origin } = self;
        let tracked (asked, slack) = room.split(start, size);
        Own { bytes: asked.plain(start, size), rest: Rest { head, front, slack, origin } }
    }

    /// The block that comes back. Nothing is known about its bytes.
    pub(super) proof fn back(tracked own: Own, at: *mut u8) -> (tracked r: Block)
        requires owns(Some(own), at, own.size()),
        ensures r.valid(), r.at(at), r.size() == own.size(),
    {
        let tracked Own { bytes, rest: Rest { head, front, slack, origin } } = own;
        Block { head, front, room: Bytes::unknown(bytes).join(slack), origin }
    }
}

/// Two blocks that are alive at the same time do not overlap, and neither has the
/// header of the other in it.
pub(super) proof fn apart(tracked a: Block, tracked b: Block)
    requires a.valid(), b.valid(), a.capacity() > 0, b.capacity() > 0,
    ensures a.start() + a.capacity() <= b.start() - 24 || b.start() + b.capacity() <= a.start() - 24,
{
    let ghost (x, y) = (a, b);
    let tracked Block { head, room, .. } = a;
    let tracked left = room.join(Bytes::of_header(head));
    let tracked Block { head, room, .. } = b;
    let tracked right = room.join(Bytes::of_header(head));
    if !(x.start() + x.capacity() <= y.start() - 24 || y.start() + y.capacity() <= x.start() - 24) {
        left.apart(right, if x.start() > y.start() { x.start() - 24 } else { y.start() - 24 });
    }
}

/// Where the header of a block is.
#[inline(always)]
pub(super) fn header_of(p: *mut u8, Tracked(block): Tracked<&Block>) -> (r: *mut Header)
    requires block.valid(), block.at(p),
    ensures r == block.head.ptr(),
{
    p.with_addr(p.addr() - 24) as *mut Header
}

/// The header of a block.
#[inline(always)]
pub(super) fn describe(p: *mut u8, Tracked(block): Tracked<&Block>) -> (r: &Header)
    requires block.valid(), block.at(p),
    ensures *r == block.header(),
{
    ptr_ref(header_of(p, Tracked(block)), Tracked(&block.head))
}

/// The class of a slot.
#[inline(always)]
pub(super) fn owner(h: Header, Tracked(block): Tracked<&Block>) -> (r: &'static Class)
    requires block.valid(), h == block.header(), h.mapped_len % 4096 != 0,
    ensures block.origin is Slot, *r == (block.origin->class).value(),
{
    ptr_ref(h.base as *const Class, Tracked(block.class()))
}

/// The start of a new mapping of the kernel becomes a block. Its header has no
/// value yet.
pub(super) proof fn carve(tracked bytes: Bytes, start: int, from: int, end: int)
    -> (tracked r: (PointsTo<Header>, Bytes, Bytes))
    requires
        bytes.is(start, end - start, bytes.provenance()), start <= from - 24, from <= end, 24 <= from <= usize::MAX, from % 8 == 0,
    ensures
        r.0.is_uninit(), r.0.ptr()@.addr == from - 24, r.0.ptr()@.provenance == bytes.provenance(),
        r.1.is(start, from - 24 - start, bytes.provenance()),
        r.2.is(from, end - from, bytes.provenance()),
        forall|a: int| #[trigger] r.2.byte(a) == bytes.byte(a),
{
    let tracked (front, rest) = bytes.split(start, from - 24 - start);
    let tracked (head, room) = rest.split(from - 24, 24);
    (head.into_header((from - 24) as usize), front, room)
}

/// mremap(base, old, new, MAYMOVE) for the mapping of a block. The bytes stay as
/// they are, at the same or another place. After an error nothing has changed.
#[verifier::external_body]
#[inline]
pub(super) fn remap(base: *mut u8, old: usize, new: usize, Tracked(block): Tracked<Block>)
    -> (r: Result<(*mut u8, Tracked<Mapping>), Tracked<Block>>)
    requires
        block.valid(), block.origin is Own, block.header().base == base, block.header().mapped_len == old,
        new > old, new % 4096 == 0,
    ensures
        r matches Err(b) ==> b@ == block,
        r matches Ok(m) ==> m.1@.whole(m.0, new as int)
            && forall|i: int| 0 <= i < block.capacity() ==>
                m.1@.bytes.byte(m.0@.addr + (block.start() - base@.addr) + i) == #[trigger] block.byte(i),
{
    let ret: usize;
    // SAFETY: a whole mapping, to which the caller has the only right.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("syscall", inlateout("rax") 25usize => ret, in("rdi") base, in("rsi") old, in("rdx") new,
            in("r10") 1usize, in("r8") 0usize, lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            ret = crate::arch::syscall(
                crate::arch::Word::word(25usize),
                crate::arch::Word::word(base),
                crate::arch::Word::word(old),
                crate::arch::Word::word(new),
                crate::arch::Word::word(1usize),
                crate::arch::Word::word(0usize),
                0,
            ) as _;
        }
    }
    if ret >= usize::MAX - 4094 {
        return Err(Tracked(block));
    }
    Ok((ptr::with_exposed_provenance_mut(ret), Tracked::assume_new()))
}

/// What the C caller of `free` and its like promises: null, or a block that this
/// allocator handed out and that was not given back since. Nobody uses it any more,
/// or has written in front of it.
pub(super) open spec fn returned(p: *mut u8, block: Option<Block>) -> bool {
    p@.addr != 0 ==> block is Some && block->0.valid() && block->0.at(p)
}

/// Hand a block to the C caller, who promises to give back only these.
#[inline(always)]
pub(super) fn hand_out(p: *mut u8, Tracked(block): Tracked<Option<Block>>) -> (r: *mut u8)
    requires p@.addr != 0 ==> block is Some && block->0.valid() && block->0.at(p),
    ensures r == p,
{
    p
}

}
