# 0016: Prove live atomic invariants with vstd

**2026-12-26 · Adopted**

**Context.** Checking a small locking decision does not show that every
atomic operation of the shipped routine preserves ownership and counts.

**Tried and found.** The semaphore, lock and mutex proofs put the word's
permission in a vstd invariant. Ghost history grows only by a step of the
associated model. Tracked shares carry ownership and wakeup debt across
steps, including contracted futex actions. A caller that produces no such
right cannot discharge the corresponding internal obligation.

**Good.** The safety claim applies across arbitrary interleavings that meet
the invariants and assumptions, not just the schedules in a test. The live
steps are reusable in the progress proofs.

**Bad.** The proof does not establish actual kernel semantics, machine
ordering or fairness. A proof of the word does not itself transfer access
to arbitrary plain memory behind it.

**Decision.** Verify the executing atomic transitions and name the vstd,
caller, memory and kernel assumptions. Keep progress and memory-order
checks separate, and do not silently assign meaning to a stale load.

**Revisit if** a sound permission or view extension can discharge a named
assumption while preserving the same C ABI and emitted objects.

**Evidence.** [Concurrent scope](../../verification/README.md#concurrent-code),
[code/model relation](../assumptions.md#what-ties-the-code-to-the-models),
commits `4e688bb8`, `0e961663`, `68ee1ac9`.
