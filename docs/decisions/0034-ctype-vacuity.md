# 0034: Check ctype contracts for vacuity with concrete witnesses

**2026-12-31 · Adopted**

Verus can accept a body when its precondition is impossible or its postcondition
says nothing. The existing proof of each ctype body did not test either failure.

We tried three checks on the 30 scalar entries in `velc-ctype/src/lib.rs`
(16 plain, 14 `_l`): verify a call with `c = 0`, prepend `false` to the ensures
in a separate verification, and replace the body with a return of 2 under the
original contract. The latter two must fail with a postcondition error. The
locale implementations ignore their locale, so null witnesses their Rust
contract, not a valid POSIX locale or a call through the alias ABI.
The contradictory `requires false` control rejected the call but accepted both
mutants. With the original satisfiable requires, making the ensures a tautology
admitted the bad result while `ensures false` was still rejected. A type error
or a resource-limit error does not count as refusal.

All 30 definitions passed on each Linux CPU. With at most four verifier processes,
the trial took 34.6 seconds on x86-64 and 114.6 seconds on AArch64, excluding tool
setup. The pinned release is Verus `0.2026.12.27.fb52791` (MIT).

Keep `verification/vacuity.py` as an on-demand check for ctype. It gets a concrete
witness without asking Z3 to find a model of Verus's quantified background. It
re-verifies the module for each separate mutation, making it too expensive to
scale this way. These witnesses do not cover tracked state, other components,
each conjunct of a postcondition, or separate machine-code entry points for weak
aliases. The compatibility exports and helpers in `table.rs` are not mutated.
A wider check should reuse verification contexts and report entries it cannot
check rather than taking timeouts or unproved assertions as witnesses.

Evidence: `ce17b4142e01100d25df039998783ca91b87cc0e38d8e0c2aeb43d692f658c23`,
[work run 52848223899](https://github.com/mkusaka/velc/actions/runs/52848223899).
