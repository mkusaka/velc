# 0017: Prove model progress with verus-tla

**2026-12-27 · Adopted**

**Context.** Owning a lock correctly and recording a wakeup debt are safety
properties; they do not entail that any thread eventually runs and proceeds.

**Tried and found.** `sem`, `lock`, `crowd`, `mutex` and `door` use the live
units' step relations rather than an independent transition table. The proofs
connect runtime ghost histories to run prefixes and show progress of the
model with named scheduling premises. Chosen wrong versions are refused.

**Good.** The same state transitions support a different question from the
safety proof. The library is a proof dependency, not a shipped dependency.

**Bad.** Fairness and the code getting to the modeled actions are premises;
this is not termination of the C call or freedom from starvation for a
particular waiter. Whole protocols can span more than these models.

**Decision.** Use pinned verus-tla for progress of models tied to shipped
steps; keep the model, refinement scope and fairness explicit.

**Revisit if** a new model closes a named progress gap and demonstrates the
connection to executing transitions and a failing counterpart.

**Evidence.** [Progress runner](../../verification/liveness.py),
[code/model relation](../assumptions.md#what-ties-the-code-to-the-models),
[scheduling premises](../assumptions.md#scheduling), commit `7921a609`.
