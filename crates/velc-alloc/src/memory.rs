//! Memory that the kernel gave to the allocator, and the right to it.
//!
//! `Bytes` is the right to some bytes. There is one right for each byte, so two
//! blocks that both have theirs cannot overlap, and what is unmapped is used by
//! nobody. Rights are made from nothing only by `map`, and by `remap` in `block.rs`, and all that
//! is trusted here is what the kernel does and what a copy does.
use core::ffi::c_int;
use core::ptr;
#[cfg(verus_keep_ghost)]
use vstd::layout::{align_of, size_of};
use vstd::prelude::*;
use vstd::raw_ptr::PointsToRaw;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::{PointsTo, Provenance};

verus! {

/// Stands in front of every block.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Header {
    /// The mapping, or the class of a slot.
    pub(super) base: *mut u8,
    /// A multiple of 4096 for a mapping; otherwise the slot stride, including its header.
    pub(super) mapped_len: usize,
    pub(super) requested: usize,
}

global layout Header is size == 24, align == 8;

/// The right to some bytes, and what they hold. None is a byte without a value.
#[allow(dead_code)] // No field exists at run time.
pub(super) tracked struct Bytes {
    raw: PointsToRaw,
    ghost holds: spec_fn(int) -> Option<u8>,
}

impl Bytes {
    pub(super) closed spec fn has(self, a: int) -> bool { self.raw.dom().contains(a) }

    pub(super) closed spec fn provenance(self) -> Provenance { self.raw.provenance() }

    pub(super) closed spec fn byte(self, a: int) -> Option<u8> { (self.holds)(a) }

    /// Exactly the `n` bytes from address `start`.
    pub(super) open spec fn is(self, start: int, n: int, from: Provenance) -> bool {
        self.provenance() == from && forall|a: int| #[trigger] self.has(a) <==> start <= a < start + n
    }

    pub(super) proof fn split(tracked self, start: int, n: int) -> (tracked r: (Bytes, Bytes))
        requires 0 <= n, forall|a: int| start <= a < start + n ==> #[trigger] self.has(a),
        ensures
            r.0.is(start, n, self.provenance()), r.1.provenance() == self.provenance(),
            forall|a: int| #[trigger] r.1.has(a) <==> self.has(a) && !(start <= a < start + n),
            forall|a: int| #[trigger] r.0.byte(a) == self.byte(a),
            forall|a: int| #[trigger] r.1.byte(a) == self.byte(a),
    {
        let range = Set::<int>::range(start, start + n);
        assert forall|a: int| #[trigger] range.contains(a) implies self.raw.dom().contains(a) by { assert(self.has(a)); }
        let tracked (part, rest) = self.raw.split(range);
        (Bytes { raw: part, holds: self.holds }, Bytes { raw: rest, holds: self.holds })
    }

    pub(super) proof fn join(tracked self, tracked other: Bytes) -> (tracked r: Bytes)
        requires self.provenance() == other.provenance(),
        ensures
            r.provenance() == self.provenance(),
            forall|a: int| #[trigger] r.has(a) <==> self.has(a) || other.has(a),
            forall|a: int| #[trigger] r.byte(a) == if self.has(a) { self.byte(a) } else { other.byte(a) },
    {
        let holds = |a: int| if self.has(a) { self.byte(a) } else { other.byte(a) };
        let tracked raw = self.raw.join(other.raw);
        Bytes { raw, holds }
    }

    /// No byte has two rights.
    pub(super) proof fn apart(tracked self, tracked other: Bytes, a: int)
        requires 0 < a <= usize::MAX,
        ensures !(self.has(a) && other.has(a)),
    {
        if self.has(a) && other.has(a) {
            broadcast use {vstd::layout::layout_of_primitives, vstd::layout::align_of_u8};
            let tracked (one, _) = self.split(a, 1);
            let tracked (two, _) = other.split(a, 1);
            let tracked mut one = one.into_value::<u8>(a as usize);
            let tracked two = two.into_value::<u8>(a as usize);
            one.is_disjoint(&two);
        }
    }

