# 0032: Keep proof-map attribution conservative

**2026-12-30 · Refused finer inference**

**Context.** The generated map reports what an entry reaches. A missed callee
can incorrectly raise the verdict even when the underlying proof is unchanged.

**Tried and found.** Finer module and receiver resolution was tried for the
ledger and map. It changed explanations without adding proofs and could drop
possible callees or raise a verdict incorrectly. The integration returned to
the conservative map, then included an additional parent-module candidate
for nested `super` imports.

**Good.** An extra candidate can under-credit a proof, rather than giving a
path credit it did not earn. This keeps the independent source and entry
checks meaningful.

**Bad.** Ambiguity can lower an otherwise justified rating. The map is not
a compiler and cannot alone establish that an anchor is live on both CPUs.

**Decision.** Do not infer away possible callees or caller obligations.
Prefer a conservative rating and require target-specific evidence to narrow
it. An attribution correction does not add a proof.

**Revisit if** independently checked resolution accounts for aliases, macros,
imports and both target surfaces without dropping reachable callees.

**Refined by** [calls from executable source](pending-proof-map-executable-calls.md),
which narrows only stated types and erased text.

**Evidence.** [Structure](../structure.md#vertical-slices),
[proof map tool](../../verification/proof_map.py), commits `16aa70f3`, `e2ac312a`.
