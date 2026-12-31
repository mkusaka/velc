# 0026: Bound allocator mapping reuse

**2026-12-30 · Adopted with a refused first probe**

**Context.** Repeated mapping and unmapping dominates some allocation
bursts. Reuse can trade idle mappings and contention for lower latency.

**Tried and found.** The first bounded-row trial sent all workers to the
same first probe. In the AArch64 trial, peer reuse improved but four
independent 8 KiB workers went from 85 to 190 ns per pair. Separating
probe starts removed that collision in later matched cases. A jump table
inside replaceable `free` also failed static replacement tests; the final
shared retirement path restored those tests.

**Good.** The retained bounded rows reduce mapping work in sampled bursts
while preserving distinct ownership and optional replacement behavior.

**Bad.** Rows can keep idle virtual and resident memory, and results depend
on workload and page size. Some old single-thread paths have slight costs.
There is no general pressure purge or universal speed win.

**Decision.** Keep bounded reuse with separated probe starts and shared
retirement. Do not take the colliding or unsplittable intermediate versions.
State idle bounds and pressure behavior in the allocator documentation.

**Revisit if** a different policy proves the same rights and improves the
matched single, independent-worker and peer cases without hiding idle cost.

**Evidence.** [Allocator](../../crates/velc-alloc/README.md),
[fixture](../../tests/allocator-map-reuse/README.md), commits `daa779cb`, `0e0a2c42`,
[failed timing trade 52650364732](https://github.com/mkusaka/velc/actions/runs/52650364732),
[replacement check 52664931152](https://github.com/mkusaka/velc/actions/runs/52664931152).
