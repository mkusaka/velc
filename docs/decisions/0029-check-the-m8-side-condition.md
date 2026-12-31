# 0029: Check the M8 side condition in code

**2026-12-28 · Adopted**

**Context.** Protocol proofs of several atomic words need a common order.
Verus can check a thread's obligations but cannot establish the machine rule
from a stronger language model the machine does not implement.

**Tried and found.** The first litmus search filtered executions by the same
contracts it was supposed to justify; it also initially left out kernel
comparisons. The revised bounded search included these cases and found that
the weaker rules were insufficient. `Eyes` track adrift words through a call,
and `ready` constrains writes. `comer` promises that nothing is adrift at the
boundary. It is intended once per C call, at the entry or an approved helper;
the checker restricts sites and rejects a second use in one function. The
bounded search still leaves out failed exchanges and other documented behavior.

**Good.** A proof checks each participating thread's side condition rather
than leaving every site to inspection. Weaker-rule controls show why the
condition and kernel edge matter.

**Bad.** Common ordering under the condition remains a machine and compiler
assumption. The start of a call still needs a premise; the test is not a
proof for arbitrary program sizes.

**Decision.** Keep the checked side condition, bounded litmus search and
instruction audit. Keep the named machine assumption and the
[view-library refusal](0011-keep-view-library-experimental.md) separate.

**Revisit if** a sound model proves the cross-word ordering or a target's
compiler starts emitting weaker instructions on these paths.

**Evidence.** [Weak memory](../weak-memory.md), [M8](../assumptions.md#memory),
[litmus](../../verification/weak/litmus.py), [site checker](../../verification/static.py),
commits `1674094a`, `06d910aa`.
