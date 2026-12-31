# 0019: Search memory orders with loom

**2026-12-26 · Adopted**

**Context.** The Verus protocol proofs do not all establish visibility of
ordinary memory from a previous owner, and a barrier's progress is not proved.

**Tried and found.** Run shipped lock paths with modeled atomics and futexes
under loom; the regular full-workflow job runs it on AArch64. Some two-thread
cases enumerate all schedules in their models;
other cases have preemption bounds. Weaker-order controls catch broken
handoffs, but loom has not distinguished every weaker mutex order from
what ships. It does not see a condition waiter's non-atomic list links.

**Good.** Makes particular visibility and wakeup assumptions testable;
reuses source instead of treating a separate state machine as execution.

**Bad.** It treats `SeqCst` as `AcqRel` here and cannot witness every
architecture-specific order. Passing bounded tests does not prove an
ordering is sufficient, necessary, or equivalent on both processors.

**Decision.** Keep loom as a bounded search and use the independent machine
litmus checks for the claims it cannot exercise. Record the actual harness
bounds and required failure for each control.

**Revisit if** a complementary model covers a missing behavior or larger
schedule, with measured CI cost and independently failing controls.

**Evidence.** [Orders runner](../../verification/orders.py),
[assumptions M3–M8](../assumptions.md#memory), commit `74f1f942`.
