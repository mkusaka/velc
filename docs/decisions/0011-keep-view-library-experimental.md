# 0011: Keep the view library experimental

**2026-12-28 · Refused for shipped proofs**

**Context.** A proof opening an invariant on an atomic word does not by
itself establish that the next owner sees the last owner's plain writes.

**Tried and found.** `At<T>` gave a right a view mark. A lock handoff and a
thread-start gate used it with release/acquire ordering. Weaker orders,
foreign thread knowledge and a missing record were refused. The trial
needed a happens-before axiom and did not prevent putting a bare permission
in an invariant. A full RC11 view logic would forbid cycles the compiler and
AArch64 may allow for relaxed operations; that assumption is not sound here.

**Good.** The trial ties ownership of plain data to observed ordering and
isolates the missing premise.

**Bad.** Retrofitting the lock's users would replace a tested assumption
with a similar axiom and still need review for bare rights. RC11's stronger
ordering would hide rather than discharge the machine premise.

**Decision.** Keep the example and its controls, but no shipped proof uses
it. Do not take RC11's cycle rule as an axiom. Retain the checked `Eyes`
conditions and the explicit machine assumption in the meantime.

**Revisit if** a sound extension makes rights unbypassable, works with the C
ABI and both targets, and demonstrably reduces trust.

**Evidence.** [Trial and recommendation](../weak-memory.md#trial-2-rights-that-go-with-a-view),
[checker](../../verification/weak/view/check.py), commit `2ae0d5df`.
