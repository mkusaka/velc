# 0049: Temporal proofs over shipped synchronization steps

**2026-12-31 · Adopted**

The Verus invariants restrict individual atomic and futex operations. They
do not by themselves imply that a pending operation makes progress. Keep
verus-tla as a proof-only dependency and use the same step predicates in
temporal models. The code invariant must justify model restrictions such
as the absence of readers on a once control.

The upstream default branch and the existing pin both resolve to
`ff97d67bd2dd1e3f277dbf182d4c907aa7b0eee8`. The MIT licence and the README
at that revision were checked. The HTTPS source archive used for comparison
had SHA-256 `4029d04ac2ac78bf94dd99a0bea9b98accd77aa80344187c17817f7ac3902864`.
No update or vendoring is needed. The library has WF1, ranking rules and a
strong-fairness predicate, but no SF1 rule. Use WF1 for continuously enabled
steps, and add a checked rule only if a later proof needs it.

Run `python3 verification/liveness.py --verus DIR --tla DIR --out DIR`.
A proof applies to unbounded model runs under its stated premises; it
cannot establish that C callers, callbacks, or the kernel satisfy those
premises. The wrong versions must be rejected by Verus, not by timeouts.
The first extension uses WF1 to show that a still-demanded once retries
and that after the last cancellation it reaches done and drains the futex
queue. It does not identify or prove a return for an individual waiter.
The [AArch64 run](https://github.com/mkusaka/velc/actions/runs/52850776748)
verified 145 library items, 6 models and 29 wrong versions in 76.5 seconds
(two visible CPUs, four workers). All three omissions of once fairness
failed at their corresponding WF1 obligations. The original core
transition relation is unchanged. The shared code now checks that each
recorded state is in the client's word view. The
[base/head comparison](https://github.com/mkusaka/velc/actions/runs/52851370124)
found identical thread_sync_extra and dependent-crate objects on both CPUs.

Revisit the pin when upstream adds a needed rule or compatibility fix.
