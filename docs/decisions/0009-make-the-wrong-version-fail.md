# 0009: Make the wrong version fail

**2026-12-31 · Adopted**

**Context.** A verifier may accept both the correct code and a wrong version
when a contract is weak, vacuous or attached to the wrong path.

**Tried and found.** Selected mutants run with passing controls; the automated
mutation survey also removes clauses or changes bodies to see which proof or
unit test notices. An orders test was tightened to read the first panic:
secondary unwinding panics are not evidence for the intended assertion.

**Good.** A named failing obligation makes a proof, model or test falsifiable;
survivors show where an added assertion or independent test may matter.

**Bad.** An unrelated compile error, precondition or timeout does not count.
Some ownership controls intentionally fail compilation; require the specified
error. A survivor may be equivalent, or a deleted clause irrelevant to the caller.
Finite mutants cannot show completeness.

**Decision.** Require an intended negative control and a passing original.
Reject unexpected diagnostics. Keep chosen controls gating CI; report
survey survivors separately and explain equivalence where established.

**Revisit if** the control no longer reaches the changed property or no
longer isolates its failure; replace it rather than accepting another error.

**Evidence.** [Wrong versions](../../verification/README.md#wrong-versions-made-by-rule),
[chosen mutants](../../verification/mutants.py), [orders runner](../../verification/orders.py),
[scheduled survey](../../.github/workflows/mutation.yml), first-panic change
`f42338a5` and location-format follow-up `57d3bfe0`.