    /// The permission for all of them, without their values.
    pub(super) proof fn plain(tracked self, start: int, n: int) -> (tracked r: PointsToRaw)
        requires 0 <= n, self.is(start, n, self.provenance()),
        ensures r.is_range(start, n), r.provenance() == self.provenance(),
    {
        assert forall|a: int| self.raw.dom().contains(a) <==> start <= a < start + n by {
            assert(self.has(a) <==> start <= a < start + n);
        }
        self.raw
    }

    pub(super) proof fn unknown(tracked raw: PointsToRaw) -> (tracked r: Bytes)
        ensures
            r.provenance() == raw.provenance(),
            forall|a: int| #[trigger] r.has(a) <==> raw.dom().contains(a),
    {
        Bytes { raw, holds: |a: int| None }
    }

    pub(super) proof fn into_header(tracked self, start: usize) -> (tracked r: PointsTo<Header>)
        requires self.is(start as int, 24, self.provenance()), start % 8 == 0,
        ensures r.ptr()@.addr == start, r.ptr()@.provenance == self.provenance(), r.is_uninit(),
    {
        assert(self.raw.dom() =~= Set::<int>::range(start as int, start + 24)) by {
            assert forall|a: int| self.raw.dom().contains(a) <==> start <= a < start + 24 by {
                assert(self.has(a) <==> start <= a < start + 24);
            }
        }
        self.raw.into_typed::<Header>(start)
    }

    pub(super) proof fn of_header(tracked p: PointsTo<Header>) -> (tracked r: Bytes)
        ensures r.is(p.ptr()@.addr as int, 24, p.ptr()@.provenance),
    {
        let tracked mut p = p;
        p.leak_contents();
        let tracked raw = p.into_raw();
        assert(raw.dom() =~= Set::<int>::range(p.ptr()@.addr as int, p.ptr()@.addr + 24));
        Bytes { raw, holds: |a: int| None }
    }

    /// The right to a value at the start of a mapping, for ever.
    pub(super) proof fn into_value<T>(tracked self, start: usize) -> (tracked r: PointsTo<T>)
        requires
            self.is(start as int, size_of::<T>() as int, self.provenance()), start != 0,
            start as int % align_of::<T>() as int == 0,
        ensures r.ptr()@.addr == start, r.ptr()@.provenance == self.provenance(), r.is_uninit(),
    {
        assert(self.raw.dom() =~= Set::<int>::range(start as int, start + size_of::<T>())) by {
            assert forall|a: int| self.raw.dom().contains(a) <==> start <= a < start + size_of::<T>() by {
                assert(self.has(a) <==> start <= a < start + size_of::<T>());
            }
        }
        self.raw.into_typed::<T>(start)
    }
}

/// One mapping of the kernel exists, with this start and the length that was
/// asked for. Only `unmap` and `remap` end it.
#[verifier::external_body]
#[allow(dead_code)]
pub(super) tracked struct Extent { no_copy: NoCopy }

impl Extent {
    pub(super) uninterp spec fn base(self) -> *mut u8;

    pub(super) uninterp spec fn len(self) -> int;

    /// What the kernel promises about the place. Pages have 4096 bytes or more.
    pub(super) open spec fn sound(self) -> bool {
        &&& self.base()@.addr != 0 && self.base()@.addr % 4096 == 0
        &&& 0 < self.len() && self.base()@.addr + self.len() <= usize::MAX
    }
}

/// The right to a whole mapping.
#[allow(dead_code)]
pub(super) tracked struct Mapping {
    pub(super) bytes: Bytes,
    pub(super) extent: Extent,
}

impl Mapping {
    pub(super) open spec fn whole(self, base: *mut u8, len: int) -> bool {
        &&& self.extent.base() == base && self.extent.len() == len && self.extent.sound()
        &&& self.bytes.is(base@.addr as int, len, base@.provenance)
    }

    pub(super) open spec fn zero(self) -> bool {
        forall|a: int| self.bytes.has(a) ==> #[trigger] self.bytes.byte(a) == Some(0u8)
    }
}

