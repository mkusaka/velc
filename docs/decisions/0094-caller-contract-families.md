# 0094: Use concrete callers for scalar, stateful and void contracts

**2026-12-31 · Adopted**

Concrete calls fill gaps in the SMT replay and strengthen replay-only
witnesses. In scratch copies of the pinned native units, vstd allocations
supply the tracked slots for mutex, barrier, queue, AIO, terminal and clock-ID
calls. Empty, scalar and zero-length witnesses cover only the selected path.
The string group lends an initialized NUL byte from a two-byte allocation:
its one-past address is representable, and the `a64l` length and wide lookup
extent are zero. The same allocation token returns the memory. No original
contract is weakened.

Run `python3 verification/vacuity-callers.py --group GROUP --verus VERUS_DIR
--out SCRATCH` on native Linux. Each listed fixture must match its proof-map
row, including any explicitly named aliases. Require the exact witness names,
and the primary false-postcondition diagnostic for each isolated mutant.
For an entry with no postcondition, add a new false clause without changing
its body. This checks refusal, not the existence of an original result
specification. The fixtures also reject mismatched caller permissions where
there is an applicable control.

| Group | Native run | Concrete bodies per x86-64 / AArch64 | Wall |
|---|---|---:|---:|
| strings | 52913223385 | 5 / 5 | 28.7 / 93.3 s |
| gaps | 52913223385 | 14 / 13 | 61.5 / 174.0 s |
| scalar | 52913223385 | 28 / 28 | 68.5 / 235.6 s |
| dispositions | 52913223385 | 33 / 33 | 76.0 / 264.2 s |
| catalog | 52913223385 | 19 / 19 | 64.3 / 177.8 s |
| latest | 52916124749 / 52916854542 | 3 / 3 | 50.0 / 92.8 s |

Run 52913223385 passed the groups shown before its separate spin command
failed for a missing SDK argument. Times include native import verification.
The string trial first failed on generated names (52869463505); 52870054545
confirmed all five calls and both wrong-pointer controls. A separate MBQI
replay hit a 20.5 s wall limit and is not evidence of satisfiability.
The gaps retry uses a separate wrong-output call with valid permission premises to avoid
allocation solver noise; the earlier negative timed out and did not count.
The catalog group checks seven entries added to the latest proof inventory
and replaces twelve replay-only observations with concrete callers. The first
catalog run missed AIO's source dependency `velc-gate` and did not count for
the two AIO entries; the retry refused the mismatched AIO permission. Run
52912958650 refused all seven wrong results with unchanged postconditions,
including both the disposition and unchanged-on-error frame of mutex init.
The latest group covers `__fsetlocking`, `localeconv` and `rand` and
refuses wrong `__fsetlocking` and `rand` results. The last Arm retry staged
the variadic assembly include with the source; an earlier missing-include
diagnostic did not count. `verification/vacuity-inventory.py` compares the
names of the selected fixtures, ctype, spin, pthread, spawn and alias checks
with the proof map in both directions: 215 x86-64 and 213 AArch64 rows on
land-101 and land-102. A missing fixture and an unlisted fixture are refused.
The static inventory does not run the proofs; the 27 aliases per target add
no separate Rust bodies or proof obligations.

Keep on demand. These checks do not prove POSIX argument validity, actual C
lifetime or thread ownership, ABI lowering, crypto correctness or strength,
or that each postcondition conjunct is necessary. The two legacy bit-buffer
calls are only Rust safety-precondition and false-clause checks. An initial
SMT implication check found no obvious production tautology in its supported
scopes; witness and rejection coverage is not a complete tautology search.
