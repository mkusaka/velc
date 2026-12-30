# 0031: Defer PCell state behind the lock

**2026-12-28 · Deferred**

**Context.** `Locked` trusts the association between the lock right and the
state it guards. An invariant holding the allocation right could narrow it.

**Tried and found.** Put a vstd `PCell` permission in the lock invariant.
Seven items verified and eight wrong versions were refused. Trust moved
from three operations on guarded data to two fixed-order operations on the
lock word. Ordinary rustc rejected the trial's trait implementation after
proof erasure, so there is no paired object result.

**Good.** Makes the data permission explicit in the invariant and shows
which acquire and release operations have to carry it.

**Bad.** The generalized exchange cannot transfer the right for an arbitrary
order. The trial also lacks a production constant initialization path and
no longer compiles under both front ends as written.

**Decision.** Keep the trial as a possible proof refinement, not a
production replacement for `Locked`.

**Revisit if** fixed-order transfer, const initialization and two-compiler
object comparison work together without widening trust.

**Evidence.** [PCell trial](../porting/proof-libraries.md#a-pcell-of-vstd-for-the-state-behind-a-lock-works-not-used-yet),
[current `Locked`](../../crates/velc-lock/src/locked.rs), commit `8173218c`.