/// New memory, or the number of the error.
#[verifier::external_body]
pub(super) fn map(len: usize) -> (r: Result<(*mut u8, Tracked<Mapping>), c_int>)
    requires len > 0,
    ensures r matches Ok(m) ==> m.1@.whole(m.0, len as int) && m.1@.zero(),
{
    // SAFETY: mmap(NULL, len, READ|WRITE, PRIVATE|ANONYMOUS, -1, 0) changes no
    // memory that is in use.
    let ret: usize = unsafe {
        let result;
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!(
            "syscall", inlateout("rax") 9usize => result,
            in("rdi") 0usize, in("rsi") len, in("rdx") 3usize,
            in("r10") 0x22usize, in("r8") usize::MAX, in("r9") 0usize,
            lateout("rcx") _, lateout("r11") _, options(nostack),
        );
        #[cfg(target_arch = "aarch64")]
        {
            result = crate::arch::syscall(
                crate::arch::Word::word(9usize),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(len),
                crate::arch::Word::word(3usize),
                crate::arch::Word::word(0x22usize),
                crate::arch::Word::word(usize::MAX),
                crate::arch::Word::word(0usize),
            ) as _;
        }
        result
    };
    if ret >= usize::MAX - 4094 {
        Err(ret.wrapping_neg() as c_int)
    } else {
        Ok((ptr::with_exposed_provenance_mut(ret), Tracked::assume_new()))
    }
}

/// Give a whole mapping back to the kernel.
#[verifier::external_body]
pub(super) fn unmap(base: *mut u8, len: usize, Tracked(_mapping): Tracked<Mapping>)
    requires _mapping.whole(base, len as int),
{
    // SAFETY: exactly one mapping, of which nobody else has the right to a byte.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!(
            "syscall", inlateout("rax") 11usize => _,
            in("rdi") base, in("rsi") len, lateout("rcx") _, lateout("r11") _,
            options(nostack),
        );
        #[cfg(target_arch = "aarch64")]
        {
            let _ = crate::arch::syscall(
                crate::arch::Word::word(11usize),
                crate::arch::Word::word(base),
                crate::arch::Word::word(len),
                0,
                0,
                0,
                0,
            );
        }
    }
}

/// Zero the first `n` bytes at `p`.
#[verifier::external_body]
#[inline(always)]
pub(super) fn zero(p: *mut u8, n: usize, Tracked(bytes): Tracked<&mut Bytes>)
    requires
        old(bytes).provenance() == p@.provenance,
        forall|i: int| 0 <= i < n ==> #[trigger] old(bytes).has(p@.addr + i),
    ensures
        final(bytes).provenance() == old(bytes).provenance(),
        forall|a: int| #[trigger] final(bytes).has(a) <==> old(bytes).has(a),
        forall|i: int| 0 <= i < n ==> #[trigger] final(bytes).byte(p@.addr + i) == Some(0u8),
{
    // SAFETY: the caller has the right to these bytes.
    unsafe { p.write_bytes(0, n) };
}

/// Copy `n` bytes. The two rights show that the places do not overlap.
#[verifier::external_body]
#[inline(always)]
pub(super) fn copy(from: *mut u8, to: *mut u8, n: usize, Tracked(source): Tracked<&Bytes>, Tracked(target): Tracked<&mut Bytes>)
    requires
        source.provenance() == from@.provenance, old(target).provenance() == to@.provenance,
        forall|i: int| 0 <= i < n ==> #[trigger] source.has(from@.addr + i),
        forall|i: int| 0 <= i < n ==> #[trigger] old(target).has(to@.addr + i),
    ensures
        final(target).provenance() == old(target).provenance(),
        forall|a: int| #[trigger] final(target).has(a) <==> old(target).has(a),
        forall|i: int| 0 <= i < n ==> #[trigger] final(target).byte(to@.addr + i) == source.byte(from@.addr + i),
{
    // SAFETY: the caller has the right to both, so they are two ranges.
    unsafe { ptr::copy_nonoverlapping(from, to, n) };
}

}
