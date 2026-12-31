# 0065: Carry the allocator's cell right without replacing its reference

**2026-12-31 · Adopted**

## Context

An allocator class must see the state left by the preceding owner. The
signed lock already transfers a unique storage slot at an acquire/release
handoff, but the old `Guarded::open` assumed that the acquired key yielded a
valid state. The shipped objects must be byte-identical on both targets.

## Trials and decision

A typed `Pocket` binds a cell right to the lock's slot. We first tried keeping
a vstd `PCell` permission there and borrowing from it in `Hold::state_mut`.
Verus checked the permissions, but the Arm allocator object differed from the
baseline: LLVM grew `__velc_realloc` from 356 to 364 bytes. This was an object
comparison failure, not a demonstrated change in allocator behavior.

Keep the existing `UnsafeCell` and the `&mut State` in `Hold`. Check the
pocket, slot and phase changes in Verus. The trusted bridge now initializes
one cell right, turns it into the same exclusive reference as before, and
converts the ended reference back into the right for its final value. It no
longer asserts that lock acquisition makes the class invariant hold. A loan
cannot be used in place of the cell right when giving back the slot.

This splits a higher-level assumption into ordinary cell operations. It adds
one external body relative to the allocator baseline; the acquire/release
contract is already isolated in the signed atomic operations. A future
byte-identical `PCell` implementation could remove these raw operations.
The independent `Drawer` and `Berth` publications are unchanged.

The slot tag is erased but its `Ghost` wrapper is not an FFI type. Preserve
`Lock`'s checked layout and import the gettext symbol as its `AtomicI32` word,
using the same `Lock::from_word` conversion as other shared lock words. The
first x86-64 archive build rejected importing the wrapper directly.

## Evidence

The local Arm checks for the retained implementation verify base, lock and
alloc in 26.85 s with three jobs (165, 103 and 141 verified items) and compare
both lock and allocator objects, byte for byte, with the integration baseline
`1b8880a0410a9c319c036b73342a0aaef341025a3023010e9531b79976000a39`.
Run 52863025336 did the x86-64 comparison for the signed-slot precursor
`3212a42498059c16175c8808dfff8812938ff636099d381b091ff7f3609a6ca0`.
Runs 52867307372 (x86-64) and 52868009210 (AArch64) matched the lock,
allocator, and 13 consuming objects at `85bd35db` against the integration
baseline. Those comparisons did not directly compare the stdio object.
Runs 52867312216 and 52868009210 each passed 2,000 `guarded_state` cases
and rejected a version that skipped the actual release.
